//! MediaBot core: everything that does not depend on the desktop shell.
pub mod db;
pub mod dupes;
pub mod hash;
pub mod http;
pub mod matcher;
pub mod media;
pub mod model;
pub mod opensubtitles;
pub mod ops;
pub mod parse;
pub mod provider;
pub mod scan;
pub mod subs;
pub mod template;
pub mod text;
pub mod tmdb;
pub mod tvdb;

pub use tokio_util::sync::CancellationToken;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("network: {0}")]
    Net(String),
    #[error("{service} rejected the credentials")]
    Auth { service: &'static str },
    #[error("{0} is not configured")]
    NotConfigured(&'static str),
    #[error("{service} returned HTTP {status}: {message}")]
    Api { service: &'static str, status: u16, message: String },
    #[error("invalid response: {0}")]
    Json(#[from] serde_json::Error),
    #[error("template: {0}")]
    Template(String),
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}
pub type Result<T> = std::result::Result<T, Error>;
