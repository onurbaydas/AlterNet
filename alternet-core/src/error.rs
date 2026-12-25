//! Error type shared by every module of the core library.

use thiserror::Error;

pub type Result<T, E = AlterNetError> = std::result::Result<T, E>;

#[derive(Debug, Error)]
pub enum AlterNetError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("could not encode data: {0}")]
    Encode(String),

    #[error("could not decode data: {0}")]
    Decode(String),

    #[error("cryptographic operation failed: {0}")]
    Crypto(String),

    #[error("signature is not valid")]
    SignatureInvalid,

    #[error("block {expected} failed verification (got {computed})")]
    HashMismatch { expected: String, computed: String },

    #[error("block {0} is not available")]
    BlockNotFound(String),

    #[error("content graph is malformed: {0}")]
    DagCorrupted(String),

    #[error("storage quota exceeded: {used} of {quota} bytes used")]
    QuotaExceeded { used: u64, quota: u64 },

    #[error("invalid address `{0}`")]
    InvalidAddress(String),

    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("name `{0}` is not known")]
    UnknownName(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("record rejected: {0}")]
    RecordRejected(String),

    #[error("network error: {0}")]
    Network(String),

    #[error("this content is encrypted; a passphrase is required")]
    PassphraseRequired,

    #[error("application error: {0}")]
    App(#[from] crate::apps::AppError),

    #[error("configuration error: {0}")]
    Config(String),
}
