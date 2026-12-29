use std::path::{Path, PathBuf};

use super::PlatformVolume;
use crate::{CatalogError, Result};

pub(crate) fn identify_volume(path: &Path) -> Result<PlatformVolume> {
    let mount_root = path
        .ancestors()
        .last()
        .map(Path::to_path_buf)
        .ok_or_else(|| CatalogError::Volume(format!("no root found for {}", path.display())))?;
    let key = format!("portable:{}", mount_root.to_string_lossy());
    let label = mount_root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| mount_root.to_string_lossy().into_owned());

    Ok(PlatformVolume {
        key,
        label,
        file_system: "portable".to_owned(),
        mount_root,
    })
}

pub(crate) fn resolve_volume(volume_key: &str) -> Option<PathBuf> {
    volume_key
        .strip_prefix("portable:")
        .map(PathBuf::from)
        .filter(|path| path.exists())
}
