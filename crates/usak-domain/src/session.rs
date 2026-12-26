//! Oturum durumu tip takma adı.
//!
//! Ürün gereksinimi 7.6'daki oturum durumları `AgentConnectionState` olarak
//! tanımlanmıştır. `SessionState` aynı durum kümesinin okunabilir adıdır.

pub use crate::agent::AgentConnectionState;

/// Bir ajan oturumunun durumu.
pub type SessionState = AgentConnectionState;
