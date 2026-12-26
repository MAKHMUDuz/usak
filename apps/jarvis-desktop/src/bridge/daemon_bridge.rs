//! QML'e açılan daemon bağlantı köprüsü.
//!
//! `DaemonBridge` bir QObject'dir. `start()` çağrıldığında Rust arka plan iş
//! parçacığı periyodik olarak daemon'a Unix socket üzerinden health denetimi
//! yapar ve sonucu `CxxQtThread::queue` ile Qt ana iş parçacığına aktarır.
//! Böylece ağ/socket G/Ç'si Qt olay döngüsünü bloklamaz.

use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::QString;
use jarvis_config::JarvisPaths;

use crate::monitor::{self, StatusView};

const PROBE_INTERVAL: Duration = Duration::from_secs(2);
const THREAD_NAME: &str = "jarvis-daemon-probe";

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, connected)]
        #[qproperty(QString, status)]
        #[qproperty(QString, detail)]
        #[qproperty(QString, version)]
        #[qproperty(QString, socket)]
        #[qproperty(i32, pid)]
        #[qproperty(QString, uptime)]
        #[qproperty(QString, checked)]
        type DaemonBridge = super::DaemonBridgeRust;

        /// QML kökü oluşturulduğunda çağrılır; başlangıç süresi ölçümü için log.
        #[qinvokable]
        fn ready(self: Pin<&mut DaemonBridge>);

        /// Arka plan denetimini başlatır (idempotent).
        #[qinvokable]
        fn start(self: Pin<&mut DaemonBridge>);

        /// Bekleyen denetimi hemen tetikler; izleme yoksa başlatır.
        #[qinvokable]
        fn refresh(self: Pin<&mut DaemonBridge>);
    }

    impl cxx_qt::Threading for DaemonBridge {}
}

/// Arka plan izleyicisinin durdurma/yenileme sinyal durumu.
#[derive(Default)]
struct WakeState {
    stop: bool,
    refresh: bool,
}

/// Worker ile Qt iş parçacığı arasındaki küçük kontrol nesnesi.
#[derive(Default)]
struct MonitorRuntime {
    state: Mutex<WakeState>,
    changed: Condvar,
}

enum WaitOutcome {
    Stop,
    Refresh,
    Timeout,
}

impl MonitorRuntime {
    fn stop(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.stop = true;
        self.changed.notify_all();
    }

    fn request_refresh(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.refresh = true;
        self.changed.notify_all();
    }

    fn is_stopped(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .stop
    }

    fn wait(&self, timeout: Duration) -> WaitOutcome {
        let state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (mut state, _) = self
            .changed
            .wait_timeout_while(state, timeout, |state| !state.stop && !state.refresh)
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if state.stop {
            WaitOutcome::Stop
        } else if state.refresh {
            state.refresh = false;
            WaitOutcome::Refresh
        } else {
            WaitOutcome::Timeout
        }
    }
}

/// CXX-Qt tarafından sarılan Rust iç yapısı.
#[derive(Default)]
pub struct DaemonBridgeRust {
    connected: bool,
    status: QString,
    detail: QString,
    version: QString,
    socket: QString,
    pid: i32,
    uptime: QString,
    checked: QString,
    runtime: Option<Arc<MonitorRuntime>>,
    ready_logged: bool,
}

impl Drop for DaemonBridgeRust {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.stop();
        }
    }
}

impl ffi::DaemonBridge {
    pub fn ready(self: Pin<&mut Self>) {
        let mut this = self;
        if this.as_mut().rust().ready_logged {
            return;
        }
        this.as_mut().rust_mut().ready_logged = true;
        tracing::info!("ui.ready");
    }

    pub fn start(self: Pin<&mut Self>) {
        let mut this = self;
        if this.as_mut().rust().runtime.is_some() {
            return;
        }

        let paths = match JarvisPaths::from_env() {
            Ok(paths) => paths,
            Err(error) => {
                let detail = format!("Yapılandırma hatası: {error}");
                tracing::error!(%detail, "jarvis-desktop yolları çözülemedi");
                this.apply_view(StatusView::error(Path::new(""), detail));
                return;
            }
        };

        let socket = paths.socket_path().to_path_buf();
        this.as_mut().apply_view(StatusView::connecting(&socket));

        let runtime = Arc::new(MonitorRuntime::default());
        this.as_mut().rust_mut().runtime = Some(Arc::clone(&runtime));
        let qt_thread = this.qt_thread();
        let socket_for_worker = socket.clone();
        let runtime_for_worker = Arc::clone(&runtime);

        let spawn_result = std::thread::Builder::new()
            .name(THREAD_NAME.to_string())
            .spawn(move || run_monitor(qt_thread, socket_for_worker, runtime_for_worker));

        if let Err(error) = spawn_result {
            tracing::error!(error = %error, "daemon izleme iş parçacığı başlatılamadı");
            this.as_mut().rust_mut().runtime = None;
            runtime.stop();
            let detail = format!("İzleme iş parçacığı başlatılamadı: {error}");
            this.apply_view(StatusView::error(&socket, detail));
        }
    }

    pub fn refresh(self: Pin<&mut Self>) {
        let runtime = self.rust().runtime.clone();
        match runtime {
            Some(runtime) => runtime.request_refresh(),
            None => self.start(),
        }
    }

    fn apply_view(self: Pin<&mut Self>, view: StatusView) {
        let mut this = self;
        this.as_mut().set_connected(view.connected);
        this.as_mut().set_status(QString::from(view.status));
        this.as_mut()
            .set_detail(QString::from(view.detail.as_str()));
        this.as_mut()
            .set_version(QString::from(view.version.as_str()));
        this.as_mut()
            .set_socket(QString::from(view.socket.as_str()));
        this.as_mut().set_pid(view.pid);
        this.as_mut()
            .set_uptime(QString::from(view.uptime.as_str()));
        this.as_mut()
            .set_checked(QString::from(view.checked.as_str()));
    }
}

fn run_monitor(
    qt_thread: CxxQtThread<ffi::DaemonBridge>,
    socket_path: PathBuf,
    runtime: Arc<MonitorRuntime>,
) {
    loop {
        if runtime.is_stopped() {
            break;
        }

        let view = monitor::probe(&socket_path);
        tracing::debug!(
            status = view.status,
            connected = view.connected,
            "daemon sağlık denetimi tamamlandı"
        );

        let queued = qt_thread.queue(move |bridge| {
            bridge.apply_view(view);
        });
        if queued.is_err() {
            // Qt nesnesi yok edildi; worker artık güvenle çıkabilir.
            break;
        }

        match runtime.wait(PROBE_INTERVAL) {
            WaitOutcome::Stop => break,
            WaitOutcome::Refresh | WaitOutcome::Timeout => continue,
        }
    }
}
