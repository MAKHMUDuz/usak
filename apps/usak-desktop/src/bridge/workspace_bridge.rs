//! QML için USAK çalışma alanı köprüsü.
//!
//! `WorkspaceBridge` QObject'i arka plan iş parçacığında daemon'a bağlanır,
//! `events.subscribe` akışını dinler ve tüm görünüm durumunu JSON metinleri
//! olarak Qt ana iş parçacığına aktarır. QML yalnızca sunum yapar; ajan/ses
//! mantığı daemon'dadır.

mod widget_assets;
mod worker;

use widget_assets::{character_trim_metrics, discover_characters_dir};
use worker::{event_reader, run_worker, BridgeRuntime, Command, Snapshot, WorkerInput};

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
