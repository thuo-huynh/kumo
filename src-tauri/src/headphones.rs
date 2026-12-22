//! Saved headphone profiles, and which output device each one is for.

use std::collections::BTreeMap;
use std::sync::Arc;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::error::{AppError, Code, Result};
use crate::library::{now, LibraryRepo};
use crate::profile::{self, Profile};
use crate::AppState;

/// The text is kept, so a later version can read more of it.
pub const SCHEMA: &str = "
    CREATE TABLE headphone_profiles (
        id INTEGER PRIMARY KEY, name TEXT NOT NULL, source TEXT NOT NULL,
        added_at INTEGER NOT NULL);
    CREATE TABLE headphone_devices (
        device_id TEXT PRIMARY KEY,
        profile_id INTEGER NOT NULL REFERENCES headphone_profiles(id) ON DELETE CASCADE);";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct Headphones {
    pub profiles: Vec<Named>,
    /// Device id to profile id.
    pub devices: BTreeMap<String, i64>,
}

impl LibraryRepo {
    pub fn headphones(&self) -> Result<Headphones> {
        let db = self.db();
        let profiles = db
            .prepare("SELECT id, name FROM headphone_profiles ORDER BY name, id")?
            .query_map([], |r| {
                Ok(Named {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let devices = db
            .prepare("SELECT device_id, profile_id FROM headphone_devices")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Headphones { profiles, devices })
    }

    /// Only a file that reads completely is saved.
    pub fn import_profile(&self, name: &str, source: &str) -> Result<i64> {
        profile::parse(source)?;
        let name: String = name.trim().chars().take(100).collect();
        if name.is_empty() {
            return Err(AppError::new(Code::InvalidInput, "Invalid name"));
        }
        let db = self.db();
        db.execute(
            "INSERT INTO headphone_profiles (name, source, added_at) VALUES (?1, ?2, ?3)",
            params![name, source, now()],
        )?;
        Ok(db.last_insert_rowid())
    }

    pub fn delete_profile(&self, id: i64) -> Result<()> {
        self.db()
            .execute("DELETE FROM headphone_profiles WHERE id = ?1", [id])?;
        Ok(())
    }

    /// `None` leaves the device uncorrected.
    pub fn assign_profile(&self, device: &str, id: Option<i64>) -> Result<()> {
        let db = self.db();
        match id {
            Some(id) => db.execute(
                "INSERT INTO headphone_devices VALUES (?1, ?2)
                 ON CONFLICT (device_id) DO UPDATE SET profile_id = ?2",
                params![device, id],
            )?,
            None => db.execute(
                "DELETE FROM headphone_devices WHERE device_id = ?1",
                [device],
            )?,
        };
        Ok(())
    }

    /// The profile for a device. One that no longer reads is left out.
    pub fn profile_for(&self, device: &str) -> Result<Option<Arc<Profile>>> {
        let source: Option<String> = self
            .db()
            .query_row(
                "SELECT source FROM headphone_profiles p
                 JOIN headphone_devices d ON d.profile_id = p.id WHERE d.device_id = ?1",
                [device],
                |r| r.get(0),
            )
            .optional()?;
        Ok(source.and_then(|s| profile::parse(&s).ok()).map(Arc::new))
    }
}

#[tauri::command]
pub fn headphones_list(state: State<AppState>) -> Result<Headphones> {
    state.library.headphones()
}

#[tauri::command]
pub fn headphones_import(state: State<AppState>, name: String, source: String) -> Result<i64> {
    state.library.import_profile(&name, &source)
}

#[tauri::command]
pub fn headphones_delete(app: AppHandle, state: State<AppState>, id: i64) -> Result<()> {
    state.library.delete_profile(id)?;
    crate::engine::ipc::retune(&app);
    Ok(())
}

#[tauri::command]
pub fn headphones_assign(
    app: AppHandle,
    state: State<AppState>,
    device_id: String,
    profile_id: Option<i64>,
) -> Result<()> {
    state.library.assign_profile(&device_id, profile_id)?;
    crate::engine::ipc::retune(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_follows_its_device_and_a_broken_file_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        let id = repo.import_profile("HD 600", "Preamp: -6 dB").unwrap();
        repo.assign_profile("usb", Some(id)).unwrap();
        assert!(repo.import_profile("Bad", "Preamp: loud").is_err());
        assert_eq!(repo.headphones().unwrap().profiles.len(), 1);
        assert_eq!(repo.profile_for("usb").unwrap().unwrap().preamp_db, -6.0);
        assert!(repo.profile_for("speakers").unwrap().is_none());

        // A backup carries both tables.
        let backup = dir.path().join("backup.db");
        repo.copy_to(&backup).unwrap();
        repo.delete_profile(id).unwrap();
        assert!(repo.headphones().unwrap().devices.is_empty());
        repo.replace_from(&backup).unwrap();
        assert_eq!(repo.headphones().unwrap().devices.get("usb"), Some(&id));
        repo.assign_profile("usb", None).unwrap();
        assert!(repo.profile_for("usb").unwrap().is_none());
    }
}
