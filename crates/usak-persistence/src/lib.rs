//! USAK yerel SQLite kalıcılığı.
//!
//! Ajan oturumları, yerel konuşmalar ve mesaj geçmişi burada saklanır.
//! Kimlik bilgileri, token'lar ve ham ses kayıtları bu veritabanına yazılmaz.

use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

const SCHEMA_VERSION: i32 = 1;

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("SQLite hatası: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("veritabanı kilidi zehirlendi")]
    LockPoisoned,
    #[error("serde hatası: {0}")]
    Serde(#[from] serde_json::Error),
}

/// Kalıcı ajan oturumu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAgentSession {
    pub local_session_id: String,
    pub agent_id: String,
    pub agent_type: String,
    pub remote_session_id: String,
    pub working_directory: String,
    pub protocol_version: u32,
    pub capabilities_json: String,
    pub created_at: String,
    pub updated_at: String,
    pub last_known_state: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredConversation {
    pub id: String,
    pub session_id: String,
    pub title: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessage {
    pub id: String,
    pub conversation_id: String,
    pub session_id: String,
    pub role: String,
    pub text: String,
    pub complete: bool,
    pub turn_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct NewAgentSession<'a> {
    pub local_session_id: &'a str,
    pub agent_id: &'a str,
    pub agent_type: &'a str,
    pub remote_session_id: &'a str,
    pub working_directory: &'a str,
    pub protocol_version: u32,
    pub capabilities_json: &'a str,
    pub last_known_state: &'a str,
}

pub struct Persistence {
    connection: Mutex<Connection>,
}

impl Persistence {
    /// Veritabanını açar, WAL/foreign key ayarlarını uygular ve migration çalıştırır.
    pub fn open(path: &Path) -> Result<Self, PersistenceError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "busy_timeout", 5000)?;
        let persistence = Self {
            connection: Mutex::new(connection),
        };
        persistence.migrate()?;
        Ok(persistence)
    }

    /// Bellek içi veritabanı (yalnızca testler için).
    pub fn open_in_memory() -> Result<Self, PersistenceError> {
        let connection = Connection::open_in_memory()?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        let persistence = Self {
            connection: Mutex::new(connection),
        };
        persistence.migrate()?;
        Ok(persistence)
    }

    fn migrate(&self) -> Result<(), PersistenceError> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let version: i32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            let tx = connection.transaction()?;
            tx.execute_batch(
                r#"
                CREATE TABLE IF NOT EXISTS agent_sessions (
                    local_session_id TEXT PRIMARY KEY,
                    agent_id TEXT NOT NULL,
                    agent_type TEXT NOT NULL,
                    remote_session_id TEXT NOT NULL,
                    working_directory TEXT NOT NULL,
                    protocol_version INTEGER NOT NULL,
                    capabilities_json TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    last_known_state TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_agent_sessions_remote
                    ON agent_sessions(remote_session_id);
                CREATE TABLE IF NOT EXISTS conversations (
                    id TEXT PRIMARY KEY,
                    session_id TEXT NOT NULL REFERENCES agent_sessions(local_session_id) ON DELETE CASCADE,
                    title TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS messages (
                    id TEXT PRIMARY KEY,
                    conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
                    session_id TEXT NOT NULL,
                    role TEXT NOT NULL CHECK(role IN ('user','agent')),
                    text TEXT NOT NULL,
                    complete INTEGER NOT NULL,
                    turn_id TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_messages_conversation
                    ON messages(conversation_id, created_at);
                "#,
            )?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Yeni ajan oturumu ve ona bağlı konuşmayı tek transaction içinde kaydeder.
    pub fn create_session_with_conversation(
        &self,
        new_session: &NewAgentSession<'_>,
    ) -> Result<(StoredAgentSession, StoredConversation), PersistenceError> {
        let now = Utc::now().to_rfc3339();
        let conversation_id = Uuid::new_v4().to_string();
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let tx = connection.transaction()?;
        tx.execute(
            "INSERT INTO agent_sessions (local_session_id, agent_id, agent_type, remote_session_id, working_directory, protocol_version, capabilities_json, created_at, updated_at, last_known_state) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                new_session.local_session_id,
                new_session.agent_id,
                new_session.agent_type,
                new_session.remote_session_id,
                new_session.working_directory,
                new_session.protocol_version,
                new_session.capabilities_json,
                now,
                now,
                new_session.last_known_state,
            ],
        )?;
        tx.execute(
            "INSERT INTO conversations (id, session_id, title, created_at, updated_at) VALUES (?1,?2,NULL,?3,?3)",
            params![conversation_id, new_session.local_session_id, now],
        )?;
        tx.commit()?;
        Ok((
            StoredAgentSession {
                local_session_id: new_session.local_session_id.to_string(),
                agent_id: new_session.agent_id.to_string(),
                agent_type: new_session.agent_type.to_string(),
                remote_session_id: new_session.remote_session_id.to_string(),
                working_directory: new_session.working_directory.to_string(),
                protocol_version: new_session.protocol_version,
                capabilities_json: new_session.capabilities_json.to_string(),
                created_at: now.clone(),
                updated_at: now.clone(),
                last_known_state: new_session.last_known_state.to_string(),
            },
            StoredConversation {
                id: conversation_id,
                session_id: new_session.local_session_id.to_string(),
                title: None,
                created_at: now.clone(),
                updated_at: now,
            },
        ))
    }

    pub fn get_session(
        &self,
        local_session_id: &str,
    ) -> Result<Option<StoredAgentSession>, PersistenceError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        connection
            .query_row(
                "SELECT local_session_id, agent_id, agent_type, remote_session_id, working_directory, protocol_version, capabilities_json, created_at, updated_at, last_known_state FROM agent_sessions WHERE local_session_id=?1",
                params![local_session_id],
                map_session,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn list_sessions(&self) -> Result<Vec<StoredAgentSession>, PersistenceError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let mut statement = connection.prepare(
            "SELECT local_session_id, agent_id, agent_type, remote_session_id, working_directory, protocol_version, capabilities_json, created_at, updated_at, last_known_state FROM agent_sessions ORDER BY updated_at DESC",
        )?;
        let rows = statement.query_map([], map_session)?;
        let mut sessions = Vec::new();
        for row in rows {
            sessions.push(row?);
        }
        Ok(sessions)
    }

    pub fn update_session_state(
        &self,
        local_session_id: &str,
        state: &str,
        capabilities_json: Option<&str>,
    ) -> Result<(), PersistenceError> {
        let now = Utc::now().to_rfc3339();
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        if let Some(json) = capabilities_json {
            connection.execute(
                "UPDATE agent_sessions SET last_known_state=?2, updated_at=?3, capabilities_json=?4 WHERE local_session_id=?1",
                params![local_session_id, state, now, json],
            )?;
        } else {
            connection.execute(
                "UPDATE agent_sessions SET last_known_state=?2, updated_at=?3 WHERE local_session_id=?1",
                params![local_session_id, state, now],
            )?;
        }
        Ok(())
    }

    pub fn get_conversation_for_session(
        &self,
        session_id: &str,
    ) -> Result<Option<StoredConversation>, PersistenceError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        connection
            .query_row(
                "SELECT id, session_id, title, created_at, updated_at FROM conversations WHERE session_id=?1 ORDER BY created_at ASC LIMIT 1",
                params![session_id],
                map_conversation,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn get_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Option<StoredConversation>, PersistenceError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        connection
            .query_row(
                "SELECT id, session_id, title, created_at, updated_at FROM conversations WHERE id=?1",
                params![conversation_id],
                map_conversation,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn create_user_message(
        &self,
        conversation_id: &str,
        session_id: &str,
        text: &str,
        turn_id: &str,
    ) -> Result<StoredMessage, PersistenceError> {
        let now = Utc::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let tx = connection.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO messages (id, conversation_id, session_id, role, text, complete, turn_id, created_at, updated_at) VALUES (?1,?2,?3,'user',?4,1,?5,?6,?6)",
            params![id, conversation_id, session_id, text, turn_id, now],
        )?;
        tx.execute(
            "UPDATE conversations SET updated_at=?2 WHERE id=?1",
            params![conversation_id, now],
        )?;
        tx.commit()?;
        Ok(StoredMessage {
            id,
            conversation_id: conversation_id.to_string(),
            session_id: session_id.to_string(),
            role: "user".to_string(),
            text: text.to_string(),
            complete: true,
            turn_id: Some(turn_id.to_string()),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn create_agent_message(
        &self,
        conversation_id: &str,
        session_id: &str,
        turn_id: &str,
    ) -> Result<StoredMessage, PersistenceError> {
        let now = Utc::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        connection.execute(
            "INSERT INTO messages (id, conversation_id, session_id, role, text, complete, turn_id, created_at, updated_at) VALUES (?1,?2,?3,'agent','',0,?4,?5,?5)",
            params![id, conversation_id, session_id, turn_id, now],
        )?;
        Ok(StoredMessage {
            id,
            conversation_id: conversation_id.to_string(),
            session_id: session_id.to_string(),
            role: "agent".to_string(),
            text: String::new(),
            complete: false,
            turn_id: Some(turn_id.to_string()),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn append_agent_delta(
        &self,
        message_id: &str,
        delta: &str,
    ) -> Result<(), PersistenceError> {
        let now = Utc::now().to_rfc3339();
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        connection.execute(
            "UPDATE messages SET text = text || ?2, updated_at=?3 WHERE id=?1",
            params![message_id, delta, now],
        )?;
        Ok(())
    }

    /// Ajan mesajını nihai metinle kapatır. Nihai snapshot delta'ların üzerine
    /// yazmaz; metin zaten akışla birleştirilmiştir. Boşsa sağlanan metin kullanılır.
    pub fn complete_agent_message(
        &self,
        message_id: &str,
        final_text: Option<&str>,
    ) -> Result<(), PersistenceError> {
        let now = Utc::now().to_rfc3339();
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        if let Some(text) = final_text {
            let existing: String = connection
                .query_row(
                    "SELECT text FROM messages WHERE id=?1",
                    params![message_id],
                    |row| row.get(0),
                )
                .optional()?
                .unwrap_or_default();
            if existing.is_empty() && !text.is_empty() {
                connection.execute(
                    "UPDATE messages SET text=?2, complete=1, updated_at=?3 WHERE id=?1",
                    params![message_id, text, now],
                )?;
                return Ok(());
            }
        }
        connection.execute(
            "UPDATE messages SET complete=1, updated_at=?2 WHERE id=?1",
            params![message_id, now],
        )?;
        Ok(())
    }

    pub fn list_messages(
        &self,
        conversation_id: &str,
        limit: u32,
    ) -> Result<Vec<StoredMessage>, PersistenceError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let mut statement = connection.prepare(
            "SELECT id, conversation_id, session_id, role, text, complete, turn_id, created_at, updated_at FROM messages WHERE conversation_id=?1 ORDER BY created_at ASC, rowid ASC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![conversation_id, limit], map_message)?;
        let mut messages = Vec::new();
        for row in rows {
            messages.push(row?);
        }
        Ok(messages)
    }
}

fn map_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredAgentSession> {
    Ok(StoredAgentSession {
        local_session_id: row.get(0)?,
        agent_id: row.get(1)?,
        agent_type: row.get(2)?,
        remote_session_id: row.get(3)?,
        working_directory: row.get(4)?,
        protocol_version: row.get(5)?,
        capabilities_json: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        last_known_state: row.get(9)?,
    })
}

fn map_conversation(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredConversation> {
    Ok(StoredConversation {
        id: row.get(0)?,
        session_id: row.get(1)?,
        title: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

fn map_message(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMessage> {
    let complete: i64 = row.get(5)?;
    Ok(StoredMessage {
        id: row.get(0)?,
        conversation_id: row.get(1)?,
        session_id: row.get(2)?,
        role: row.get(3)?,
        text: row.get(4)?,
        complete: complete != 0,
        turn_id: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_session(id: &str) -> NewAgentSession<'_> {
        NewAgentSession {
            local_session_id: id,
            agent_id: "opencode",
            agent_type: "opencode",
            remote_session_id: "ses_remote_1",
            working_directory: "/tmp",
            protocol_version: 1,
            capabilities_json: "{\"streaming\":true}",
            last_known_state: "ready",
        }
    }

    #[test]
    fn session_conversation_and_messages_survive_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("usak.db");
        let remote_id;
        {
            let persistence = Persistence::open(&db_path).unwrap();
            let (session, conversation) = persistence
                .create_session_with_conversation(&new_session("local-1"))
                .unwrap();
            assert_eq!(session.local_session_id, "local-1");
            assert_eq!(conversation.session_id, "local-1");
            remote_id = session.remote_session_id.clone();
            let user = persistence
                .create_user_message(&conversation.id, "local-1", "Merhaba", "turn-1")
                .unwrap();
            assert_eq!(user.role, "user");
            let agent = persistence
                .create_agent_message(&conversation.id, "local-1", "turn-1")
                .unwrap();
            persistence.append_agent_delta(&agent.id, "Mer").unwrap();
            persistence.append_agent_delta(&agent.id, "haba").unwrap();
            persistence.complete_agent_message(&agent.id, None).unwrap();
            persistence
                .update_session_state("local-1", "closed", None)
                .unwrap();
        }
        let persistence = Persistence::open(&db_path).unwrap();
        let session = persistence.get_session("local-1").unwrap().unwrap();
        assert_eq!(session.remote_session_id, remote_id);
        assert_eq!(session.last_known_state, "closed");
        let conversation = persistence
            .get_conversation_for_session("local-1")
            .unwrap()
            .unwrap();
        let messages = persistence.list_messages(&conversation.id, 50).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[1].text, "Merhaba");
        assert!(messages[1].complete);
        assert_eq!(messages[1].role, "agent");
    }

    #[test]
    fn final_snapshot_only_fills_empty_agent_text() {
        let persistence = Persistence::open_in_memory().unwrap();
        let (_, conversation) = persistence
            .create_session_with_conversation(&new_session("local-2"))
            .unwrap();
        let agent = persistence
            .create_agent_message(&conversation.id, "local-2", "turn-2")
            .unwrap();
        persistence
            .complete_agent_message(&agent.id, Some("final metin"))
            .unwrap();
        let messages = persistence.list_messages(&conversation.id, 10).unwrap();
        assert_eq!(messages[0].text, "final metin");
        assert!(messages[0].complete);

        let agent2 = persistence
            .create_agent_message(&conversation.id, "local-2", "turn-3")
            .unwrap();
        persistence
            .append_agent_delta(&agent2.id, "delta metin")
            .unwrap();
        persistence
            .complete_agent_message(&agent2.id, Some("delta metin"))
            .unwrap();
        let messages = persistence.list_messages(&conversation.id, 10).unwrap();
        assert_eq!(messages[1].text, "delta metin");
    }
}
