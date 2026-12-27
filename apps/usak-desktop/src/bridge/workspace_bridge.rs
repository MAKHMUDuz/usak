//! QML için USAK çalışma alanı köprüsü.
//!
//! `WorkspaceBridge` QObject'i arka plan iş parçacığında daemon'a bağlanır,
//! `events.subscribe` akışını dinler ve tüm görünüm durumunu JSON metinleri
//! olarak Qt ana iş parçacığına aktarır. QML yalnızca sunum yapar; ajan/ses
//! mantığı daemon'dadır.

use std::ffi::{c_char, c_int, CString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde::Serialize;
use usak_config::UsakPaths;
use usak_ipc::{
    ClientError, EventPayload, EventStream, FrameError, IpcClient, IpcError, MessagePayload,
    PermissionRequestPayload, RequestBody, ResponsePayload, ServerEvent, SessionSummaryPayload,
};

const EVENT_READ_TIMEOUT: Duration = Duration::from_millis(800);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(180);
const RECONNECT_DELAY: Duration = Duration::from_millis(500);

/// Kullanıcının karakter PNG klasörünü bulur (USAK_CHARACTERS_DIR, XDG veri
/// dizini, proje kökü `karakterler/`, çalışma dizini).
fn discover_characters_dir() -> String {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(value) = std::env::var_os("USAK_CHARACTERS_DIR") {
        if !value.is_empty() {
            candidates.push(PathBuf::from(value));
        }
    }
    if let Some(value) = std::env::var_os("XDG_DATA_HOME") {
        candidates.push(PathBuf::from(value).join("usak").join("karakterler"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push(home.join(".local/share/usak/karakterler"));
        candidates.push(home.join(".config/usak/karakterler"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("karakterler"),
    );
    candidates.push(PathBuf::from("karakterler"));
    for candidate in candidates {
        if candidate.is_dir() {
            if let Ok(canonical) = candidate.canonicalize() {
                return canonical.to_string_lossy().into_owned();
            }
        }
    }
    String::new()
}

extern "C" {
    /// Karakter PNG'sinin saydam olmayan içerik sınır kutusunu kaynak piksel
    /// koordinatlarında döndürür (native/character_trim.cpp, Qt QImage).
    fn usak_image_trim_rect(
        path: *const c_char,
        x: *mut c_int,
        y: *mut c_int,
        width: *mut c_int,
        height: *mut c_int,
    ) -> c_int;
}

/// Karakter klasöründeki PNG'lerin kırpılmış içerik dikdörtgenlerini JSON
/// nesnesi olarak döndürür: `{"normal.png":{"x":47,"y":24,"w":640,"h":726}}`.
/// QML bu ölçülerle her karakteri eşit görsel yüksekliğe ölçekler; böylece
/// farklı piksel boyutu, en-boy oranı ve saydam boşluklar boyut zıplaması
/// oluşturmaz.
fn character_trim_metrics(dir: &str) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return serde_json::Value::Object(map);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_png = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
        if !is_png {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(c_path) = CString::new(path.to_string_lossy().as_bytes()) else {
            continue;
        };
        let (mut x, mut y, mut width, mut height) = (0, 0, 0, 0);
        // SAFETY: c_path NUL sonlandırmalı ve yaşam süresi çağrı boyunca yeterli;
        // çıkış işaretçileri geçerli ve ayrı değişkenlerdir.
        let ok = unsafe {
            usak_image_trim_rect(c_path.as_ptr(), &mut x, &mut y, &mut width, &mut height)
        };
        if ok != 0 && width > 0 && height > 0 {
            map.insert(
                name.to_string(),
                serde_json::json!({
                    "x": x,
                    "y": y,
                    "w": width,
                    "h": height,
                }),
            );
        }
    }
    serde_json::Value::Object(map)
}

/// Otomatik oturum için varsayılan çalışma klasörü.
fn default_workspace() -> String {
    std::env::var("USAK_DEFAULT_WORKSPACE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("HOME").ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "/".to_string())
}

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
        #[qproperty(QString, agent_json)]
        #[qproperty(QString, sessions_json)]
        #[qproperty(QString, active_session_id)]
        #[qproperty(QString, active_conversation_id)]
        #[qproperty(QString, active_state)]
        #[qproperty(QString, active_title)]
        #[qproperty(QString, messages_json)]
        #[qproperty(QString, tools_json)]
        #[qproperty(QString, permissions_json)]
        #[qproperty(QString, audio_json)]
        #[qproperty(QString, voice_state)]
        #[qproperty(QString, voice_partial)]
        #[qproperty(QString, voice_transcript)]
        #[qproperty(QString, voice_error)]
        #[qproperty(QString, playback_state)]
        #[qproperty(QString, speech_caption)]
        #[qproperty(QString, last_error)]
        #[qproperty(QString, default_workspace)]
        #[qproperty(QString, characters_dir)]
        #[qproperty(QString, character_metrics_json)]
        type WorkspaceBridge = super::WorkspaceBridgeRust;

        #[qinvokable]
        fn start(self: Pin<&mut WorkspaceBridge>);

        #[qinvokable]
        fn refresh(self: Pin<&mut WorkspaceBridge>);

        #[qinvokable]
        fn select_session(
            self: Pin<&mut WorkspaceBridge>,
            session_id: QString,
            conversation_id: QString,
        );

        #[qinvokable]
        fn create_session(self: Pin<&mut WorkspaceBridge>, working_directory: QString);

        #[qinvokable]
        fn resume_session(self: Pin<&mut WorkspaceBridge>, session_id: QString);

        #[qinvokable]
        fn close_session(self: Pin<&mut WorkspaceBridge>, session_id: QString);

        #[qinvokable]
        fn send_chat(self: Pin<&mut WorkspaceBridge>, text: QString);

        #[qinvokable]
        fn cancel_chat(self: Pin<&mut WorkspaceBridge>);

        #[qinvokable]
        fn respond_permission(
            self: Pin<&mut WorkspaceBridge>,
            request_id: QString,
            option_id: QString,
        );

        #[qinvokable]
        fn voice_listen_start(self: Pin<&mut WorkspaceBridge>);

        #[qinvokable]
        fn voice_listen_toggle(self: Pin<&mut WorkspaceBridge>);

        #[qinvokable]
        fn voice_listen_stop(self: Pin<&mut WorkspaceBridge>);

        #[qinvokable]
        fn voice_listen_cancel(self: Pin<&mut WorkspaceBridge>);

        #[qinvokable]
        fn audio_stop(self: Pin<&mut WorkspaceBridge>);

        #[qinvokable]
        fn set_audio_devices(self: Pin<&mut WorkspaceBridge>, source: QString, sink: QString);
    }

    impl cxx_qt::Threading for WorkspaceBridge {}
}

#[derive(Default)]
pub struct WorkspaceBridgeRust {
    connected: bool,
    agent_json: QString,
    sessions_json: QString,
    active_session_id: QString,
    active_conversation_id: QString,
    active_state: QString,
    active_title: QString,
    messages_json: QString,
    tools_json: QString,
    permissions_json: QString,
    audio_json: QString,
    voice_state: QString,
    voice_partial: QString,
    voice_transcript: QString,
    voice_error: QString,
    playback_state: QString,
    speech_caption: QString,
    last_error: QString,
    default_workspace: QString,
    characters_dir: QString,
    character_metrics_json: QString,
    runtime: Option<Arc<BridgeRuntime>>,
}

impl Drop for WorkspaceBridgeRust {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.stop();
        }
    }
}

#[derive(Debug)]
enum Command {
    Refresh,
    Select {
        session_id: String,
        conversation_id: String,
    },
    Create {
        working_directory: String,
    },
    Resume {
        session_id: String,
    },
    Close {
        session_id: String,
    },
    Send {
        text: String,
    },
    Cancel,
    Permission {
        request_id: String,
        option_id: Option<String>,
    },
    VoiceStart,
    VoiceToggle,
    VoiceStop,
    VoiceCancel,
    AudioStop,
    SetAudio {
        source: Option<String>,
        sink: Option<String>,
    },
    Shutdown,
}

#[allow(clippy::large_enum_variant)]
enum WorkerInput {
    Command(Command),
    Event(ServerEvent),
    EventConnected(bool),
}

struct BridgeRuntime {
    tx: Mutex<Option<Sender<WorkerInput>>>,
    stop: Arc<AtomicBool>,
}

impl BridgeRuntime {
    fn send(&self, input: WorkerInput) {
        let sender = self
            .tx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(sender) = sender {
            let _ = sender.send(input);
        }
    }

    fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let sender = self
            .tx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(sender) = sender {
            let _ = sender.send(WorkerInput::Command(Command::Shutdown));
        }
    }
}

