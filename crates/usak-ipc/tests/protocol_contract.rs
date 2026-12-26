use std::io::{BufReader, Cursor};
use std::os::unix::net::{UnixListener, UnixStream};
use std::thread;
use std::time::Duration;

use chrono::{TimeZone, Utc};
use tempfile::tempdir;
use usak_ipc::framing::{frame_to_str, read_frame_sync, write_frame_sync, FrameError};
use usak_ipc::{
    health_check, ClientError, HealthPayload, HealthState, IpcClient, IpcError, IpcErrorCode,
    ProtocolError, Request, RequestBody, RequestId, Response, ResponseBody, ResponsePayload,
    MAX_FRAME_BYTES, PROTOCOL_VERSION, SERVICE_NAME,
};

fn sample_health() -> HealthPayload {
    HealthPayload {
        status: HealthState::Ok,
        service: SERVICE_NAME.to_string(),
        version: "0.1.0".to_string(),
        protocol_version: PROTOCOL_VERSION,
        pid: 4242,
        uptime_ms: 1234,
        started_at: Utc.timestamp_opt(1_800_000_000, 0).single().unwrap(),
    }
}

#[test]
fn request_wire_format_matches_documented_shape() {
    let request = Request::with_version_and_id(
        1,
        RequestId::parse("req_123").unwrap(),
        RequestBody::HealthGet,
    );
    let json = request.to_json().unwrap();
    assert_eq!(
        json,
        r#"{"version":1,"request_id":"req_123","type":"health.get"}"#
    );
    let decoded = Request::from_json(&json).unwrap();
    assert_eq!(decoded, request);
}

