//! Sends listens to ListenBrainz. What could not be sent waits in the database. The user
//! token is sealed by Windows like the YouTube sign-in, and is in no backup or log.

use std::path::PathBuf;

use async_trait::async_trait;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{AppError, Code, Result};
use crate::history::{counts, Play};
use crate::library::LibraryRepo;
use crate::model::Track;
use crate::origin::{is_youtube, Origin};
use crate::premium::Vault;

/// Schema step: listens on their way out. Sent ones stay a while, so that one listen,
/// recorded again as it goes on, is not sent twice.
pub const SCHEMA: &str = "
    CREATE TABLE scrobbles (
        started_at INTEGER NOT NULL, video_id TEXT NOT NULL, listen_json TEXT NOT NULL,
        sent INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (started_at, video_id));";

/// Listens in one request.
const BATCH: i64 = 50;
const KEEP_SENT_MS: i64 = 14 * 24 * 60 * 60 * 1000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub token: String,
    pub user_name: String,
}

/// The sealed file the token lives in.
pub struct Store {
    path: PathBuf,
    vault: Box<dyn Vault>,
}

impl Store {
    pub fn new(path: PathBuf, vault: Box<dyn Vault>) -> Self {
        Self { path, vault }
    }

    pub fn supported(&self) -> bool {
        self.vault.available()
    }

    pub fn load(&self) -> Option<Account> {
        if !self.supported() {
            return None;
        }
        let plain = self.vault.open(&std::fs::read(&self.path).ok()?).ok()?;
        serde_json::from_slice(&plain).ok()
    }

    pub fn save(&self, account: &Account) -> Result<()> {
        if !self.supported() {
            return Err(AppError::new(Code::Internal, "Scrobbling needs Windows"));
        }
        let plain = serde_json::to_vec(account)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        let sealed = self.vault.seal(&plain)?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temp = self.path.with_extension("tmp");
        std::fs::write(&temp, sealed)?;
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }

    pub fn clear(&self) -> Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

/// What became of a submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// The service will never take these listens.
    Rejected,
    /// The token is no good.
    Unauthorized,
    /// Offline, busy or broken: try again later.
    Later,
}

#[async_trait]
pub trait Service: Send + Sync {
    /// The user's name, or `None` for a token that is not valid.
    async fn validate(&self, token: &str) -> Result<Option<String>>;
    async fn submit(&self, token: &str, body: &Value) -> Outcome;
}

pub struct ListenBrainz(pub reqwest::Client);

const API: &str = "https://api.listenbrainz.org/1";

#[async_trait]
impl Service for ListenBrainz {
    async fn validate(&self, token: &str) -> Result<Option<String>> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let answer: Value = self
            .0
            .get(format!("{API}/validate-token"))
            .header("Authorization", format!("Token {token}"))
            .send()
            .await
            .map_err(network)?
            .error_for_status()
            .map_err(network)?
            .json()
            .await
            .map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
        Ok((answer["valid"] == true)
            .then(|| answer["user_name"].as_str().unwrap_or_default().to_string()))
    }

    async fn submit(&self, token: &str, body: &Value) -> Outcome {
        let sent = self
            .0
            .post(format!("{API}/submit-listens"))
            .header("Authorization", format!("Token {token}"))
            .json(body)
            .send()
            .await;
        match sent.map(|response| response.status().as_u16()) {
            Ok(200..=299) => Outcome::Sent,
            Ok(400) => Outcome::Rejected,
            Ok(401) => Outcome::Unauthorized,
            _ => Outcome::Later,
        }
    }
}

/// Spoken words and radio stations are not scrobbled.
fn is_music(video_id: &str) -> bool {
    matches!(Origin::of(video_id), Origin::Youtube | Origin::Local)
}

/// `track_metadata`, or `None` where ListenBrainz's two required names are not both there.
fn metadata(track: &Track) -> Option<Value> {
    let artist = track.artists.join(", ");
    if !is_music(&track.video_id) || artist.is_empty() || track.title.is_empty() {
        return None;
    }
    let mut info = json!({ "media_player": "Kumo", "submission_client": "Kumo" });
    if track.duration_sec > 0 {
        info["duration_ms"] = (u64::from(track.duration_sec) * 1000).into();
    }
    if is_youtube(&track.video_id) {
        info["music_service"] = "music.youtube.com".into();
        info["origin_url"] = format!("https://music.youtube.com/watch?v={}", track.video_id).into();
    }
    let mut metadata = json!({
        "artist_name": artist,
        "track_name": track.title,
        "additional_info": info,
    });
    if let Some(album) = &track.album {
        metadata["release_name"] = album.title.clone().into();
    }
    Some(metadata)
}

/// What is playing now; nothing for what is not scrobbled.
pub fn playing_now(track: &Track) -> Option<Value> {
    Some(json!({
        "listen_type": "playing_now",
        "payload": [{ "track_metadata": metadata(track)? }],
    }))
}

impl LibraryRepo {
    /// Puts a listen in line once it counts; says whether it is new there.
    pub fn queue_scrobble(&self, play: &Play) -> Result<bool> {
        if !counts(play.listened_sec, play.track.duration_sec) {
            return Ok(false);
        }
        let Some(metadata) = metadata(&play.track) else {
            return Ok(false);
        };
        let listen = json!({ "listened_at": play.started_at / 1000, "track_metadata": metadata });
        let added = self.db().execute(
            "INSERT OR IGNORE INTO scrobbles (started_at, video_id, listen_json) VALUES (?1, ?2, ?3)",
            params![play.started_at, play.track.video_id, listen.to_string()],
        )?;
        Ok(added > 0)
    }

