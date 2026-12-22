//! The saved Queues. What is in one is the Player's business; here it is just JSON.

use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, Code, Result};
use crate::library::LibraryRepo;

pub const SCHEMA: &str = "
    CREATE TABLE queues (
        id TEXT PRIMARY KEY, sort INTEGER NOT NULL, active INTEGER NOT NULL,
        position_sec REAL NOT NULL, state_json TEXT NOT NULL);";

pub const MAX_QUEUES: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedQueue {
    pub id: String,
    pub active: bool,
    pub position_sec: f64,
    pub state: Value,
}

impl LibraryRepo {
    /// Replaces all of them: one to ten, one of which is active.
    pub fn save_queues(&self, queues: &[SavedQueue]) -> Result<()> {
        if !(1..=MAX_QUEUES).contains(&queues.len())
            || queues.iter().filter(|q| q.active).count() != 1
        {
            return Err(AppError::new(Code::InvalidInput, "Invalid Queues"));
        }
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute("DELETE FROM queues", [])?;
        for (sort, q) in queues.iter().enumerate() {
            tx.execute(
                "INSERT INTO queues VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    q.id,
                    sort as i64,
                    q.active,
                    q.position_sec,
                    q.state.to_string()
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn queues(&self) -> Result<Vec<SavedQueue>> {
        let db = self.db();
        let mut statement =
            db.prepare("SELECT id, active, position_sec, state_json FROM queues ORDER BY sort")?;
        let rows = statement
            .query_map([], |r| {
                Ok(SavedQueue {
                    id: r.get(0)?,
                    active: r.get(1)?,
                    position_sec: r.get(2)?,
                    state: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn save_queue_position(&self, id: &str, position_sec: f64) -> Result<()> {
        self.db().execute(
            "UPDATE queues SET position_sec = ?2 WHERE id = ?1",
            params![id, position_sec],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::repo;

    fn queue(id: &str, active: bool) -> SavedQueue {
        SavedQueue {
            id: id.into(),
            active,
            position_sec: 1.5,
            state: serde_json::json!({ "items": [], "order": [] }),
        }
    }

    #[test]
    fn queues_keep_their_order_and_position_across_a_reopen() {
        let (dir, repo) = repo();
        let mut saved = vec![queue("b", false), queue("a", true)];
        repo.save_queues(&saved).unwrap();
        repo.save_queue_position("a", 42.0).unwrap();
        drop(repo);
        let repo = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        saved[1].position_sec = 42.0;
        assert_eq!(repo.queues().unwrap(), saved);
    }

    #[test]
    fn refuses_none_too_many_or_no_single_active_one() {
        let (_dir, repo) = repo();
        let eleven: Vec<_> = (0..11).map(|i| queue(&i.to_string(), i == 0)).collect();
        for bad in [
            vec![],
            eleven,
            vec![queue("a", false)],
            vec![queue("a", true), queue("b", true)],
        ] {
            assert_eq!(repo.save_queues(&bad).unwrap_err().code, Code::InvalidInput);
        }
    }
}