impl ffi::WorkspaceBridge {
    pub fn start(self: std::pin::Pin<&mut Self>) {
        let mut this = self;
        if this.as_ref().rust().runtime.is_some() {
            return;
        }
        this.as_mut()
            .set_default_workspace(QString::from(default_workspace()));
        let characters = discover_characters_dir();
        let metrics = if characters.is_empty() {
            serde_json::Value::Object(serde_json::Map::new())
        } else {
            character_trim_metrics(&characters)
        };
        tracing::debug!(
            characters_dir = %characters,
            metrics = metrics.as_object().map_or(0, serde_json::Map::len),
            "karakter klasörü keşfedildi"
        );
        this.as_mut().set_characters_dir(QString::from(characters));
        this.as_mut()
            .set_character_metrics_json(QString::from(metrics.to_string()));

        let paths = match UsakPaths::from_env() {
            Ok(paths) => paths,
            Err(error) => {
                let detail = format!("Yapılandırma hatası: {error}");
                tracing::error!(%detail, "workspace bridge yolları çözülemedi");
                this.as_mut().set_last_error(QString::from(detail));
                return;
            }
        };
        let socket = paths.socket_path().to_path_buf();

        let (tx, rx) = mpsc::channel::<WorkerInput>();
        let runtime = Arc::new(BridgeRuntime {
            tx: Mutex::new(Some(tx.clone())),
            stop: Arc::new(AtomicBool::new(false)),
        });
        this.as_mut().rust_mut().runtime = Some(Arc::clone(&runtime));

        let qt_thread = this.qt_thread();
        let reader_socket = socket.clone();
        let reader_tx = tx.clone();
        let reader_stop = Arc::clone(&runtime.stop);
        let reader = thread::Builder::new()
            .name("usak-events".to_string())
            .spawn(move || event_reader(reader_socket, reader_tx, reader_stop));
        if let Err(error) = reader {
            tracing::error!(error = %error, "olay okuyucu iş parçacığı başlatılamadı");
            this.as_mut().set_last_error(QString::from(format!(
                "Olay okuyucu başlatılamadı: {error}"
            )));
            return;
        }

        let worker = thread::Builder::new()
            .name("usak-workspace".to_string())
            .spawn(move || run_worker(socket, rx, qt_thread));
        if let Err(error) = worker {
            tracing::error!(error = %error, "çalışma alanı iş parçacığı başlatılamadı");
            runtime.stop();
            this.as_mut().rust_mut().runtime = None;
            this.as_mut().set_last_error(QString::from(format!(
                "Çalışma alanı başlatılamadı: {error}"
            )));
        }
    }