    pub fn scrobbles_waiting(&self) -> Result<u32> {
        Ok(self
            .db()
            .query_row("SELECT COUNT(*) FROM scrobbles WHERE sent = 0", [], |r| {
                r.get(0)
            })?)
    }

    pub fn forget_scrobbles(&self) -> Result<()> {
        self.db().execute("DELETE FROM scrobbles", [])?;
        Ok(())
    }

    fn next_scrobbles(&self) -> Result<Vec<(i64, String, Value)>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT started_at, video_id, listen_json FROM scrobbles
             WHERE sent = 0 ORDER BY started_at LIMIT ?1",
        )?;
        let rows = statement
            .query_map([BATCH], |r| {
                Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            })?
            .map(|row| {
                let (at, id, listen) = row?;
                Ok((at, id, serde_json::from_str(&listen).unwrap_or(Value::Null)))
            })
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    fn mark_scrobbled(&self, batch: &[(i64, String, Value)]) -> Result<()> {
        let db = self.db();
        for (at, id, _) in batch {
            db.execute(
                "UPDATE scrobbles SET sent = 1 WHERE started_at = ?1 AND video_id = ?2",
                params![at, id],
            )?;
        }
        db.execute(
            "DELETE FROM scrobbles WHERE sent = 1 AND started_at < ?1",
            [crate::library::now() - KEEP_SENT_MS],
        )?;
        Ok(())
    }
}

/// Sends what is waiting, oldest first, until it is all gone or the service says stop.
pub async fn flush(library: &LibraryRepo, service: &dyn Service, token: &str) -> Result<Outcome> {
    loop {
        let batch = library.next_scrobbles()?;
        if batch.is_empty() {
            return Ok(Outcome::Sent);
        }
        let body = json!({
            "listen_type": "import",
            "payload": batch.iter().map(|(_, _, listen)| listen).collect::<Vec<_>>(),
        });
        match service.submit(token, &body).await {
            Outcome::Sent => library.mark_scrobbled(&batch)?,
            // One bad listen must not hold back its batch: send them one at a time.
            Outcome::Rejected => {
                for one in &batch {
                    let body = json!({ "listen_type": "import", "payload": [one.2] });
                    match service.submit(token, &body).await {
                        Outcome::Sent | Outcome::Rejected => {
                            library.mark_scrobbled(std::slice::from_ref(one))?;
                        }
                        other => return Ok(other),
                    }
                }
            }
            other => return Ok(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::history::tests::{repo, track};

    /// Takes what it is given, unless told how to answer; rejects a body naming `bad`.
    struct Fake {
        answer: Mutex<Outcome>,
        sent: Mutex<Vec<Value>>,
    }

    impl Fake {
        fn answering(answer: Outcome) -> Self {
            Self {
                answer: Mutex::new(answer),
                sent: Mutex::default(),
            }
        }
    }

    #[async_trait]
    impl Service for Fake {
        async fn validate(&self, _: &str) -> Result<Option<String>> {
            Ok(None)
        }

        async fn submit(&self, _: &str, body: &Value) -> Outcome {
            if body.to_string().contains("\"bad\"") {
                return Outcome::Rejected;
            }
            let answer = *self.answer.lock().unwrap();
            if answer == Outcome::Sent {
                self.sent.lock().unwrap().push(body.clone());
            }
            answer
        }
    }

    fn play(id: &str, at: i64, listened_sec: u32) -> Play {
        Play {
            track: Track {
                duration_sec: 200,
                title: id.into(),
                ..track(id, "Ai")
            },
            started_at: at,
            listened_sec,
            finished: false,
        }
    }

    #[test]
    fn a_listen_is_queued_once_when_it_counts() {
        let (_dir, library) = repo();
        assert!(!library.queue_scrobble(&play("a", 1000, 20)).unwrap());
        assert!(library.queue_scrobble(&play("a", 1000, 120)).unwrap());
        assert!(!library.queue_scrobble(&play("a", 1000, 200)).unwrap());
        for spoken in ["pod:1", "book:1", "radio:1"] {
            assert!(!library.queue_scrobble(&play(spoken, 2000, 200)).unwrap());
            assert!(playing_now(&play(spoken, 0, 0).track).is_none());
        }
        assert!(library.queue_scrobble(&play("local:1", 3000, 200)).unwrap());
        assert_eq!(library.scrobbles_waiting().unwrap(), 2);
    }

    #[tokio::test]
    async fn what_cannot_be_sent_waits_and_a_bad_listen_holds_nothing_back() {
        let (_dir, library) = repo();
        let now = crate::library::now();
        for (i, id) in ["one", "bad", "two"].iter().enumerate() {
            library
                .queue_scrobble(&play(id, now + i as i64 * 1000, 150))
                .unwrap();
        }
        for stop in [Outcome::Later, Outcome::Unauthorized] {
            let service = Fake::answering(stop);
            // "bad" is in the batch, so it is rejected first and then sent one by one.
            assert_eq!(flush(&library, &service, "t").await.unwrap(), stop);
            assert_eq!(library.scrobbles_waiting().unwrap(), 3);
        }
        let service = Fake::answering(Outcome::Sent);
        assert_eq!(flush(&library, &service, "t").await.unwrap(), Outcome::Sent);
        assert_eq!(library.scrobbles_waiting().unwrap(), 0);
        let sent = service.sent.lock().unwrap();
        let names: Vec<_> = sent
            .iter()
            .map(|b| b["payload"][0]["track_metadata"]["track_name"].clone())
            .collect();
        assert_eq!(names, ["one", "two"]);
        assert_eq!(sent[0]["payload"][0]["listened_at"], now / 1000);
        drop(sent);
        // Already sent, so recording the same listen again queues nothing.
        assert!(!library.queue_scrobble(&play("one", now, 200)).unwrap());
    }
}
