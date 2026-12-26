use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use usak_ipc::framing::{frame_to_str, read_frame_sync, write_frame_sync};
use usak_ipc::{
    health_check, FrameError, HealthPayload, HealthState, IpcErrorCode, Response, ResponseBody,
    MAX_FRAME_BYTES, PROTOCOL_VERSION,
};

struct ChildGuard {
    child: Child,
    log_path: PathBuf,
}

impl ChildGuard {
    fn id(&self) -> u32 {
        self.child.id()
    }

    fn wait_timeout(&mut self, timeout: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + timeout;
        loop {
            match self.child.try_wait().expect("try_wait") {
                Some(status) => return Some(status),
                None if Instant::now() >= deadline => return None,
                None => thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    fn send_sigterm(&self) {
        // SAFETY: yalnızca bu süreçte başlattığımız kendi çocuk sürecimize
        // SIGTERM gönderiyoruz; pid geçerli ve sahipliğimizde.
        let result = unsafe { libc::kill(self.child.id() as i32, libc::SIGTERM) };
        assert_eq!(result, 0, "SIGTERM gönderilemedi");
    }

    fn log(&self) -> String {
        fs::read_to_string(&self.log_path).unwrap_or_default()
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn make_runtime_base() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let runtime_base = dir.path().join("runtime");
    fs::create_dir_all(&runtime_base).expect("runtime base");
    fs::set_permissions(&runtime_base, fs::Permissions::from_mode(0o700)).expect("perms");
    (dir, runtime_base)
}

fn spawn_daemon(runtime_base: &Path, log_path: &Path) -> ChildGuard {
    let log = File::create(log_path).expect("log file");
    let child = Command::new(env!("CARGO_BIN_EXE_usakd"))
        .env_remove("USAK_SOCKET")
        .env("XDG_RUNTIME_DIR", runtime_base)
        .env("XDG_CONFIG_HOME", runtime_base.join("config"))
        .env("HOME", runtime_base)
        .env("USAK_LOG", "info")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(log))
        .spawn()
        .expect("usakd spawn");
    ChildGuard {
        child,
        log_path: log_path.to_path_buf(),
    }
}

fn runtime_dir(runtime_base: &Path) -> PathBuf {
    runtime_base.join("usak")
}

fn socket_path(runtime_base: &Path) -> PathBuf {
    runtime_dir(runtime_base).join("usakd.sock")
}

fn wait_until_healthy(daemon: &mut ChildGuard, socket: &Path, timeout: Duration) -> HealthPayload {
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(health) = health_check(socket, Duration::from_millis(300)) {
            return health;
        }
        if let Some(status) = daemon.child.try_wait().expect("try_wait") {
            panic!(
                "usakd erken sonlandı: {status:?}\n--- log ---\n{}",
                daemon.log()
            );
        }
        if Instant::now() >= deadline {
            panic!(
                "usakd zamanında hazır olmadı\n--- log ---\n{}",
                daemon.log()
            );
        }
        thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn daemon_serves_health_over_unix_socket_and_shuts_down_cleanly() {
    let (_dir, runtime_base) = make_runtime_base();
    let log_path = runtime_base.join("daemon.log");
    let mut daemon = spawn_daemon(&runtime_base, &log_path);
    let socket = socket_path(&runtime_base);

    let health = wait_until_healthy(&mut daemon, &socket, Duration::from_secs(5));
    assert_eq!(health.status, HealthState::Ok);
    assert_eq!(health.service, "usakd");
    assert_eq!(health.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(health.protocol_version, PROTOCOL_VERSION);
    assert_eq!(health.pid, daemon.id());
    assert!(health.uptime_ms < 60_000);
    assert!(health.started_at <= chrono::Utc::now());

    let runtime_meta = fs::symlink_metadata(runtime_dir(&runtime_base)).unwrap();
    assert_eq!(runtime_meta.permissions().mode() & 0o777, 0o700);
    let socket_meta = fs::symlink_metadata(&socket).unwrap();
    assert!(socket_meta.file_type().is_socket());
    assert_eq!(socket_meta.permissions().mode() & 0o777, 0o600);

    // 8 eşzamanlı istemci birbirini engellemeden yanıt almalı.
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let socket = socket.clone();
            thread::spawn(move || health_check(&socket, Duration::from_secs(2)))
        })
        .collect();
    for handle in handles {
        let health = handle.join().unwrap().expect("eşzamanlı health");
        assert_eq!(health.pid, daemon.id());
    }

    // Desteklenmeyen protokol sürümü tipli hata döndürmeli.
    {
        let stream = UnixStream::connect(&socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let request = br#"{"version":99,"request_id":"req_legacy","type":"health.get"}"#;
        write_frame_sync(&mut writer, request, MAX_FRAME_BYTES).unwrap();
        let frame = read_frame_sync(&mut reader, MAX_FRAME_BYTES).unwrap();
        let response = Response::from_json(frame_to_str(&frame).unwrap()).unwrap();
        assert_eq!(response.version, PROTOCOL_VERSION);
        assert_eq!(response.request_id.as_str(), "req_legacy");
        match response.body {
            ResponseBody::Error(error) => {
                assert_eq!(error.code, IpcErrorCode::UnsupportedVersion);
                assert_eq!(error.supported_version, Some(PROTOCOL_VERSION));
            }
            other => panic!("beklenmeyen yanıt: {other:?}"),
        }
    }

    // Bilinen kimlikli bilinmeyen istek: tipli hata, bağlantı yaşamaya devam eder.
    {
        let stream = UnixStream::connect(&socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let request = br#"{"version":1,"request_id":"req_unknown","type":"nope"}"#;
        write_frame_sync(&mut writer, request, MAX_FRAME_BYTES).unwrap();
        let frame = read_frame_sync(&mut reader, MAX_FRAME_BYTES).unwrap();
        let response = Response::from_json(frame_to_str(&frame).unwrap()).unwrap();
        assert_eq!(response.request_id.as_str(), "req_unknown");
        match response.body {
            ResponseBody::Error(error) => assert_eq!(error.code, IpcErrorCode::InvalidRequest),
            other => panic!("beklenmeyen yanıt: {other:?}"),
        }
    }

    // Bozuk JSON kimlik çıkarılamadığı için bağlantı kapatılmalı; daemon ayakta kalmalı.
    {
        let mut stream = UnixStream::connect(&socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream.write_all(b"not-json\n").unwrap();
        stream.flush().unwrap();
        let mut reader = BufReader::new(stream);
        let error = read_frame_sync(&mut reader, MAX_FRAME_BYTES).unwrap_err();
        assert!(matches!(
            error,
            FrameError::Eof | FrameError::Incomplete | FrameError::Io(_)
        ));
    }

    let after = health_check(&socket, Duration::from_secs(1)).expect("daemon hala sağlıklı");
    assert_eq!(after.pid, daemon.id());

    daemon.send_sigterm();
    let status = daemon
        .wait_timeout(Duration::from_secs(3))
        .expect("SIGTERM sonrası çıkış");
    assert!(status.success(), "temiz çıkış beklenirdi: {status:?}");
    assert!(
        !socket.exists(),
        "socket dosyası temiz kapanışta kaldırılmalı\n--- log ---\n{}",
        daemon.log()
    );
}

#[test]
fn stale_socket_is_replaced_safely() {
    let (_dir, runtime_base) = make_runtime_base();
    let runtime = runtime_dir(&runtime_base);
    fs::create_dir_all(&runtime).unwrap();
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
    let socket = socket_path(&runtime_base);

    // Süreç ölmüş ama socket dosyası kalmış senaryo.
    {
        let stale = UnixListener::bind(&socket).expect("stale bind");
        drop(stale);
    }
    assert!(socket.exists());

    let log_path = runtime_base.join("stale.log");
    let mut daemon = spawn_daemon(&runtime_base, &log_path);
    let health = wait_until_healthy(&mut daemon, &socket, Duration::from_secs(5));
    assert_eq!(health.pid, daemon.id());

    daemon.send_sigterm();
    let status = daemon.wait_timeout(Duration::from_secs(3)).unwrap();
    assert!(status.success());
    assert!(!socket.exists());
}

#[test]
fn second_instance_refuses_and_keeps_first_socket_intact() {
    let (_dir1, runtime_base) = make_runtime_base();
    let log1 = runtime_base.join("daemon1.log");
    let mut daemon1 = spawn_daemon(&runtime_base, &log1);
    let socket = socket_path(&runtime_base);
    let health1 = wait_until_healthy(&mut daemon1, &socket, Duration::from_secs(5));

    let dir2 = tempfile::tempdir().unwrap();
    let log2 = dir2.path().join("daemon2.log");
    let mut daemon2 = spawn_daemon(&runtime_base, &log2);
    let status2 = daemon2
        .wait_timeout(Duration::from_secs(3))
        .expect("ikinci daemon çıkış yapmalı");
    assert!(!status2.success(), "ikinci örnek başarısız olmalı");

    let health_after =
        health_check(&socket, Duration::from_secs(1)).expect("ilk daemon hala ayakta");
    assert_eq!(health_after.pid, health1.pid);
    assert_eq!(health_after.pid, daemon1.id());

    daemon1.send_sigterm();
    let status1 = daemon1.wait_timeout(Duration::from_secs(3)).unwrap();
    assert!(status1.success());
    assert!(!socket.exists());
}

#[test]
fn non_socket_file_at_socket_path_is_never_removed() {
    let (_dir, runtime_base) = make_runtime_base();
    let runtime = runtime_dir(&runtime_base);
    fs::create_dir_all(&runtime).unwrap();
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
    let socket = socket_path(&runtime_base);
    fs::write(&socket, b"kullanici-verisi").unwrap();

    let log_path = runtime_base.join("non-socket.log");
    let mut daemon = spawn_daemon(&runtime_base, &log_path);
    let status = daemon
        .wait_timeout(Duration::from_secs(3))
        .expect("daemon dosyaya dokunmadan çıkmalı");
    assert!(!status.success());
    assert_eq!(fs::read(&socket).unwrap(), b"kullanici-verisi");
}

#[test]
fn ipc_surface_reports_structured_errors_and_supports_event_subscription() {
    use usak_ipc::{
        ClientError, EventStream, IpcClient, IpcErrorCode, RequestBody, ResponsePayload,
    };

    let (_dir, runtime_base) = make_runtime_base();
    let log_path = runtime_base.join("surface.log");
    let mut daemon = spawn_daemon(&runtime_base, &log_path);
    let socket = socket_path(&runtime_base);
    let _health = wait_until_healthy(&mut daemon, &socket, Duration::from_secs(5));

    // Kalıcılık veritabanı daemon tarafından kullanıcı alanında oluşturulmalı.
    let db_path = runtime_base.join(".local/share/usak/usak.db");
    assert!(
        db_path.is_file(),
        "SQLite veritabanı oluşmalı: {}",
        db_path.display()
    );

    let mut client = IpcClient::connect(&socket, Duration::from_secs(5)).expect("connect");

    match client
        .request(RequestBody::AgentStatus)
        .expect("agent.status")
    {
        ResponsePayload::AgentStatus(status) => {
            assert_eq!(status.display_name, "OpenCode");
            assert_eq!(status.connection_state, "disconnected");
            assert_eq!(status.protocol_version, None);
        }
        other => panic!("beklenmeyen agent.status yanıtı: {other:?}"),
    }

    match client
        .request(RequestBody::SessionList)
        .expect("session.list")
    {
        ResponsePayload::SessionList(payload) => assert!(payload.sessions.is_empty()),
        other => panic!("beklenmeyen session.list yanıtı: {other:?}"),
    }

    match client
        .request(RequestBody::AudioDevices)
        .expect("audio.devices")
    {
        ResponsePayload::AudioDevices(payload) => {
            assert!(payload.selected_source.is_none());
            assert!(payload.selected_sink.is_none());
        }
        other => panic!("beklenmeyen audio.devices yanıtı: {other:?}"),
    }

    let error = client
        .request(RequestBody::ConversationHistory {
            conversation_id: "yok".to_string(),
        })
        .expect_err("bilinmeyen konuşma NotFound olmalı");
    match error {
        ClientError::Daemon(error) => assert_eq!(error.code, IpcErrorCode::NotFound),
        other => panic!("beklenmeyen hata: {other:?}"),
    }

    let error = client
        .request(RequestBody::ChatSend {
            conversation_id: "yok".to_string(),
            text: "merhaba".to_string(),
        })
        .expect_err("bilinmeyen konuşmaya mesaj NotFound olmalı");
    match error {
        ClientError::Daemon(error) => assert_eq!(error.code, IpcErrorCode::NotFound),
        other => panic!("beklenmeyen hata: {other:?}"),
    }

    let error = client
        .request(RequestBody::PermissionRespond {
            request_id: "perm_yok".to_string(),
            option_id: None,
        })
        .expect_err("bilinmeyen izin isteği NotFound olmalı");
    match error {
        ClientError::Daemon(error) => assert_eq!(error.code, IpcErrorCode::NotFound),
        other => panic!("beklenmeyen hata: {other:?}"),
    }

    let error = client
        .request(RequestBody::VoiceListenStart {
            conversation_id: "yok".to_string(),
        })
        .expect_err("bilinmeyen konuşma ile sesli dinleme NotFound olmalı");
    match error {
        ClientError::Daemon(error) => assert_eq!(error.code, IpcErrorCode::NotFound),
        other => panic!("beklenmeyen hata: {other:?}"),
    }

    let stop = client
        .ack(RequestBody::VoiceListenStop)
        .expect("voice.listen.stop");
    assert!(
        stop.ok,
        "etkin kayıt yokken durdurma zararsız olmalı: {}",
        stop.message
    );
    let cancel = client
        .ack(RequestBody::VoiceListenCancel)
        .expect("voice.listen.cancel");
    assert!(
        !cancel.ok,
        "etkin kayıt yokken iptal false dönmeli: {}",
        cancel.message
    );
    let audio_stop = client
        .ack(RequestBody::VoiceAudioStop)
        .expect("voice.audio.stop");
    assert!(audio_stop.ok);

    // Olay aboneliği ack alır ve bağlantı açık kalır; yeni istemci kapanabilir.
    let stream = EventStream::subscribe(&socket, Duration::from_secs(5)).expect("subscribe");
    drop(stream);

    // Yeni abonelikten sonra dağıtım çalışmaya devam etmeli.
    let health = client.health().expect("health after subscribe");
    assert_eq!(health.pid, daemon.id());

    daemon.send_sigterm();
    let status = daemon.wait_timeout(Duration::from_secs(3)).expect("exit");
    assert!(status.success());
    assert!(!socket.exists());
}
