use std::path::{Path, PathBuf};

use crate::Result;

#[derive(Debug, Clone)]
pub(crate) struct PlatformVolume {
    pub key: String,
    pub label: String,
    pub file_system: String,
    pub mount_root: PathBuf,
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::{identify_volume, resolve_volume};

#[cfg(not(windows))]
mod portable;
#[cfg(not(windows))]
pub(crate) use portable::{identify_volume, resolve_volume};

pub(crate) fn canonicalize(path: &Path) -> Result<PathBuf> {
    dunce::canonicalize(path).map_err(|source| crate::CatalogError::PathIo {
        path: path.to_path_buf(),
        source,
    })
}