    pub fn refresh(self: std::pin::Pin<&mut Self>) {
        self.send_command(Command::Refresh);
    }

    pub fn select_session(
        self: std::pin::Pin<&mut Self>,
        session_id: QString,
        conversation_id: QString,
    ) {
        self.send_command(Command::Select {
            session_id: session_id.to_string(),
            conversation_id: conversation_id.to_string(),
        });
    }

    pub fn create_session(self: std::pin::Pin<&mut Self>, working_directory: QString) {
        self.send_command(Command::Create {
            working_directory: working_directory.to_string(),
        });
    }

    pub fn resume_session(self: std::pin::Pin<&mut Self>, session_id: QString) {
        self.send_command(Command::Resume {
            session_id: session_id.to_string(),
        });
    }

    pub fn close_session(self: std::pin::Pin<&mut Self>, session_id: QString) {
        self.send_command(Command::Close {
            session_id: session_id.to_string(),
        });
    }

    pub fn send_chat(self: std::pin::Pin<&mut Self>, text: QString) {
        self.send_command(Command::Send {
            text: text.to_string(),
        });
    }

    pub fn cancel_chat(self: std::pin::Pin<&mut Self>) {
        self.send_command(Command::Cancel);
    }

    pub fn respond_permission(
        self: std::pin::Pin<&mut Self>,
        request_id: QString,
        option_id: QString,
    ) {
        let option_id = option_id.to_string();
        self.send_command(Command::Permission {
            request_id: request_id.to_string(),
            option_id: if option_id.is_empty() {
                None
            } else {
                Some(option_id)
            },
        });
    }

    pub fn voice_listen_start(self: std::pin::Pin<&mut Self>) {
        self.send_command(Command::VoiceStart);
    }

    pub fn voice_listen_toggle(self: std::pin::Pin<&mut Self>) {
        self.send_command(Command::VoiceToggle);
    }

    pub fn voice_listen_stop(self: std::pin::Pin<&mut Self>) {
        self.send_command(Command::VoiceStop);
    }

    pub fn voice_listen_cancel(self: std::pin::Pin<&mut Self>) {
        self.send_command(Command::VoiceCancel);
    }

    pub fn audio_stop(self: std::pin::Pin<&mut Self>) {
        self.send_command(Command::AudioStop);
    }

    pub fn set_audio_devices(self: std::pin::Pin<&mut Self>, source: QString, sink: QString) {
        let source = source.to_string();
        let sink = sink.to_string();
        self.send_command(Command::SetAudio {
            source: if source.is_empty() {
                None
            } else {
                Some(source)
            },
            sink: if sink.is_empty() { None } else { Some(sink) },
        });
    }

    fn send_command(self: std::pin::Pin<&mut Self>, command: Command) {
        tracing::debug!(?command, "QML komutu alındı");
        if let Some(runtime) = self.rust().runtime.clone() {
            runtime.send(WorkerInput::Command(command));
        } else {
            tracing::warn!(?command, "çalışma alanı çalışma zamanı hazır değil");
        }
    }

    fn apply_snapshot(self: std::pin::Pin<&mut Self>, snapshot: Snapshot) {
        let mut this = self;
        tracing::debug!(
            connected = snapshot.connected,
            sessions = snapshot.sessions_json.len(),
            last_error = %snapshot.last_error,
            "çalışma alanı görünümü QML'e uygulandı"
        );
        this.as_mut().set_connected(snapshot.connected);
        this.as_mut()
            .set_agent_json(QString::from(snapshot.agent_json));
        this.as_mut()
            .set_sessions_json(QString::from(snapshot.sessions_json));
        this.as_mut()
            .set_active_session_id(QString::from(snapshot.active_session_id));
        this.as_mut()
            .set_active_conversation_id(QString::from(snapshot.active_conversation_id));
        this.as_mut()
            .set_active_state(QString::from(snapshot.active_state));
        this.as_mut()
            .set_active_title(QString::from(snapshot.active_title));
        this.as_mut()
            .set_messages_json(QString::from(snapshot.messages_json));
        this.as_mut()
            .set_tools_json(QString::from(snapshot.tools_json));
        this.as_mut()
            .set_permissions_json(QString::from(snapshot.permissions_json));
        this.as_mut()
            .set_audio_json(QString::from(snapshot.audio_json));
        this.as_mut()
            .set_voice_state(QString::from(snapshot.voice_state));
        this.as_mut()
            .set_voice_partial(QString::from(snapshot.voice_partial));
        this.as_mut()
            .set_voice_transcript(QString::from(snapshot.voice_transcript));
        this.as_mut()
            .set_voice_error(QString::from(snapshot.voice_error));
        this.as_mut()
            .set_playback_state(QString::from(snapshot.playback_state));
        this.as_mut()
            .set_speech_caption(QString::from(snapshot.speech_caption));
        this.as_mut()
            .set_last_error(QString::from(snapshot.last_error));
    }
}

