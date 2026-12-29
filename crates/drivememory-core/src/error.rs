use std::io;
use std::path::PathBuf;

use thiserror::Error;

pub type Result<T> = std::result::Result<T, CatalogError>;

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("cannot access path {path}: {source}")]
    PathIo {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("cannot open index database {path}: {source}")]
    DatabaseOpen {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },

    #[error("index database operation failed: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("index schema version {found} is newer than supported version {supported}")]
    UnsupportedSchema { found: i32, supported: i32 },

    #[error("volume identification failed: {0}")]
    Volume(String),

    #[error("source path is not valid UTF-8: {0}")]
    NonUtf8Path(PathBuf),
}
