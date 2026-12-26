//! OpenCode ACP (Agent Client Protocol v1) adaptörü.
//!
//! OpenCode ayrı bir alt süreç (`opencode acp`) olarak çalıştırılır; stdin/stdout
//! ACP JSON-RPC taşımasıdır, stderr log içindir. Bu crate `agent-client-protocol`
//! 5.10.0 SDK'sının kararlı v1 istemci API'sini kullanır.

pub mod adapter;
pub mod capabilities;
pub mod config;
pub mod connection;
pub mod discovery;
pub mod error;
pub mod events;
pub mod process;
pub mod session;

pub use adapter::OpenCodeAdapter;
pub use config::OpenCodeConfig;
pub use discovery::{discover_binary, DiscoveryReport, OpenCodeBinary};