struct Snapshot {
    connected: bool,
    agent_json: String,
    sessions_json: String,
    active_session_id: String,
    active_conversation_id: String,
    active_state: String,
    active_title: String,
    messages_json: String,
    tools_json: String,
    permissions_json: String,
    audio_json: String,
    voice_state: String,
    voice_partial: String,
    voice_transcript: String,
    voice_error: String,
    playback_state: String,
    speech_caption: String,
    last_error: String,
}

#[derive(Debug, Clone, Serialize)]
struct ToolEntry {
    tool_call_id: String,
    title: String,
    tool_kind: String,
    status: String,
    content_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct AgentView {
    available: bool,
    display_name: String,
    binary_path: Option<String>,
    version: Option<String>,
    auth_state: String,
    auth_guidance: Option<String>,
    connection_state: String,
    capabilities: usak_ipc::AgentCapabilitiesPayload,
    last_connection_result: Option<String>,
    protocol_version: Option<u32>,
    raw_capabilities_json: Option<String>,
}

struct Worker {
    socket: PathBuf,
    client: Option<IpcClient>,
    qt_thread: CxxQtThread<ffi::WorkspaceBridge>,
    connected: bool,
    agent: Option<AgentView>,
    sessions: Vec<SessionSummaryPayload>,
    active_session_id: Option<String>,
    active_conversation_id: Option<String>,
    messages: Vec<MessagePayload>,
    tools: Vec<ToolEntry>,
    permissions: Vec<PermissionRequestPayload>,
    audio: Option<serde_json::Value>,
    voice_state: String,
    voice_partial: String,
    voice_transcript: String,
    voice_error: String,
    playback_state: String,
    speech_caption: String,
    last_error: String,
    auto_prepare_attempted: bool,
}

fn event_reader(socket: PathBuf, tx: Sender<WorkerInput>, stop: Arc<AtomicBool>) {
    let mut announced_connected = false;
    while !stop.load(Ordering::SeqCst) {
        let stream = match EventStream::subscribe(&socket, EVENT_READ_TIMEOUT) {
            Ok(stream) => stream,
            Err(_) => {
                if announced_connected {
                    announced_connected = false;
                    let _ = tx.send(WorkerInput::EventConnected(false));
                }
                thread::sleep(RECONNECT_DELAY);
                continue;
            }
        };
        if !announced_connected {
            announced_connected = true;
            let _ = tx.send(WorkerInput::EventConnected(true));
        }
        let mut stream = stream;
        loop {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            match stream.next_event() {
                Ok(event) => {
                    if tx.send(WorkerInput::Event(event)).is_err() {
                        return;
                    }
                }
                Err(ClientError::Frame(FrameError::Io(error)))
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                Err(_) => break,
            }
        }
        if announced_connected {
            announced_connected = false;
            let _ = tx.send(WorkerInput::EventConnected(false));
        }
        thread::sleep(RECONNECT_DELAY);
    }
}

fn run_worker(
    socket: PathBuf,
    receiver: Receiver<WorkerInput>,
    qt_thread: CxxQtThread<ffi::WorkspaceBridge>,
) {
    let mut worker = Worker {
        socket,
        client: None,
        qt_thread,
        connected: false,
        agent: None,
        sessions: Vec::new(),
        active_session_id: None,
        active_conversation_id: None,
        messages: Vec::new(),
        tools: Vec::new(),
        permissions: Vec::new(),
        audio: None,
        voice_state: "idle".to_string(),
        voice_partial: String::new(),
        voice_transcript: String::new(),
        voice_error: String::new(),
        playback_state: "idle".to_string(),
        speech_caption: String::new(),
        last_error: String::new(),
        auto_prepare_attempted: false,
    };
    worker.push();
    worker.refresh_all();

    loop {
        let input = match receiver.recv() {
            Ok(input) => input,
            Err(_) => break,
        };
        match input {
            WorkerInput::Command(Command::Shutdown) => break,
            WorkerInput::Command(command) => worker.handle_command(command),
            WorkerInput::Event(event) => worker.handle_event(event),
            WorkerInput::EventConnected(connected) => {
                if connected && !worker.connected {
                    worker.connected = true;
                    worker.refresh_all();
                } else if !connected && worker.connected {
                    worker.connected = false;
                    worker.push();
                }
            }
        }
    }
}

impl Worker {
    fn push(&self) {
        let snapshot = self.snapshot();
        if let Err(error) = self
            .qt_thread
            .queue(move |bridge| bridge.apply_snapshot(snapshot))
        {
            tracing::warn!(error = %error, "çalışma alanı görünümü Qt kuyruğuna yazılamadı");
        }
    }

