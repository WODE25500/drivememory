use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::{
    GetLogicalDriveStringsW, GetVolumeInformationW, GetVolumeNameForVolumeMountPointW,
};

use super::PlatformVolume;
use crate::{CatalogError, Result};

const GUID_BUFFER_LEN: usize = 1024;
const TEXT_BUFFER_LEN: usize = 261;

fn wide_null(value: &std::ffi::OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

fn from_wide_buffer(buffer: &[u16]) -> String {
    let end = buffer
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..end])
        .to_string_lossy()
        .into_owned()
}

fn mount_root_for(path: &Path) -> Result<PathBuf> {
    let root = path
        .ancestors()
        .last()
        .ok_or_else(|| CatalogError::Volume(format!("no root found for {}", path.display())))?;
    let text = root.to_string_lossy();
    let mount = if text.ends_with(['\\', '/']) {
        PathBuf::from(root)
    } else {
        PathBuf::from(format!("{text}\\"))
    };
    Ok(mount)
}

fn volume_guid(mount_root: &Path) -> Result<String> {
    let wide_mount = wide_null(mount_root.as_os_str());
    let mut buffer = [0_u16; GUID_BUFFER_LEN];

    // SAFETY: Both pointers reference valid buffers for the duration of the call.
    // `wide_mount` is NUL-terminated and `buffer` is writable with its exact length.
    let success = unsafe {
        GetVolumeNameForVolumeMountPointW(
            wide_mount.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
        )
    };
    if success == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        return Err(CatalogError::Volume(format!(
            "GetVolumeNameForVolumeMountPointW failed for {} (Windows error {code})",
            mount_root.display()
        )));
    }

    Ok(from_wide_buffer(&buffer))
}

fn volume_information(mount_root: &Path) -> Result<(String, String)> {
    let wide_mount = wide_null(mount_root.as_os_str());
    let mut label = [0_u16; TEXT_BUFFER_LEN];
    let mut file_system = [0_u16; TEXT_BUFFER_LEN];
    let mut serial = 0_u32;
    let mut max_component = 0_u32;
    let mut flags = 0_u32;

    // SAFETY: All pointers reference valid, writable buffers. Input strings are
    // NUL-terminated, and each output buffer length matches the supplied capacity.
    let success = unsafe {
        GetVolumeInformationW(
            wide_mount.as_ptr(),
            label.as_mut_ptr(),
            label.len() as u32,
            &raw mut serial,
            &raw mut max_component,
            &raw mut flags,
            file_system.as_mut_ptr(),
            file_system.len() as u32,
        )
    };
    if success == 0 {
        return Err(CatalogError::Volume(format!(
            "GetVolumeInformationW failed for {}",
            mount_root.display()
        )));
    }

    let label_text = from_wide_buffer(&label);
    let file_system_text = from_wide_buffer(&file_system);
    Ok((label_text, file_system_text))
}

fn identify_volume_at_mount(mount_root: &Path) -> Result<PlatformVolume> {
    let key = volume_guid(mount_root)?;
    let (label, file_system) = volume_information(mount_root)?;
    Ok(PlatformVolume {
        key,
        label,
        file_system,
        mount_root: mount_root.to_path_buf(),
    })
}

pub(crate) fn identify_volume(path: &Path) -> Result<PlatformVolume> {
    let mount_root = mount_root_for(path)?;
    identify_volume_at_mount(&mount_root)
}

pub(crate) fn resolve_volume(volume_key: &str) -> Option<PathBuf> {
    let mut buffer = [0_u16; 4096];

    // SAFETY: The buffer is valid for writes and its capacity is supplied in UTF-16
    // code units. Windows writes at most `buffer.len()` values.
    let length = unsafe { GetLogicalDriveStringsW(buffer.len() as u32, buffer.as_mut_ptr()) };
    if length == 0 || length as usize >= buffer.len() {
        return None;
    }

    let drives = &buffer[..length as usize];
    for segment in drives
        .split(|value| *value == 0)
        .filter(|part| !part.is_empty())
    {
        let root = PathBuf::from(OsString::from_wide(segment));
        if volume_guid(&root).ok().as_deref() == Some(volume_key) {
            return Some(root);
        }
    }
    None
}
