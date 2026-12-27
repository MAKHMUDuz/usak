//! `usak-mcp` — USAK daemon'ı için yerel stdio MCP sunucusu (JSON-RPC 2.0).
//!
//! Yalnızca aynı kullanıcının Unix socket'ine bağlanır; ağ portu açmaz.
//! Dış ajanlar (Claude Code, Codex, Cursor, ...) USAK oturumlarını görmek,
//! mesaj göndermek, dinlemeyi açıp kapatmak ve sesi durdurmak için bu
//! araçları kullanabilir. stdout yalnızca MCP protokolüne ayrılmıştır.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use serde_json::{json, Value};
use usak_config::UsakPaths;
use usak_ipc::{ClientError, IpcClient, RequestBody, ResponsePayload};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_LINE_BYTES: usize = 1024 * 1024;
const SUPPORTED_PROTOCOLS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

trait Backend {
    fn request(&mut self, body: RequestBody) -> Result<ResponsePayload, String>;
}

struct IpcBackend {
    socket_path: PathBuf,
    timeout: Duration,
}

impl Backend for IpcBackend {
    fn request(&mut self, body: RequestBody) -> Result<ResponsePayload, String> {
        let mut client =
            IpcClient::connect(&self.socket_path, self.timeout).map_err(format_client_error)?;
        client.request(body).map_err(format_client_error)
    }
}

fn format_client_error(error: ClientError) -> String {
    match error {
        ClientError::Daemon(error) => match &error.guidance {
            Some(guidance) => format!("{}\nYönlendirme: {guidance}", error.message),
            None => error.message.clone(),
        },
        other => other.to_string(),
    }
}

fn ok_response(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error_response(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message.into()}
    })
}

fn tool_result(value: Value) -> Value {
    let text = serde_json::to_string_pretty(&value)
        .unwrap_or_else(|_| "{\"error\":\"sonuç serileştirilemedi\"}".to_string());
    json!({
        "content": [{"type": "text", "text": text}],
        "isError": false
    })
}

fn tool_error(message: impl Into<String>) -> Value {
    json!({
        "content": [{"type": "text", "text": message.into()}],
        "isError": true
    })
}

fn tools_list() -> Value {
    json!([
        {
            "name": "usak_status",
            "description": "Return USAK daemon health, active agent status and a session summary.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "usak_list_sessions",
            "description": "List persisted USAK sessions with state, title, working directory and conversation id.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "usak_resume_session",
            "description": "Resume a needs_resume session so it can accept messages again.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "local_session_id": {"type": "string", "minLength": 1}
                },
                "required": ["local_session_id"],
                "additionalProperties": false
            }
        },
        {
            "name": "usak_get_history",
            "description": "Return the latest messages of a USAK conversation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conversation_id": {"type": "string", "minLength": 1},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 100, "default": 20}
                },
                "required": ["conversation_id"],
                "additionalProperties": false
            }
        },
        {
            "name": "usak_send_message",
            "description": "Send a user message to a USAK conversation and start the agent turn. If conversation_id is omitted, uses the active ready/busy session (resuming needs_resume if needed).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": {"type": "string", "minLength": 1},
                    "conversation_id": {"type": "string", "minLength": 1}
                },
                "required": ["text"],
                "additionalProperties": false
            }
        },
        {
            "name": "usak_toggle_listen",
            "description": "Toggle USAK dictation (start listening, or stop and submit the transcript). If conversation_id is omitted, uses the active session.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conversation_id": {"type": "string", "minLength": 1}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "usak_cancel",
            "description": "Cancel the active agent turn and audio playback for a conversation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conversation_id": {"type": "string", "minLength": 1}
                },
                "required": ["conversation_id"],
                "additionalProperties": false
            }
        },
        {
            "name": "usak_stop_audio",
            "description": "Stop current USAK TTS playback without cancelling the agent turn.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        }
    ])
}

fn required_str(args: &Value, key: &str) -> Result<String, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("'{key}' alanı zorunlu, boş olmayan bir metin"))
}