    fn snapshot(&self) -> Snapshot {
        let agent_json = self
            .agent
            .as_ref()
            .and_then(|agent| serde_json::to_string(agent).ok())
            .unwrap_or_else(|| "null".to_string());
        let sessions_json =
            serde_json::to_string(&self.sessions).unwrap_or_else(|_| "[]".to_string());
        let messages_json =
            serde_json::to_string(&self.messages).unwrap_or_else(|_| "[]".to_string());
        let tools_json = serde_json::to_string(&self.tools).unwrap_or_else(|_| "[]".to_string());
        let permissions_json =
            serde_json::to_string(&self.permissions).unwrap_or_else(|_| "[]".to_string());
        let audio_json = self
            .audio
            .as_ref()
            .and_then(|audio| serde_json::to_string(audio).ok())
            .unwrap_or_else(|| "null".to_string());
        let active_session = self.active_session_id.as_ref().and_then(|id| {
            self.sessions
                .iter()
                .find(|session| &session.local_session_id == id)
        });
        Snapshot {
            connected: self.connected,
            agent_json,
            sessions_json,
            active_session_id: self.active_session_id.clone().unwrap_or_default(),
            active_conversation_id: self.active_conversation_id.clone().unwrap_or_default(),
            active_state: active_session
                .map(|session| session.state.clone())
                .unwrap_or_default(),
            active_title: active_session
                .and_then(|session| session.title.clone())
                .unwrap_or_default(),
            messages_json,
            tools_json,
            permissions_json,
            audio_json,
            voice_state: self.voice_state.clone(),
            voice_partial: self.voice_partial.clone(),
            voice_transcript: self.voice_transcript.clone(),
            voice_error: self.voice_error.clone(),
            playback_state: self.playback_state.clone(),
            speech_caption: self.speech_caption.clone(),
            last_error: self.last_error.clone(),
        }
    }

    fn connect_new(&self) -> Result<IpcClient, String> {
        IpcClient::connect(&self.socket, REQUEST_TIMEOUT)
            .map_err(|error| format!("USAK daemon bağlantısı kurulamadı: {error}"))
    }

    fn request(&mut self, body: RequestBody) -> Result<ResponsePayload, String> {
        if self.client.is_none() {
            self.client = Some(self.connect_new()?);
        }
        let first = match self.client.as_mut() {
            Some(client) => client.request(body.clone()),
            None => return Err("daemon bağlantısı yok".to_string()),
        };
        match first {
            Ok(payload) => Ok(payload),
            Err(ClientError::Daemon(error)) => Err(format_daemon_error(&error)),
            Err(_) => {
                // Bağlantı kopmuş olabilir: taze bağlantıyla bir kez yeniden dene.
                self.client = None;
                let mut client = self.connect_new()?;
                let retry = client.request(body);
                self.client = Some(client);
                match retry {
                    Ok(payload) => Ok(payload),
                    Err(ClientError::Daemon(error)) => Err(format_daemon_error(&error)),
                    Err(error) => {
                        self.client = None;
                        Err(format!("USAK daemon isteği başarısız: {error}"))
                    }
                }
            }
        }
    }

    fn record_error(&mut self, error: String) {
        if self.last_error.is_empty() {
            self.last_error = error;
        } else if !self.last_error.contains(&error) {
            self.last_error.push('\n');
            self.last_error.push_str(&error);
        }
    }

    fn refresh_all(&mut self) {
        let mut errors: Vec<String> = Vec::new();
        let mut list_ok = false;
        match self.request(RequestBody::SessionList) {
            Ok(ResponsePayload::SessionList(payload)) => {
                self.agent = Some(AgentView {
                    available: payload.agent.available,
                    display_name: payload.agent.display_name,
                    binary_path: payload.agent.binary_path,
                    version: payload.agent.version,
                    auth_state: payload.agent.auth_state,
                    auth_guidance: payload.agent.auth_guidance,
                    connection_state: payload.agent.connection_state,
                    capabilities: payload.agent.capabilities,
                    last_connection_result: payload.agent.last_connection_result,
                    protocol_version: payload.agent.protocol_version,
                    raw_capabilities_json: payload.agent.raw_capabilities_json,
                });
                self.sessions = payload.sessions;
                self.connected = true;
                list_ok = true;
            }
            Ok(_) => errors.push("oturum listesi beklenmeyen yanıt".to_string()),
            Err(error) => {
                errors.push(error);
                self.connected = false;
            }
        }
        match self.request(RequestBody::AudioDevices) {
            Ok(ResponsePayload::AudioDevices(payload)) => {
                self.audio = serde_json::to_value(payload).ok();
            }
            Ok(_) => {}
            Err(error) => errors.push(error),
        }
        self.last_error = errors.join("\n");
        if list_ok && !self.auto_prepare_attempted {
            self.auto_prepare_attempted = true;
            self.auto_prepare_session();
        }
        tracing::debug!(
            connected = self.connected,
            sessions = self.sessions.len(),
            error = %self.last_error,
            "çalışma alanı durumu yenilendi"
        );
        self.push();
    }

