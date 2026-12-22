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
    let result = read(library, &settings.get(), &path);
    let _ = std::fs::remove_file(&path);
    let restored = Settings {
        proxy: settings.get().proxy,
        ..result?
    };
    settings.set(&restored)?;
    Ok(restored)
}

/// The backup's Settings. One it does not mention, because an older Kumo made it, keeps
/// its value in `current`.
fn read(library: &LibraryRepo, current: &Settings, path: &Path) -> Result<Settings> {
    let json: String = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?
        .query_row("SELECT json FROM backup_settings", [], |r| r.get(0))
        .map_err(|_| invalid())?;
    let saved: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&json).map_err(|_| invalid())?;
    let mut merged = serde_json::to_value(current).map_err(|_| invalid())?;
    if let Some(fields) = merged.as_object_mut() {
        fields.extend(saved);
    }
    let settings = serde_json::from_value(merged).map_err(|_| invalid())?;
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
    use crate::library::create_at;
    use crate::settings::EqPreset;
    use rusqlite::types::Value;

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

    /// Every kind of data of the user's, as one line each, to compare.
    fn everything(library: &LibraryRepo, settings: &SettingsRepo) -> Vec<String> {
        let db = library.db();
        let mut all = Vec::new();
        for table in [
            "history_tracks",
            "plays",
            "queues",
            "rule_playlists",
            "headphone_profiles",
            "headphone_devices",
            "taste_reset",
            "analysis",
        ] {
            let mut statement = db
                .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
                .unwrap();
            let columns = statement.column_count();
            let rows = statement
                .query_map([], |r| {
                    (0..columns)
                        .map(|i| r.get::<_, Value>(i).map(|v| format!("{v:?}")))
                        .collect::<rusqlite::Result<Vec<_>>>()
                })
                .unwrap();
            all.extend(rows.map(|r| format!("{table} {}", r.unwrap().join("|"))));
        }
        let settings = settings.get();
        all.push(format!(
            "eq {} {:?} {:?}",
            settings.eq_enabled, settings.eq_gains, settings.eq_presets
        ));
        all
    }

    /// One row of each, and an EQ preset; `n` tells one set of data from another.
    fn use_kumo(library: &LibraryRepo, settings: &SettingsRepo, n: i64) {
        library
            .db()
            .execute_batch(&format!(
                "INSERT INTO history_tracks VALUES ('v{n}', 't', '[]', NULL, NULL, NULL, 100, NULL, 0);
                 INSERT INTO plays VALUES ({n}, 'v{n}', 60, 1, 1);
                 DELETE FROM queues;
                 INSERT INTO queues VALUES ('q{n}', 0, 1, {n}.5, '{{}}');
                 INSERT INTO rule_playlists VALUES ('r{n}', 'Rules', '[]', {n});
                 INSERT INTO headphone_profiles VALUES ({n}, 'HD', 'Preamp: -1 dB', {n});
                 INSERT INTO headphone_devices VALUES ('usb{n}', {n});
                 INSERT OR REPLACE INTO taste_reset VALUES (1, {n});
                 INSERT INTO analysis VALUES ('v{n}', 120, 0, 1, 3, -9, 0.5, 100);"
            ))
            .unwrap();
        settings
            .set(&Settings {
                eq_enabled: true,
                eq_gains: vec![n as i8; 10],
                eq_presets: vec![EqPreset {
                    name: format!("preset {n}"),
                    gains: vec![n as i8; 10],
                }],
                ..Settings::default()
            })
            .unwrap();
    }

    fn repos(dir: &Path) -> (LibraryRepo, SettingsRepo) {
        (
            LibraryRepo::open(&dir.join("kumo.db")).unwrap(),
            SettingsRepo::new(dir.join("settings.json")),
        )
    }

    #[test]
    fn history_queues_rules_and_sound_profiles_come_back_on_another_computer() {
        let [there, here] = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
        let (library, settings) = repos(there.path());
        use_kumo(&library, &settings, 1);
        let wanted = everything(&library, &settings);
        let file = export(&library, &settings, &there.path().join("out")).unwrap();

        let (library, settings) = repos(here.path());
        use_kumo(&library, &settings, 2);
        let bytes = std::fs::read(file).unwrap();
        restore(&library, &settings, &bytes, &here.path().join("tmp")).unwrap();

        let got = everything(&library, &settings);
        // What was worked out from the audio is only added to.
        let analysed: Vec<_> = got.iter().filter(|l| l.starts_with("analysis")).collect();
        assert_eq!(analysed.len(), 2, "{analysed:?}");
        let data = |all: &[String]| -> Vec<String> {
            all.iter()
                .filter(|l| !l.starts_with("analysis"))
                .cloned()
                .collect()
        };
        assert_eq!(data(&got), data(&wanted));
    }

    #[test]
    fn an_m2_backup_restores_and_leaves_what_it_never_held() {
        let dir = tempfile::tempdir().unwrap();
        // M2 had the first three steps of the schema and none of the newer Settings.
        let old = dir.path().join("m2.db");
        create_at(&old, 3)
            .execute_batch(
                r#"INSERT INTO playlists VALUES ('old', 'From M2', 0, 1, 1);
                   CREATE TABLE backup_settings (json TEXT NOT NULL);
                   INSERT INTO backup_settings VALUES ('{"compact":true,"language":"en"}');"#,
            )
            .unwrap();
        let (library, settings) = repos(dir.path());
        library.create_playlist("Later").unwrap();
        use_kumo(&library, &settings, 1);
        let kept = everything(&library, &settings);

        let bytes = std::fs::read(&old).unwrap();
        let restored = restore(&library, &settings, &bytes, &dir.path().join("tmp")).unwrap();

        assert!(restored.compact);
        let names: Vec<_> = library.playlists().unwrap();
        assert!(names.iter().any(|p| p.name == "From M2"));
        assert!(!names.iter().any(|p| p.name == "Later"));
        assert_eq!(everything(&library, &settings), kept);
    }
}