fn optional_str(args: &Value, key: &str) -> Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Err(format!("'{key}' boş olamaz"))
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
        Some(_) => Err(format!("'{key}' metin olmalı")),
    }
}

fn summarize_sessions(sessions: &[usak_ipc::SessionSummaryPayload]) -> Value {
    Value::Array(
        sessions
            .iter()
            .map(|session| {
                json!({
                    "local_session_id": session.local_session_id,
                    "conversation_id": session.conversation_id,
                    "state": session.state,
                    "title": session.title,
                    "working_directory": session.working_directory,
                    "updated_at": session.updated_at
                })
            })
            .collect(),
    )
}

struct Server<B: Backend> {
    backend: B,
}

impl<B: Backend> Server<B> {
    fn new(backend: B) -> Self {
        Self { backend }
    }

    fn handle_line(&mut self, line: &str) -> Option<String> {
        let message: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(error) => {
                return Some(
                    error_response(Value::Null, -32700, format!("Parse error: {error}"))
                        .to_string(),
                );
            }
        };
        self.handle_message(message).map(|value| value.to_string())
    }

    fn handle_message(&mut self, message: Value) -> Option<Value> {
        let id = message.get("id").cloned();
        // Bildirimlerde (id yok) JSON-RPC yanıt üretilmez.
        let id = id?;
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            return Some(error_response(id, -32600, "Invalid Request"));
        };
        match method {
            "initialize" => {
                let requested = message
                    .pointer("/params/protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("2025-06-18");
                let protocol_version = if SUPPORTED_PROTOCOLS.contains(&requested) {
                    requested
                } else {
                    "2025-06-18"
                };
                Some(ok_response(
                    id,
                    json!({
                        "protocolVersion": protocol_version,
                        "capabilities": {"tools": {}},
                        "serverInfo": {
                            "name": "usak",
                            "version": env!("CARGO_PKG_VERSION")
                        },
                        "instructions": "Local USAK daemon bridge. Tools operate on the same user's running usakd socket only. Destructive agent actions still go through USAK's permission gateway and the user's desktop approvals."
                    }),
                ))
            }
            "ping" => Some(ok_response(id, json!({}))),
            "tools/list" => Some(ok_response(id, json!({"tools": tools_list()}))),
            "tools/call" => match self.call_tool(&message) {
                Ok(result) => Some(ok_response(id, result)),
                Err(message) => Some(ok_response(id, tool_error(message))),
            },
            other => Some(error_response(
                id,
                -32601,
                format!("Method not found: {other}"),
            )),
        }
    }

    fn call_tool(&mut self, message: &Value) -> Result<Value, String> {
        let params = message
            .get("params")
            .and_then(Value::as_object)
            .ok_or_else(|| "params bir nesne olmalı".to_string())?;
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "params.name gerekli".to_string())?;
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return Err("params.arguments bir nesne olmalı".to_string());
        }
        match name {
            "usak_status" => self.status(),
            "usak_list_sessions" => self.list_sessions(),
            "usak_resume_session" => {
                let local_session_id = required_str(&args, "local_session_id")?;
                self.resume_session(local_session_id)
            }
            "usak_get_history" => {
                let conversation_id = required_str(&args, "conversation_id")?;
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(20)
                    .clamp(1, 100) as usize;
                self.get_history(conversation_id, limit)
            }
            "usak_send_message" => {
                let text = required_str(&args, "text")?;
                let conversation_id = optional_str(&args, "conversation_id")?;
                self.send_message(text, conversation_id)
            }
            "usak_toggle_listen" => {
                let conversation_id = optional_str(&args, "conversation_id")?;
                self.toggle_listen(conversation_id)
            }
            "usak_cancel" => {
                let conversation_id = required_str(&args, "conversation_id")?;
                self.cancel(conversation_id)
            }
            "usak_stop_audio" => self.stop_audio(),
            other => Err(format!("bilinmeyen araç: {other}")),
        }
    }

    fn request(&mut self, body: RequestBody) -> Result<ResponsePayload, String> {
        self.backend.request(body)
    }

    fn list_sessions_payload(&mut self) -> Result<usak_ipc::SessionListPayload, String> {
        match self.request(RequestBody::SessionList)? {
            ResponsePayload::SessionList(payload) => Ok(payload),
            _ => Err("session.list beklenmeyen yanıt döndürdü".to_string()),
        }
    }

    fn resolve_conversation(&mut self, requested: Option<String>) -> Result<String, String> {
        if let Some(conversation_id) = requested {
            return Ok(conversation_id);
        }
        let payload = self.list_sessions_payload()?;
        let session = payload
            .sessions
            .iter()
            .find(|session| session.state == "ready" || session.state == "busy")
            .or_else(|| {
                payload
                    .sessions
                    .iter()
                    .find(|session| session.state != "closed")
            })
            .ok_or_else(|| {
                "Açık USAK oturumu yok; önce masaüstünde bir oturum oluşturun.".to_string()
            })?
            .clone();
        if session.state == "needs_resume" {
            match self.request(RequestBody::SessionResume {
                local_session_id: session.local_session_id.clone(),
            })? {
                ResponsePayload::SessionSummary(summary) => Ok(summary.conversation_id),
                _ => Err("session.resume beklenmeyen yanıt döndürdü".to_string()),
            }
        } else {
            Ok(session.conversation_id)
        }
    }

    fn status(&mut self) -> Result<Value, String> {
        let health = match self.request(RequestBody::HealthGet)? {
            ResponsePayload::Health(payload) => serde_json::to_value(payload)
                .map_err(|error| format!("health serileştirilemedi: {error}"))?,
            _ => return Err("health.get beklenmeyen yanıt döndürdü".to_string()),
        };
        let list = self.list_sessions_payload()?;
        let list_value = serde_json::to_value(&list)
            .map_err(|error| format!("session.list serileştirilemedi: {error}"))?;
        let sessions = list_value
            .get("sessions")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|session| {
                        json!({
                            "local_session_id": session["local_session_id"],
                            "conversation_id": session["conversation_id"],
                            "state": session["state"],
                            "title": session["title"],
                            "working_directory": session["working_directory"]
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let agent = list_value.get("agent").cloned().unwrap_or(Value::Null);
        Ok(tool_result(json!({
            "health": health,
            "agent": agent,
            "sessions": sessions
        })))
    }

    fn list_sessions(&mut self) -> Result<Value, String> {
        let payload = self.list_sessions_payload()?;
        Ok(tool_result(json!({
            "sessions": summarize_sessions(&payload.sessions)
        })))
    }

    fn resume_session(&mut self, local_session_id: String) -> Result<Value, String> {
        match self.request(RequestBody::SessionResume { local_session_id })? {
            ResponsePayload::SessionSummary(summary) => Ok(tool_result(json!({
                "local_session_id": summary.local_session_id,
                "conversation_id": summary.conversation_id,
                "state": summary.state,
                "working_directory": summary.working_directory
            }))),
            _ => Err("session.resume beklenmeyen yanıt döndürdü".to_string()),
        }
    }

    fn get_history(&mut self, conversation_id: String, limit: usize) -> Result<Value, String> {
        match self.request(RequestBody::ConversationHistory { conversation_id })? {
            ResponsePayload::ConversationHistory(payload) => {
                let total = payload.messages.len();
                let start = total.saturating_sub(limit);
                let messages = serde_json::to_value(&payload.messages[start..])
                    .map_err(|error| format!("geçmiş serileştirilemedi: {error}"))?;
                Ok(tool_result(json!({
                    "conversation_id": payload.conversation_id,
                    "total": total,
                    "messages": messages
                })))
            }
            _ => Err("conversation.history beklenmeyen yanıt döndürdü".to_string()),
        }
    }

    fn send_message(
        &mut self,
        text: String,
        conversation_id: Option<String>,
    ) -> Result<Value, String> {
        let conversation_id = self.resolve_conversation(conversation_id)?;
        match self.request(RequestBody::ChatSend {
            conversation_id,
            text,
        })? {
            ResponsePayload::ChatSendAck(ack) => {
                Ok(tool_result(serde_json::to_value(ack).map_err(|error| {
                    format!("chat.send yanıtı serileştirilemedi: {error}")
                })?))
            }
            _ => Err("chat.send beklenmeyen yanıt döndürdü".to_string()),
        }
    }

    fn toggle_listen(&mut self, conversation_id: Option<String>) -> Result<Value, String> {
        let conversation_id = self.resolve_conversation(conversation_id)?;
        match self.request(RequestBody::VoiceListenToggle { conversation_id })? {
            ResponsePayload::Ack(ack) if ack.ok => Ok(tool_result(json!({
                "ok": true,
                "message": ack.message
            }))),
            ResponsePayload::Ack(ack) => Err(ack.message),
            _ => Err("voice.listen.toggle beklenmeyen yanıt döndürdü".to_string()),
        }
    }

    fn cancel(&mut self, conversation_id: String) -> Result<Value, String> {
        match self.request(RequestBody::ChatCancel { conversation_id })? {
            ResponsePayload::Ack(ack) if ack.ok => Ok(tool_result(json!({
                "ok": true,
                "message": ack.message
            }))),
            ResponsePayload::Ack(ack) => Err(ack.message),
            _ => Err("chat.cancel beklenmeyen yanıt döndürdü".to_string()),
        }
    }

    fn stop_audio(&mut self) -> Result<Value, String> {
        match self.request(RequestBody::VoiceAudioStop)? {
            ResponsePayload::Ack(ack) if ack.ok => Ok(tool_result(json!({
                "ok": true,
                "message": ack.message
            }))),
            ResponsePayload::Ack(ack) => Err(ack.message),
            _ => Err("voice.audio.stop beklenmeyen yanıt döndürdü".to_string()),
        }
    }
}

fn run_stdio() -> ExitCode {
    let paths = match UsakPaths::from_env() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("usak-mcp: yapılandırma hatası: {error}");
            return ExitCode::FAILURE;
        }
    };
    let backend = IpcBackend {
        socket_path: paths.socket_path().to_path_buf(),
        timeout: REQUEST_TIMEOUT,
    };
    let mut server = Server::new(backend);
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                eprintln!("usak-mcp: stdin okunamadı: {error}");
                return ExitCode::FAILURE;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        if line.len() > MAX_LINE_BYTES {
            let response = error_response(Value::Null, -32700, "Parse error: message too large");
            if writeln!(stdout, "{response}").is_err() {
                return ExitCode::FAILURE;
            }
            let _ = stdout.flush();
            continue;
        }
        if let Some(response) = server.handle_line(&line) {
            if writeln!(stdout, "{response}").is_err() || stdout.flush().is_err() {
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    if let Some(arg) = std::env::args().nth(1) {
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "usak-mcp — USAK için stdio MCP sunucusu\n\nKullanım: usak-mcp\n\nMCP istemcisinin command alanına bu ikiliyi verin; daemon (usakd) çalışıyor olmalıdır."
                );
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" => {
                println!("usak-mcp {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("usak-mcp: bilinmeyen argüman: {other}");
                return ExitCode::FAILURE;
            }
        }
    }
    run_stdio()
}