    /// Uygulama açılışta kullanıcıdan oturum seçmesini beklemeden konuşmaya
    /// hazır olsun: bellekteki hazır oturumu seçer, disktekini sürdürür veya
    /// hiç yoksa varsayılan klasörde yeni OpenCode oturumu açar.
    fn auto_prepare_session(&mut self) {
        if self.active_conversation_id.is_some() {
            return;
        }
        if let Some(session) = self
            .sessions
            .iter()
            .find(|session| session.state == "ready" || session.state == "busy")
            .cloned()
        {
            tracing::info!(
                session = %session.local_session_id,
                "hazır oturum otomatik seçildi"
            );
            self.activate_summary(session);
            return;
        }
        if let Some(session) = self
            .sessions
            .iter()
            .find(|session| session.state != "closed")
            .cloned()
        {
            let local_session_id = session.local_session_id.clone();
            tracing::info!(session = %local_session_id, "disk oturumu otomatik sürdürülüyor");
            match self.request(RequestBody::SessionResume { local_session_id }) {
                Ok(ResponsePayload::SessionSummary(summary)) => {
                    self.connected = true;
                    self.activate_summary(summary);
                }
                Ok(_) => {
                    self.record_error("Oturum sürdürme beklenmeyen yanıt döndürdü.".to_string())
                }
                Err(error) => self.record_error(format!("Oturum sürdürülemedi: {error}")),
            }
            return;
        }
        let Some(agent) = self.agent.clone() else {
            return;
        };
        if !agent.available {
            self.record_error("OpenCode bulunamadı; kurulu olduğundan emin olun.".to_string());
            return;
        }
        if agent.auth_state != "authenticated" && agent.auth_state != "not_applicable" {
            self.record_error(
                "OpenCode kimlik doğrulaması gerekli: opencode auth login".to_string(),
            );
            return;
        }
        let cwd = default_workspace();
        tracing::info!(cwd = %cwd, "otomatik OpenCode oturumu oluşturuluyor");
        match self.request(RequestBody::SessionCreate {
            working_directory: cwd,
        }) {
            Ok(ResponsePayload::SessionSummary(summary)) => {
                self.connected = true;
                self.activate_summary(summary);
            }
            Ok(_) => self.record_error("Oturum oluşturma beklenmeyen yanıt döndürdü.".to_string()),
            Err(error) => self.record_error(format!("Oturum oluşturulamadı: {error}")),
        }
    }

