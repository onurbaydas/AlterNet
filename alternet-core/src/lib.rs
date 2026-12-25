//! Core library of AlterNet, a peer-to-peer network for publishing and reading websites.
//!
//! [`client::Client`] is the entry point used by the command line tool, the
//! node and the browser. The other modules are its building blocks.

pub mod apps;
pub mod board;
pub mod client;
pub mod config;
pub mod content;
pub mod crypto;
pub mod error;
pub mod exchange;
pub mod identity;
pub mod library;
pub mod names;
pub mod network;
pub mod onion;
pub mod record;
pub mod socks5;
pub mod types;
pub mod util;

pub use client::Client;
pub use config::{Config, Privacy};
pub use error::{AlterNetError, Result};
pub use identity::Author;
pub use libp2p;

/// Logs to standard error. `RUST_LOG` overrides `default_filter`.
pub fn init_tracing(default_filter: &str) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_filter));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .with_writer(std::io::stderr)
        .try_init();
}
