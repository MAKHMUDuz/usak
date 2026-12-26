//! Tipli kimlikler.
//!
//! Her kimlik ayrı bir newtype'tır; `AgentId` ile `SessionId` birbirine yanlışlıkla
//! atanamaz. İç kimlikler UUID tabanlıdır, dış protokol kimlikleri doğrulanmış
//! opak string'lerdir.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

macro_rules! uuid_newtype {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Yeni benzersiz (UUID v4) kimlik üretir.
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// Var olan bir UUID'den sarar.
            pub const fn from_uuid(value: Uuid) -> Self {
                Self(value)
            }

            /// Altındaki UUID'ye erişir.
            pub const fn as_uuid(&self) -> &Uuid {
                &self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Ok(Self(Uuid::parse_str(value)?))
            }
        }
    };
}

uuid_newtype!(
    /// JARVIS oturum kaydının kimliği (harici ajan oturumundan ayrıdır).
    SessionId
);
uuid_newtype!(
    /// JARVIS konuşma kimliği (kullanıcı ile JARVIS arasındaki sohbet).
    ConversationId
);
uuid_newtype!(
    /// JARVIS mesaj kaydının kimliği.
    MessageId
);
uuid_newtype!(
    /// Bir kullanıcı/ajan turu kimliği.
    TurnId
);
uuid_newtype!(
    /// JARVIS görev kaydı kimliği.
    TaskId
);
uuid_newtype!(
    /// İzin isteği kaydı kimliği.
    PermissionRequestId
);

/// Doğrulanmış string tabanlı kimlik hatası.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdError {
    Empty(&'static str),
    TooLong {
        kind: &'static str,
        max: usize,
        actual: usize,
    },
    InvalidCharacter {
        kind: &'static str,
        ch: char,
    },
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty(kind) => write!(f, "{kind} boş olamaz"),
            Self::TooLong { kind, max, actual } => {
                write!(f, "{kind} çok uzun: {actual} bayt (en fazla {max})")
            }
            Self::InvalidCharacter { kind, ch } => {
                write!(f, "{kind} geçersiz karakter içeriyor: {ch:?}")
            }
        }
    }
}

impl std::error::Error for IdError {}

macro_rules! string_id {
    ($(#[$meta:meta])* $name:ident, $kind:literal, $max:expr, $allowed:expr) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            /// Girdiyi doğrulayarak kimlik oluşturur.
            pub fn parse(value: impl Into<String>) -> Result<Self, IdError> {
                let value = value.into();
                if value.is_empty() {
                    return Err(IdError::Empty($kind));
                }
                if value.len() > $max {
                    return Err(IdError::TooLong {
                        kind: $kind,
                        max: $max,
                        actual: value.len(),
                    });
                }
                let allowed = $allowed;
                if let Some(ch) = value.chars().find(|ch| ch.is_control() || !allowed(*ch)) {
                    return Err(IdError::InvalidCharacter { kind: $kind, ch });
                }
                Ok(Self(value))
            }

            /// Doğrulanmış değerin metin görünümü.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl FromStr for $name {
            type Err = IdError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::parse(value)
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::parse(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

const MAX_AGENT_ID_BYTES: usize = 64;
const MAX_OPAQUE_ID_BYTES: usize = 256;
const MAX_TERMINAL_ID_BYTES: usize = 128;

string_id!(
    /// Ajan kayıt kimliği (ör. `opencode`, `codex`).
    AgentId,
    "AgentId",
    MAX_AGENT_ID_BYTES,
    |ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '_' | '.')
);

string_id!(
    /// Harici ajanın kendi oturum kimliği (protokolden opak olarak gelir).
    AgentSessionId,
    "AgentSessionId",
    MAX_OPAQUE_ID_BYTES,
    |_ch: char| true
);

string_id!(
    /// Ajan protokolündeki araç çağrısı kimliği.
    ToolCallId,
    "ToolCallId",
    MAX_OPAQUE_ID_BYTES,
    |_ch: char| true
);

string_id!(
    /// Terminal oturum/komut kimliği.
    TerminalId,
    "TerminalId",
    MAX_TERMINAL_ID_BYTES,
    |_ch: char| true
);
