//! Shared, backwards-compatible user files. Writes stay on the same volume.
use anyhow::{Context, Result};
use serde::{Serialize, de::DeserializeOwned};
use std::{fs, io, os::windows::ffi::OsStrExt, path::Path, ptr::null};
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW, ReplaceFileW,
};

pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
pub fn string(buf: &[u16]) -> String {
    String::from_utf16_lossy(buf.split(|c| *c == 0).next().unwrap_or_default())
}
pub fn read<T: DeserializeOwned>(file: &Path) -> Result<T> {
    let bytes = fs::read(file)?;
    Ok(serde_json::from_slice(
        bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes),
    )?)
}
pub fn write<T: Serialize + ?Sized>(path: &Path, value: &T, backup: Option<&Path>) -> Result<()> {
    save(path, &serde_json::to_vec(value)?, backup)
}
pub fn save(path: &Path, bytes: &[u8], backup: Option<&Path>) -> Result<()> {
    let tmp = path.with_added_extension("new");
    fs::write(&tmp, bytes)?;
    let dest = wide(path);
    let src = wide(&tmp);
    let ok = unsafe {
        if let Some(old) = backup.filter(|_| path.exists()) {
            ReplaceFileW(
                dest.as_ptr(),
                src.as_ptr(),
                wide(old).as_ptr(),
                0,
                null(),
                null(),
            )
        } else {
            MoveFileExW(
                src.as_ptr(),
                dest.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        }
    };
    if ok == 0 {
        return Err(io::Error::last_os_error()).context("无法保存本地配置");
    }
    Ok(())
}
