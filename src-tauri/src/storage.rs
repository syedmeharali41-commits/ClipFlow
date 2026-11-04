use std::{fs, path::Path};

pub const FOLDERS: &[(&str, &str)] = &[
    ("database", "data"),
    ("images", "images"),
    ("history", "history"),
    ("backups", "backups"),
    ("imports", "imports"),
    ("settings", "settings"),
    ("cache", "caches"),
    ("logs", "logs"),
];

pub fn directories(base: &Path) -> tauri::utils::config::AppDirectoriesOverride {
    tauri::utils::config::AppDirectoriesOverride::Directories(
        tauri::utils::config::AppDirectoryOverrides {
            config: Some(base.to_path_buf()),
            data: Some(base.to_path_buf()),
            local_data: Some(base.join("caches/webview")),
            cache: Some(base.join("caches")),
            log: Some(base.join("logs")),
        },
    )
}

pub fn prepare(base: &Path) -> std::io::Result<()> {
    for (_, name) in FOLDERS {
        fs::create_dir_all(base.join(name))?;
    }
    fs::write(base.join("README.txt"), concat!(
        "ClipFlow — local data\r\n\r\n",
        "data/       Live SQLite history, collections, snippets and preferences. Do not edit while ClipFlow is running.\r\n",
        "images/     Original captured images referenced by the database.\r\n",
        "history/    Readable, date-arranged HTML snapshots created by Export readable history.\r\n",
        "backups/    Default folder for JSON/ZIP backups and saved images.\r\n",
        "imports/    Original imported files, kept for recovery.\r\n",
        "settings/   Window layout. Other preferences live in the database.\r\n",
        "caches/     WebView runtime files. No authoritative clipboard history.\r\n",
        "logs/       Reserved for application diagnostics.\r\n\r\n",
        "The database is the complete current history; readable snapshots update only when requested.\r\n",
        "Readable HTML and exported backups are unencrypted, even when database encryption is enabled.\r\n",
        "For a complete restorable backup use Settings > Storage & backups > Export (ZIP includes images).\r\n",
        "Uninstall from Windows Installed apps. NSIS: select Remove app data to also delete this folder.\r\n",
        "Unchecked, silent uninstall and upgrades keep history. MSI uninstall keeps user data.\r\n",
        "An encryption key in Windows Credential Manager is kept so preserved encrypted backups can still be opened.\r\n"
    ))
}

#[cfg(windows)]
pub fn preserve_window_layout(base: &Path) -> std::io::Result<()> {
    let destination = base.join("settings/window-state.json");
    if !destination.exists() {
        if let Some(roaming) = std::env::var_os("APPDATA") {
            let source = Path::new(&roaming).join("com.clipflow.app/.window-state.json");
            if source.is_file() {
                fs::copy(source, destination)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn preparing_storage_is_nondestructive_and_keeps_every_folder_under_one_root() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("ClipFlow");
        super::prepare(&root).unwrap();
        std::fs::write(root.join("data/clipboard.db"), b"existing history").unwrap();
        super::prepare(&root).unwrap();
        assert_eq!(
            std::fs::read(root.join("data/clipboard.db")).unwrap(),
            b"existing history"
        );
        for (_, name) in super::FOLDERS {
            assert!(root.join(name).is_dir());
        }
    }
}