    fn handle_command(&mut self, command: Command) {
        match command {
            Command::Shutdown => {}
            Command::Refresh => {
                self.auto_prepare_attempted = false;
                self.refresh_all();
            }
            Command::Select {
                session_id,
                conversation_id,
            } => {
                self.last_error.clear();
                self.active_session_id = Some(session_id);
                self.active_conversation_id = Some(conversation_id.clone());
                self.messages.clear();
                self.tools.clear();
                self.permissions.clear();
                self.voice_partial.clear();
                self.voice_transcript.clear();
                self.load_history(&conversation_id);
                self.push();
            }
            Command::Create { working_directory } => {
                self.last_error.clear();
                if working_directory.trim().is_empty() {
                    self.last_error = "Çalışma klasörü boş olamaz.".to_string();
                    self.push();
                    return;
                }
                match self.request(RequestBody::SessionCreate {
                    working_directory: working_directory.trim().to_string(),
                }) {
                    Ok(ResponsePayload::SessionSummary(summary)) => {
                        self.connected = true;
                        self.activate_summary(summary);
                    }
                    Ok(_) => {
                        self.last_error =
                            "Oturum oluşturma beklenmeyen yanıt döndürdü.".to_string();
                    }
                    Err(error) => self.last_error = error,
                }
                self.refresh_all();
            }
            Command::Resume { session_id } => {
                self.last_error.clear();
                match self.request(RequestBody::SessionResume {
                    local_session_id: session_id,
                }) {
                    Ok(ResponsePayload::SessionSummary(summary)) => {
                        self.connected = true;
                        self.activate_summary(summary);
                    }
                    Ok(_) => {
                        self.last_error = "Oturum sürdürme beklenmeyen yanıt döndürdü.".to_string();
                    }
                    Err(error) => self.last_error = error,
                }
                self.push();
            }
            Command::Close { session_id } => {
                self.last_error.clear();
                match self.request(RequestBody::SessionClose {
                    local_session_id: session_id.clone(),
                }) {
                    Ok(_) => {
                        if self.active_session_id.as_deref() == Some(session_id.as_str()) {
                            self.active_session_id = None;
                            self.active_conversation_id = None;
                            self.messages.clear();
                            self.tools.clear();
                            self.permissions.clear();
                        }
                    }
                    Err(error) => self.last_error = error,
                }
                self.refresh_all();
            }
            Command::Send { text } => {
                self.last_error.clear();
                // Önceki sessiz kayıt/STT hatası yeni mesaj gönderilince bayat
                // kalmasın; aksi halde tepki karakteri hata karakteriyle ezilir.
                self.voice_error.clear();
                self.speech_caption.clear();
                let text = text.trim().to_string();
                if text.is_empty() {
                    return;
                }
                let Some(conversation_id) = self.active_conversation_id.clone() else {
                    self.last_error =
                        "Etkin konuşma yok; Ajanlar sayfasından bir oturum oluşturun veya sürdürün."
                            .to_string();
                    self.push();
                    return;
                };
                match self.request(RequestBody::ChatSend {
                    conversation_id,
                    text,
                }) {
                    Ok(ResponsePayload::ChatSendAck(_)) => {
                        self.connected = true;
                        self.tools.clear();
                        self.permissions.clear();
                    }
                    Ok(_) => {
                        self.last_error = "Sohbet isteği beklenmeyen yanıt döndürdü.".to_string();
                    }
                    Err(error) => self.last_error = error,
                }
                self.push();
            }
            Command::Cancel => {
                self.last_error.clear();
                let Some(conversation_id) = self.active_conversation_id.clone() else {
                    self.last_error = "Etkin konuşma yok.".to_string();
                    self.push();
                    return;
                };
                match self.request(RequestBody::ChatCancel { conversation_id }) {
                    Ok(ResponsePayload::Ack(ack)) => {
                        self.last_error = if ack.ok { String::new() } else { ack.message };
                    }
                    Ok(_) => {}
                    Err(error) => self.last_error = error,
                }
                self.push();
            }
            Command::Permission {
                request_id,
                option_id,
            } => {
                self.last_error.clear();
                match self.request(RequestBody::PermissionRespond {
                    request_id: request_id.clone(),
                    option_id,
                }) {
                    Ok(_) => {
                        self.permissions
                            .retain(|permission| permission.request_id != request_id);
                    }
                    Err(error) => self.last_error = error,
                }
                self.push();
            }
            Command::VoiceStart => {
                self.last_error.clear();
                let Some(conversation_id) = self.active_conversation_id.clone() else {
                    self.last_error =
                        "Sesli sohbet için önce bir oturum seçin veya sürdürün.".to_string();
                    self.push();
                    return;
                };
                self.voice_partial.clear();
                self.voice_transcript.clear();
                self.voice_error.clear();
                match self.request(RequestBody::VoiceListenStart { conversation_id }) {
                    Ok(ResponsePayload::Ack(ack)) => {
                        if !ack.ok {
                            self.last_error = ack.message;
                        }
                    }
                    Ok(_) => {}
                    Err(error) => {
                        self.voice_error = error.clone();
                        self.last_error = error;
                    }
                }
                self.push();
            }
            Command::VoiceToggle => {
                self.last_error.clear();
                let Some(conversation_id) = self.active_conversation_id.clone() else {
                    self.last_error =
                        "Sesli sohbet için önce bir oturum seçin veya sürdürün.".to_string();
                    self.push();
                    return;
                };
                if !self.voice_state.eq("listening") && self.voice_state != "transcribing" {
                    self.voice_partial.clear();
                    self.voice_error.clear();
                }
                match self.request(RequestBody::VoiceListenToggle { conversation_id }) {
                    Ok(ResponsePayload::Ack(ack)) => {
                        if !ack.ok {
                            self.last_error = ack.message;
                        }
                    }
                    Ok(_) => {}
                    Err(error) => {
                        self.voice_error = error.clone();
                        self.last_error = error;
                    }
                }
                self.push();
            }
            Command::VoiceStop => {
                if let Err(error) = self.request(RequestBody::VoiceListenStop) {
                    self.last_error = error;
                    self.push();
                }
            }
            Command::VoiceCancel => {
                if let Err(error) = self.request(RequestBody::VoiceListenCancel) {
                    self.last_error = error;
                    self.push();
                }
            }
            Command::AudioStop => {
                if let Err(error) = self.request(RequestBody::VoiceAudioStop) {
                    self.last_error = error;
                    self.push();
                }
            }
            Command::SetAudio { source, sink } => {
                self.last_error.clear();
                match self.request(RequestBody::AudioSetDevices { source, sink }) {
                    Ok(ResponsePayload::AudioDevices(payload)) => {
                        self.audio = serde_json::to_value(payload).ok();
                    }
                    Ok(_) => {}
                    Err(error) => self.last_error = error,
                }
                self.push();
            }
        }
    }

    fn activate_summary(&mut self, summary: SessionSummaryPayload) {
        let conversation_id = summary.conversation_id.clone();
        let session_id = summary.local_session_id.clone();
        self.upsert_session(summary);
        self.active_session_id = Some(session_id);
        self.active_conversation_id = Some(conversation_id.clone());
        self.messages.clear();
        self.tools.clear();
        self.permissions.clear();
        self.voice_partial.clear();
        self.voice_transcript.clear();
        self.load_history(&conversation_id);
    }

    fn load_history(&mut self, conversation_id: &str) {
        match self.request(RequestBody::ConversationHistory {
            conversation_id: conversation_id.to_string(),
        }) {
            Ok(ResponsePayload::ConversationHistory(payload)) => {
                self.messages = payload.messages;
            }
            Ok(_) => {}
            Err(error) => self.last_error = error,
        }
    }

    fn upsert_session(&mut self, summary: SessionSummaryPayload) {
        if let Some(existing) = self
            .sessions
            .iter_mut()
            .find(|session| session.local_session_id == summary.local_session_id)
        {
            *existing = summary;
        } else {
            self.sessions.insert(0, summary);
        }
    }

