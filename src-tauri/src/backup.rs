//! One backup file (a SQLite database carrying the Settings), and crash reports.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags};

use crate::error::{AppError, Code, Result};
use crate::library::LibraryRepo;
use crate::settings::{Settings, SettingsRepo};

const MAX_BACKUP: usize = 64 * 1024 * 1024;

fn invalid() -> AppError {
    AppError::new(Code::InvalidInput, "Not a Kumo backup")
}

/// Writes `kumo-backup-<stamp>.db` into `dir`.
pub fn export(library: &LibraryRepo, settings: &SettingsRepo, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%3f");
    let path = dir.join(format!("kumo-backup-{stamp}.db"));
    library.copy_to(&path)?;
    let db = Connection::open(&path)?;
    db.execute_batch("CREATE TABLE backup_settings (json TEXT NOT NULL)")?;
    // A proxy password has no place in a file the user may pass around.
    let json = serde_json::to_string(&Settings {
        proxy: String::new(),
        ..settings.get()
    })
    .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
    db.execute("INSERT INTO backup_settings VALUES (?1)", params![json])?;
    Ok(path)
}

/// Replaces the Library and Settings with the backup's. Nothing changes unless all of
/// it can be read.
pub fn restore(
    library: &LibraryRepo,
    settings: &SettingsRepo,
    bytes: &[u8],
    scratch: &Path,
) -> Result<Settings> {
    if bytes.len() > MAX_BACKUP || !bytes.starts_with(b"SQLite format 3\0") {
        return Err(invalid());
    }
    std::fs::create_dir_all(scratch)?;
    let path = scratch.join("restore.db");
    std::fs::write(&path, bytes)?;
    let result = read(library, &path);
    let _ = std::fs::remove_file(&path);
    let restored = Settings {
        proxy: settings.get().proxy,
        ..result?
    };
    settings.set(&restored)?;
    Ok(restored)
}

fn read(library: &LibraryRepo, path: &Path) -> Result<Settings> {
    let json: String = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?
        .query_row("SELECT json FROM backup_settings", [], |r| r.get(0))
        .map_err(|_| invalid())?;
    let settings = serde_json::from_str(&json).map_err(|_| invalid())?;
    library.replace_from(path)?;
    Ok(settings)
}

/// A panic is written to `dir`; nothing is sent anywhere.
pub fn record_crashes(dir: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%3f");
        let report = format!(
            "Kumo {}\n{info}\n{}",
            env!("CARGO_PKG_VERSION"),
            std::backtrace::Backtrace::force_capture()
        );
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(format!("crash-{stamp}.txt")), report);
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_restores_and_a_bad_file_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let library = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        let settings = SettingsRepo::new(dir.path().join("settings.json"));
        library.create_playlist("Kept").unwrap();
        settings
            .set(&Settings {
                compact: true,
                ..Settings::default()
            })
            .unwrap();
        let file = export(&library, &settings, &dir.path().join("out")).unwrap();

        library.create_playlist("Later").unwrap();
        settings.set(&Settings::default()).unwrap();
        let names = || -> Vec<String> {
            library
                .playlists()
                .unwrap()
                .into_iter()
                .map(|p| p.name)
                .collect()
        };
        let scratch = dir.path().join("tmp");
        assert!(restore(&library, &settings, b"nonsense", &scratch).is_err());
        assert!(restore(&library, &settings, b"SQLite format 3\0broken", &scratch).is_err());
        assert!(names().contains(&"Later".to_string()));

        let restored =
            restore(&library, &settings, &std::fs::read(file).unwrap(), &scratch).unwrap();
        assert!(restored.compact && settings.get().compact);
        assert!(names().contains(&"Kept".to_string()));
        assert!(!names().contains(&"Later".to_string()));
    }
}