#[cfg(test)]
mod tests {
    use super::*;
    use usak_ipc::AckPayload;

    struct FakeBackend {
        calls: usize,
        last: &'static str,
        reply: Option<ResponsePayload>,
        error: Option<String>,
    }

    impl FakeBackend {
        fn ack() -> Self {
            Self {
                calls: 0,
                last: "",
                reply: Some(ResponsePayload::Ack(AckPayload {
                    ok: true,
                    message: "tamam".to_string(),
                })),
                error: None,
            }
        }

        fn failing(message: &str) -> Self {
            Self {
                calls: 0,
                last: "",
                reply: None,
                error: Some(message.to_string()),
            }
        }
    }

    impl Backend for FakeBackend {
        fn request(&mut self, body: RequestBody) -> Result<ResponsePayload, String> {
            self.calls += 1;
            self.last = match body {
                RequestBody::HealthGet => "health.get",
                RequestBody::SessionList => "session.list",
                RequestBody::SessionResume { .. } => "session.resume",
                RequestBody::ConversationHistory { .. } => "conversation.history",
                RequestBody::ChatSend { .. } => "chat.send",
                RequestBody::ChatCancel { .. } => "chat.cancel",
                RequestBody::VoiceListenToggle { .. } => "voice.listen.toggle",
                RequestBody::VoiceAudioStop => "voice.audio.stop",
                _ => "other",
            };
            if let Some(error) = &self.error {
                return Err(error.clone());
            }
            self.reply
                .take()
                .ok_or_else(|| "sahte yanıt yok".to_string())
        }
    }