    fn handle_event(&mut self, event: ServerEvent) {
        tracing::debug!(event_id = %event.event_id, sequence = event.sequence, "daemon olayı alındı");
        match event.payload {
            EventPayload::AgentStatusChanged { status } => {
                self.agent = Some(AgentView {
                    available: status.available,
                    display_name: status.display_name,
                    binary_path: status.binary_path,
                    version: status.version,
                    auth_state: status.auth_state,
                    auth_guidance: status.auth_guidance,
                    connection_state: status.connection_state,
                    capabilities: status.capabilities,
                    last_connection_result: status.last_connection_result,
                    protocol_version: status.protocol_version,
                    raw_capabilities_json: status.raw_capabilities_json,
                });
            }
            EventPayload::SessionUpdated { session } => {
                self.upsert_session(session);
            }
            EventPayload::MessageAdded { message } => {
                if Some(&message.conversation_id) == self.active_conversation_id.as_ref() {
                    if let Some(existing) = self
                        .messages
                        .iter_mut()
                        .find(|existing| existing.id == message.id)
                    {
                        *existing = message;
                    } else {
                        self.messages.push(message);
                    }
                }
            }
            EventPayload::AgentDelta { message_id, delta } => {
                if let Some(message) = self
                    .messages
                    .iter_mut()
                    .find(|message| message.id == message_id)
                {
                    message.text.push_str(&delta);
                    message.updated_at = event.timestamp.to_rfc3339();
                }
            }
            EventPayload::AgentMessageCompleted {
                message_id,
                text,
                stop_reason,
            } => {
                if let Some(message) = self
                    .messages
                    .iter_mut()
                    .find(|message| message.id == message_id)
                {
                    if !text.is_empty() {
                        message.text = text;
                    }
                    message.complete = true;
                }
                if stop_reason == "cancelled" {
                    self.last_error = "Yanıt kullanıcı tarafından durduruldu.".to_string();
                }
            }
            EventPayload::ToolCall {
                tool_call_id,
                title,
                tool_kind,
                status,
            } => {
                if let Some(tool) = self
                    .tools
                    .iter_mut()
                    .find(|tool| tool.tool_call_id == tool_call_id)
                {
                    tool.title = title;
                    tool.tool_kind = tool_kind;
                    tool.status = status;
                } else {
                    self.tools.push(ToolEntry {
                        tool_call_id,
                        title,
                        tool_kind,
                        status,
                        content_summary: None,
                    });
                }
            }
            EventPayload::ToolUpdate {
                tool_call_id,
                title,
                tool_kind,
                status,
                content_summary,
            } => {
                if let Some(tool) = self
                    .tools
                    .iter_mut()
                    .find(|tool| tool.tool_call_id == tool_call_id)
                {
                    if let Some(title) = title {
                        tool.title = title;
                    }
                    if let Some(tool_kind) = tool_kind {
                        tool.tool_kind = tool_kind;
                    }
                    if let Some(status) = status {
                        tool.status = status;
                    }
                    if content_summary.is_some() {
                        tool.content_summary = content_summary;
                    }
                } else {
                    self.tools.push(ToolEntry {
                        tool_call_id,
                        title: title.unwrap_or_default(),
                        tool_kind: tool_kind.unwrap_or_default(),
                        status: status.unwrap_or_default(),
                        content_summary,
                    });
                }
            }
            EventPayload::PermissionRequested { request } => {
                if !self
                    .permissions
                    .iter()
                    .any(|existing| existing.request_id == request.request_id)
                {
                    self.permissions.push(request);
                }
            }
            EventPayload::PermissionResolved { request_id, .. } => {
                self.permissions
                    .retain(|permission| permission.request_id != request_id);
            }
            EventPayload::TurnFailed {
                message,
                auth_required,
                auth_guidance,
                ..
            } => {
                self.last_error = match (auth_required, auth_guidance) {
                    (true, Some(guidance)) => format!("{message}\nKimlik doğrulama: {guidance}"),
                    _ => message,
                };
            }
            EventPayload::VoiceStateChanged { state, detail } => {
                if state == "listening" {
                    self.voice_transcript.clear();
                    self.voice_partial.clear();
                    self.speech_caption.clear();
                }
                self.voice_state = state.clone();
                // `detail` yalnızca hata/kesinti ayrıntısıdır; diğer durumlarda
                // önceki hata metnini taşısa bile temizlenir.
                self.voice_error = if state == "error" || state == "interrupted" {
                    detail.unwrap_or_default()
                } else {
                    String::new()
                };
            }
            EventPayload::TranscriptPartial { text } => {
                self.voice_partial = text;
            }
            EventPayload::TranscriptFinal { text } => {
                self.voice_transcript = text;
                self.voice_partial.clear();
            }
            EventPayload::TranscriptFailed { message } => {
                self.voice_error = message;
                self.voice_partial.clear();
            }
            EventPayload::PlaybackStateChanged { state, .. } => {
                self.playback_state = state;
            }
            EventPayload::SpeechCaption { text } => {
                self.speech_caption = text;
            }
        }
        self.push();
    }
}

fn format_daemon_error(error: &IpcError) -> String {
    match &error.guidance {
        Some(guidance) => format!("{}\nYönlendirme: {guidance}", error.message),
        None => error.message.clone(),
    }
}
