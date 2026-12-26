//! Masaüstü kabuğundan gelen küçük komutlar: global kısayol ile dinlemeyi
//! başlat/durdur (dikte mantığı).

use std::time::Duration;

use usak_config::UsakPaths;
use usak_ipc::{ClientError, IpcClient, RequestBody, ResponsePayload};

const IPC_TIMEOUT: Duration = Duration::from_secs(10);

/// `--toggle-listen` modu: çalışan daemon'daki etkin oturumu bulur, gerekirse
/// sürdürür ve `voice.listen.toggle` gönderir. Kayıt yokken dinlemeyi başlatır;
/// kayıt varken bitirir ve nihai transkripti ajana yollar.
pub fn toggle_listen_from_env() -> Result<String, String> {
    let paths = UsakPaths::from_env().map_err(|error| format!("yapılandırma hatası: {error}"))?;
    let mut client = IpcClient::connect(paths.socket_path(), IPC_TIMEOUT)
        .map_err(|error| format!("daemon bağlantısı kurulamadı: {error}"))?;

    let sessions = match client
        .request(RequestBody::SessionList)
        .map_err(|error| format!("oturum listesi alınamadı: {error}"))?
    {
        ResponsePayload::SessionList(payload) => payload.sessions,
        _ => return Err("oturum listesi beklenmeyen yanıt döndürdü".to_string()),
    };
    let session = sessions
        .iter()
        .find(|session| session.state == "ready" || session.state == "busy")
        .or_else(|| sessions.iter().find(|session| session.state != "closed"))
        .ok_or_else(|| "Açık bir USAK oturumu yok.".to_string())?;

    let conversation_id = if session.state == "needs_resume" {
        match client
            .request(RequestBody::SessionResume {
                local_session_id: session.local_session_id.clone(),
            })
            .map_err(|error| format!("oturum sürdürülemedi: {error}"))?
        {
            ResponsePayload::SessionSummary(summary) => summary.conversation_id,
            _ => return Err("oturum sürdürme beklenmeyen yanıt döndürdü".to_string()),
        }
    } else {
        session.conversation_id.clone()
    };

    match client
        .request(RequestBody::VoiceListenToggle { conversation_id })
        .map_err(format_daemon_error)?
    {
        ResponsePayload::Ack(ack) if ack.ok => Ok(ack.message),
        ResponsePayload::Ack(ack) => Err(ack.message),
        _ => Err("beklenmeyen yanıt".to_string()),
    }
}

fn format_daemon_error(error: ClientError) -> String {
    match error {
        ClientError::Daemon(error) => error.message,
        other => other.to_string(),
    }
}