#[test]
fn request_rejects_unknown_types_bad_ids_and_nonempty_health_payload() {
    assert!(matches!(
        Request::from_json(r#"{"version":1,"request_id":"req_1","type":"conversation.send"}"#),
        Err(ProtocolError::UnknownRequestType(method)) if method == "conversation.send"
    ));
    assert!(matches!(
        Request::from_json(r#"{"version":1,"request_id":"bad id","type":"health.get"}"#),
        Err(ProtocolError::Json(_))
    ));
    assert!(matches!(
        Request::from_json(
            r#"{"version":1,"request_id":"req_1","type":"health.get","payload":{"x":1}}"#
        ),
        Err(ProtocolError::InvalidPayload(_))
    ));
    assert!(Request::from_json("not json").is_err());

    let line = r#"{"version":1,"request_id":"req_9","type":"future.method"}"#;
    assert_eq!(
        Request::extract_request_id(line),
        Some(RequestId::parse("req_9").unwrap())
    );
    assert_eq!(Request::extract_request_id("{}"), None);
}

#[test]
fn request_id_is_validated() {
    assert!(RequestId::parse("").is_err());
    assert!(RequestId::parse("a".repeat(65)).is_err());
    assert!(RequestId::parse("req_1 2").is_err());
    let generated = RequestId::new();
    assert!(generated.as_str().starts_with("req_"));
    assert!(generated.as_str().len() <= 64);
}

#[test]
fn response_success_wire_format_round_trips() {
    let response = Response::success(
        RequestId::parse("req_123").unwrap(),
        ResponsePayload::Health(sample_health()),
    );
    let json = response.to_json().unwrap();
    assert!(json.contains(r#""status":"success""#));
    assert!(json.contains(r#""payload":{"health":{"status":"ok""#));
    assert!(json.contains(r#""version":1"#));
    assert!(!json.contains(r#""error""#));
    assert!(json.contains(r#""started_at":"2027-01-15T08:00:00Z""#));

    let decoded = Response::from_json(&json).unwrap();
    assert_eq!(decoded, response);

    let raw: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(raw["request_id"], "req_123");
    assert_eq!(raw["version"], 1);
}

#[test]
fn response_error_wire_format_and_invalid_combinations() {
    let response = Response::error(
        RequestId::parse("req_err").unwrap(),
        IpcError::unsupported_version(PROTOCOL_VERSION),
    );
    let json = response.to_json().unwrap();
    assert!(json.contains(r#""status":"error""#));
    assert!(json.contains(r#""code":"unsupported_version""#));
    assert!(json.contains(r#""supported_version":1"#));
    assert!(!json.contains(r#""payload""#));
    assert_eq!(Response::from_json(&json).unwrap(), response);

    let both = r#"{"version":1,"request_id":"req_1","status":"success","payload":{"health":{"status":"ok","service":"usakd","version":"0.1.0","protocol_version":1,"pid":1,"uptime_ms":0,"started_at":"2027-01-15T08:00:00Z"}},"error":{"code":"internal_error","message":"x"}}"#;
    assert!(matches!(
        Response::from_json(both),
        Err(ProtocolError::InvalidResponseStatus(_))
    ));

    let missing = r#"{"version":1,"request_id":"req_1","status":"error"}"#;
    assert!(matches!(
        Response::from_json(missing),
        Err(ProtocolError::InvalidResponseStatus(_))
    ));
}

#[test]
fn framing_round_trip_and_limits() {
    let mut wire = Vec::new();
    write_frame_sync(&mut wire, br#"{"ok":true}"#, 64).unwrap();
    assert_eq!(wire, b"{\"ok\":true}\n");

    let mut reader = BufReader::new(Cursor::new(wire));
    let frame = read_frame_sync(&mut reader, 64).unwrap();
    assert_eq!(frame, br#"{"ok":true}"#);

    let mut too_long = Vec::new();
    write_frame_sync(&mut too_long, b"12345", 5).unwrap_err();
    let mut reader = BufReader::new(Cursor::new(b"12345\n".to_vec()));
    assert!(matches!(
        read_frame_sync(&mut reader, 5),
        Err(FrameError::TooLarge { max: 5 })
    ));

    let mut reader = BufReader::new(Cursor::new(vec![b'a'; 100]));
    assert!(matches!(
        read_frame_sync(&mut reader, 10),
        Err(FrameError::TooLarge { max: 10 })
    ));

    let mut empty = BufReader::new(Cursor::new(Vec::<u8>::new()));
    assert!(matches!(
        read_frame_sync(&mut empty, 10),
        Err(FrameError::Eof)
    ));

    let mut partial = BufReader::new(Cursor::new(b"partial".to_vec()));
    assert!(matches!(
        read_frame_sync(&mut partial, 64),
        Err(FrameError::Incomplete)
    ));

    let mut blank = BufReader::new(Cursor::new(b"\n".to_vec()));
    assert!(matches!(
        read_frame_sync(&mut blank, 64),
        Err(FrameError::Empty)
    ));

    let mut invalid_utf8 = vec![0xff, 0xfe, b'\n'];
    let frame = read_frame_sync(&mut BufReader::new(Cursor::new(&mut invalid_utf8)), 64).unwrap();
    assert!(matches!(
        frame_to_str(&frame),
        Err(FrameError::InvalidUtf8(_))
    ));

    let mut sink = Vec::new();
    assert!(matches!(
        write_frame_sync(&mut sink, b"line1\nline2", 64),
        Err(FrameError::EmbeddedNewline)
    ));
    assert!(matches!(
        write_frame_sync(&mut sink, b"", 64),
        Err(FrameError::Empty)
    ));
    assert_eq!(MAX_FRAME_BYTES, 256 * 1024);
}

#[cfg(feature = "tokio")]
#[tokio::test]
async fn async_framing_round_trip_and_bounds() {
    use tokio::io::AsyncWriteExt;
    use usak_ipc::{read_frame_async, write_frame_async};

    let (a, b) = tokio::io::duplex(256);
    let mut a = tokio::io::BufReader::new(a);
    let mut b = tokio::io::BufReader::new(b);
    write_frame_async(&mut a, br#"{"hello":"world"}"#, 64)
        .await
        .unwrap();
    let frame = read_frame_async(&mut b, 64).await.unwrap();
    assert_eq!(frame, br#"{"hello":"world"}"#);

    let (mut a, b) = tokio::io::duplex(256);
    let mut b = tokio::io::BufReader::new(b);
    a.write_all(&[b'x'; 50]).await.unwrap();
    assert!(matches!(
        read_frame_async(&mut b, 10).await,
        Err(FrameError::TooLarge { max: 10 })
    ));
}

fn listen_once() -> (tempfile::TempDir, std::path::PathBuf, UnixListener) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("test.sock");
    let listener = UnixListener::bind(&path).unwrap();
    (dir, path, listener)
}

fn spawn_responder<F>(listener: UnixListener, responder: F) -> thread::JoinHandle<()>
where
    F: FnOnce(Request, &mut UnixStream) + Send + 'static,
{
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let frame = read_frame_sync(&mut reader, MAX_FRAME_BYTES).unwrap();
        let request = Request::from_json(frame_to_str(&frame).unwrap()).unwrap();
        let mut writer = stream;
        responder(request, &mut writer);
    })
}

fn write_response(stream: &mut UnixStream, response: &Response) {
    let json = response.to_json().unwrap();
    write_frame_sync(stream, json.as_bytes(), MAX_FRAME_BYTES).unwrap();
}

#[test]
fn client_health_round_trip_against_mock_server() {
    let (_dir, path, listener) = listen_once();
    let expected = sample_health();
    let payload = expected.clone();
    let handle = spawn_responder(listener, move |request, stream| {
        assert_eq!(request.body, RequestBody::HealthGet);
        assert_eq!(request.version, PROTOCOL_VERSION);
        write_response(
            stream,
            &Response::success(request.request_id, ResponsePayload::Health(payload)),
        );
    });

    let health = health_check(&path, Duration::from_secs(1)).unwrap();
    assert_eq!(health, expected);
    handle.join().unwrap();
}

#[test]
fn client_maps_daemon_error_version_mismatch_and_request_id_mismatch() {
    // 1) daemon hatası
    let (_dir, path, listener) = listen_once();
    let handle = spawn_responder(listener, |request, stream| {
        write_response(
            stream,
            &Response::error(request.request_id, IpcError::invalid_request("bozuk")),
        );
    });
    let mut client = IpcClient::connect(&path, Duration::from_secs(1)).unwrap();
    let err = client.health().unwrap_err();
    assert!(matches!(
        err,
        ClientError::Daemon(IpcError {
            code: IpcErrorCode::InvalidRequest,
            ..
        })
    ));
    handle.join().unwrap();

    // 2) yanıt sürümü uyuşmazlığı
    let (_dir, path, listener) = listen_once();
    let handle = spawn_responder(listener, |request, stream| {
        let response = Response {
            version: PROTOCOL_VERSION + 1,
            request_id: request.request_id,
            body: ResponseBody::Success(ResponsePayload::Health(sample_health())),
        };
        write_response(stream, &response);
    });
    let mut client = IpcClient::connect(&path, Duration::from_secs(1)).unwrap();
    let err = client.health().unwrap_err();
    assert!(matches!(
        err,
        ClientError::Protocol(ProtocolError::VersionMismatch { .. })
    ));
    handle.join().unwrap();

    // 3) istek kimliği uyuşmazlığı
    let (_dir, path, listener) = listen_once();
    let handle = spawn_responder(listener, |_request, stream| {
        write_response(
            stream,
            &Response::success(RequestId::new(), ResponsePayload::Health(sample_health())),
        );
    });
    let mut client = IpcClient::connect(&path, Duration::from_secs(1)).unwrap();
    let err = client.health().unwrap_err();
    assert!(matches!(err, ClientError::RequestIdMismatch { .. }));
    handle.join().unwrap();
}

#[test]
fn client_reports_connect_failure_for_missing_socket() {
    let dir = tempdir().unwrap();
    let missing = dir.path().join("missing.sock");
    let err = health_check(&missing, Duration::from_millis(100)).unwrap_err();
    assert!(matches!(err, ClientError::Connect { .. }));
}

#[test]
fn speech_caption_event_uses_tagged_payload_and_round_trips() {
    let payload = usak_ipc::EventPayload::SpeechCaption {
        text: "Merhaba dünya.".to_string(),
    };
    let value = serde_json::to_value(&payload).unwrap();
    assert_eq!(value["SpeechCaption"]["text"], "Merhaba dünya.");
    let back: usak_ipc::EventPayload = serde_json::from_value(value).unwrap();
    assert_eq!(back, payload);
}

#[test]
fn voice_listen_toggle_request_round_trips() {
    let request = Request::with_version_and_id(
        1,
        RequestId::parse("req_toggle").unwrap(),
        RequestBody::VoiceListenToggle {
            conversation_id: "conv-1".to_string(),
        },
    );
    let json = request.to_json().unwrap();
    assert_eq!(
        json,
        r#"{"version":1,"request_id":"req_toggle","type":"voice.listen.toggle","payload":{"conversation_id":"conv-1"}}"#
    );
    assert_eq!(Request::from_json(&json).unwrap(), request);
}