    fn call(server: &mut Server<FakeBackend>, request: Value) -> Value {
        let response = server.handle_line(&request.to_string()).expect("yanıt");
        serde_json::from_str(&response).unwrap()
    }

    #[test]
    fn initialize_reports_tools_capability() {
        let mut server = Server::new(FakeBackend::ack());
        let response = call(
            &mut server,
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        );
        assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
        assert!(response["result"]["capabilities"]["tools"].is_object());
        assert_eq!(response["result"]["serverInfo"]["name"], "usak");
    }

    #[test]
    fn initialize_falls_back_for_unknown_protocol() {
        let mut server = Server::new(FakeBackend::ack());
        let response = call(
            &mut server,
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}),
        );
        assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
    }

    #[test]
    fn tools_list_contains_core_tools() {
        let mut server = Server::new(FakeBackend::ack());
        let response = call(
            &mut server,
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        );
        let names: Vec<&str> = response["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        for expected in [
            "usak_status",
            "usak_list_sessions",
            "usak_resume_session",
            "usak_get_history",
            "usak_send_message",
            "usak_toggle_listen",
            "usak_cancel",
            "usak_stop_audio",
        ] {
            assert!(names.contains(&expected), "eksik araç: {expected}");
        }
    }

    #[test]
    fn notification_gets_no_response() {
        let mut server = Server::new(FakeBackend::ack());
        assert!(server
            .handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .is_none());
    }

    #[test]
    fn parse_error_and_unknown_method_are_jsonrpc_errors() {
        let mut server = Server::new(FakeBackend::ack());
        let parsed: Value = serde_json::from_str(&server.handle_line("{bozuk").unwrap()).unwrap();
        assert_eq!(parsed["error"]["code"], -32700);
        let unknown = call(
            &mut server,
            json!({"jsonrpc":"2.0","id":3,"method":"does/not/exist"}),
        );
        assert_eq!(unknown["error"]["code"], -32601);
    }

    #[test]
    fn stop_audio_calls_backend_and_returns_result() {
        let mut server = Server::new(FakeBackend::ack());
        let response = call(
            &mut server,
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"usak_stop_audio","arguments":{}}}),
        );
        assert_eq!(response["result"]["isError"], false);
        assert!(response["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("tamam"));
    }

    #[test]
    fn backend_error_becomes_tool_error() {
        let mut server = Server::new(FakeBackend::failing("daemon çalışmıyor"));
        let response = call(
            &mut server,
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"usak_status","arguments":{}}}),
        );
        assert_eq!(response["result"]["isError"], true);
        assert_eq!(
            response["result"]["content"][0]["text"],
            "daemon çalışmıyor"
        );
    }

    #[test]
    fn missing_required_argument_is_tool_error() {
        let mut server = Server::new(FakeBackend::ack());
        let response = call(
            &mut server,
            json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"usak_send_message","arguments":{}}}),
        );
        assert_eq!(response["result"]["isError"], true);
        assert!(response["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("text"));
    }
}
