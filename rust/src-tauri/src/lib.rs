#[cfg(target_os = "windows")]
use std::path::PathBuf;

pub mod content;
pub mod crypto;
mod desktop;
#[cfg(target_os = "macos")]
mod mac_startup;
#[cfg(target_os = "macos")]
mod mac_update;
#[cfg(target_os = "macos")]
mod macos;
pub mod media;
pub mod runtime;
mod serial;
pub mod settings;
pub mod store;
pub mod undo;
pub mod utf16;
#[cfg(target_os = "windows")]
pub mod win32;

#[cfg(target_os = "windows")]
fn data_dir() -> PathBuf {
    resolve_data_dir(
        std::env::var_os("CLIPSHELF_DATA_DIR").map(PathBuf::from),
        std::env::var_os("APPDATA").map(PathBuf::from),
    )
}

#[cfg(target_os = "windows")]
fn resolve_data_dir(override_dir: Option<PathBuf>, appdata: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = override_dir {
        return dir;
    }
    match appdata {
        Some(appdata) if !appdata.as_os_str().is_empty() => appdata.join("ClipShelf-rs"),
        _ => std::env::temp_dir().join("ClipShelf-rs"),
    }
}

pub fn run() {
    desktop::run();
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    #[test]
    fn data_dir_is_separate_from_electron_and_accepts_isolation() {
        let base = PathBuf::from("synthetic-appdata");
        assert_eq!(
            resolve_data_dir(None, Some(base.clone())),
            base.join("ClipShelf-rs")
        );
        assert_eq!(
            resolve_data_dir(Some(PathBuf::from("fixture")), Some(base)),
            PathBuf::from("fixture")
        );
        assert_eq!(
            resolve_data_dir(None, None),
            std::env::temp_dir().join("ClipShelf-rs")
        );
    }
}
