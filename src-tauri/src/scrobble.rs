//! Sends listens to ListenBrainz and Last.fm. What could not be sent waits in the database,
//! in one line for each of them. Tokens and keys are sealed by Windows like the YouTube sign-in, and are in no
//! backup or log.

use std::marker::PhantomData;
use std::path::PathBuf;

use async_trait::async_trait;
use rusqlite::params;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{AppError, Code, Result};
use crate::history::{counts, Play};
use crate::library::LibraryRepo;
use crate::model::Track;
use crate::origin::{is_music, is_youtube};
use crate::premium::Vault;

/// Schema step: listens on their way out. Sent ones stay a while, so that one listen,
/// recorded again as it goes on, is not sent twice.
pub const SCHEMA: &str = "
    CREATE TABLE scrobbles (
        started_at INTEGER NOT NULL, video_id TEXT NOT NULL, listen_json TEXT NOT NULL,
        sent INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (started_at, video_id));";

/// Schema step: the same line for more than one service.
pub const SERVICES: &str = "
    ALTER TABLE scrobbles RENAME TO old_scrobbles;
    CREATE TABLE scrobbles (
        service TEXT NOT NULL, started_at INTEGER NOT NULL, video_id TEXT NOT NULL,
        listen_json TEXT NOT NULL, sent INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (service, started_at, video_id));
    INSERT INTO scrobbles SELECT 'listenbrainz', started_at, video_id, listen_json, sent
        FROM old_scrobbles;
    DROP TABLE old_scrobbles;";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Name {
    ListenBrainz,
    LastFm,
}

impl Name {
    fn as_str(self) -> &'static str {
        match self {
            Self::ListenBrainz => "listenbrainz",
            Self::LastFm => "lastfm",
        }
    }
}

/// Last.fm takes no Track this short.
const SHORTEST_SEC: u32 = 30;

/// Listens in one request; both services take this many.
const BATCH: i64 = 50;
const KEEP_SENT_MS: i64 = 14 * 24 * 60 * 60 * 1000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub token: String,
    pub user_name: String,
}

/// The sealed file an account lives in.
pub struct Store<T> {
    path: PathBuf,
    vault: Box<dyn Vault>,
    account: PhantomData<fn() -> T>,
}

impl<T: Serialize + DeserializeOwned> Store<T> {
    pub fn new(path: PathBuf, vault: Box<dyn Vault>) -> Self {
        Self {
            path,
            vault,
            account: PhantomData,
        }
    }

    pub fn supported(&self) -> bool {
        self.vault.available()
    }

    pub fn load(&self) -> Option<T> {
        if !self.supported() {
            return None;
        }
        let plain = self.vault.open(&std::fs::read(&self.path).ok()?).ok()?;
        serde_json::from_slice(&plain).ok()
    }

    pub fn save(&self, account: &T) -> Result<()> {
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
    /// Takes listens as `queue_scrobble` wrote them.
    async fn submit(&self, listens: &[Value]) -> Outcome;
    async fn playing_now(&self, metadata: &Value) -> Outcome;
}

pub struct ListenBrainz {
    pub client: reqwest::Client,
    pub token: String,
}

const API: &str = "https://api.listenbrainz.org/1";

impl ListenBrainz {
    /// The user's name, or `None` for a token that is not valid.
    pub async fn validate(&self) -> Result<Option<String>> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let answer: Value = self
            .client
            .get(format!("{API}/validate-token"))
            .header("Authorization", format!("Token {}", self.token))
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

    async fn send(&self, body: &Value) -> Outcome {
        let sent = self
            .client
            .post(format!("{API}/submit-listens"))
            .header("Authorization", format!("Token {}", self.token))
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

#[async_trait]
impl Service for ListenBrainz {
    async fn submit(&self, listens: &[Value]) -> Outcome {
        self.send(&json!({ "listen_type": "import", "payload": listens }))
            .await
    }

    async fn playing_now(&self, metadata: &Value) -> Outcome {
        let payload = [json!({ "track_metadata": metadata })];
        self.send(&json!({ "listen_type": "playing_now", "payload": payload }))
            .await
    }
}

/// `track_metadata` of ListenBrainz, or `None` for what is not scrobbled: neither service
/// takes a listen without both names.
pub fn metadata(track: &Track) -> Option<Value> {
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

impl LibraryRepo {
    /// Puts a listen in line for `service` once it counts; says whether it is new there.
    pub fn queue_scrobble(&self, service: Name, play: &Play) -> Result<bool> {
        if !counts(play.listened_sec, play.track.duration_sec) {
            return Ok(false);
        }
        let short = (1..=SHORTEST_SEC).contains(&play.track.duration_sec);
        if service == Name::LastFm && short {
            return Ok(false);
        }
        let Some(metadata) = metadata(&play.track) else {
            return Ok(false);
        };
        let listen = json!({ "listened_at": play.started_at / 1000, "track_metadata": metadata });
        let added = self.db().execute(
            "INSERT OR IGNORE INTO scrobbles (service, started_at, video_id, listen_json)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                service.as_str(),
                play.started_at,
                play.track.video_id,
                listen.to_string()
            ],
        )?;
        Ok(added > 0)
    }

    pub fn scrobbles_waiting(&self, service: Name) -> Result<u32> {
        Ok(self.db().query_row(
            "SELECT COUNT(*) FROM scrobbles WHERE sent = 0 AND service = ?1",
            [service.as_str()],
            |r| r.get(0),
        )?)
    }

    pub fn forget_scrobbles(&self, service: Name) -> Result<()> {
        self.db().execute(
            "DELETE FROM scrobbles WHERE service = ?1",
            [service.as_str()],
        )?;
        Ok(())
    }

    fn next_scrobbles(&self, service: Name) -> Result<Vec<(i64, String, Value)>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT started_at, video_id, listen_json FROM scrobbles
             WHERE sent = 0 AND service = ?1 ORDER BY started_at LIMIT ?2",
        )?;
        let rows = statement
            .query_map(params![service.as_str(), BATCH], |r| {
                Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            })?
            .map(|row| {
                let (at, id, listen) = row?;
                Ok((at, id, serde_json::from_str(&listen).unwrap_or(Value::Null)))
            })
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    fn mark_scrobbled(&self, service: Name, batch: &[(i64, String, Value)]) -> Result<()> {
        let db = self.db();
        for (at, id, _) in batch {
            db.execute(
                "UPDATE scrobbles SET sent = 1 WHERE service = ?1 AND started_at = ?2 AND video_id = ?3",
                params![service.as_str(), at, id],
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
pub async fn flush(library: &LibraryRepo, name: Name, service: &dyn Service) -> Result<Outcome> {
    loop {
        let batch = library.next_scrobbles(name)?;
        if batch.is_empty() {
            return Ok(Outcome::Sent);
        }
        let listens: Vec<Value> = batch.iter().map(|(_, _, listen)| listen.clone()).collect();
        match service.submit(&listens).await {
            Outcome::Sent => library.mark_scrobbled(name, &batch)?,
            // One bad listen must not hold back its batch: send them one at a time.
            Outcome::Rejected => {
                for one in &batch {
                    match service.submit(std::slice::from_ref(&one.2)).await {
                        Outcome::Sent | Outcome::Rejected => {
                            library.mark_scrobbled(name, std::slice::from_ref(one))?;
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
        sent: Mutex<Vec<Vec<Value>>>,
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
        async fn submit(&self, listens: &[Value]) -> Outcome {
            if listens.iter().any(|l| l.to_string().contains("\"bad\"")) {
                return Outcome::Rejected;
            }
            let answer = *self.answer.lock().unwrap();
            if answer == Outcome::Sent {
                self.sent.lock().unwrap().push(listens.to_vec());
            }
            answer
        }

        async fn playing_now(&self, _: &Value) -> Outcome {
            Outcome::Sent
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
        assert!(!library
            .queue_scrobble(Name::ListenBrainz, &play("a", 1000, 20))
            .unwrap());
        assert!(library
            .queue_scrobble(Name::ListenBrainz, &play("a", 1000, 120))
            .unwrap());
        assert!(!library
            .queue_scrobble(Name::ListenBrainz, &play("a", 1000, 200))
            .unwrap());
        for spoken in ["pod:1", "book:1", "radio:1"] {
            assert!(!library
                .queue_scrobble(Name::ListenBrainz, &play(spoken, 2000, 200))
                .unwrap());
            assert!(metadata(&play(spoken, 0, 0).track).is_none());
        }
        assert!(library
            .queue_scrobble(Name::ListenBrainz, &play("local:1", 3000, 200))
            .unwrap());
        assert_eq!(library.scrobbles_waiting(Name::ListenBrainz).unwrap(), 2);
    }

    #[tokio::test]
    async fn what_cannot_be_sent_waits_and_a_bad_listen_holds_nothing_back() {
        let (_dir, library) = repo();
        let now = crate::library::now();
        for (i, id) in ["one", "bad", "two"].iter().enumerate() {
            library
                .queue_scrobble(Name::ListenBrainz, &play(id, now + i as i64 * 1000, 150))
                .unwrap();
        }
        for stop in [Outcome::Later, Outcome::Unauthorized] {
            let service = Fake::answering(stop);
            // "bad" is in the batch, so it is rejected first and then sent one by one.
            assert_eq!(
                flush(&library, Name::ListenBrainz, &service).await.unwrap(),
                stop
            );
            assert_eq!(library.scrobbles_waiting(Name::ListenBrainz).unwrap(), 3);
        }
        let service = Fake::answering(Outcome::Sent);
        assert_eq!(
            flush(&library, Name::ListenBrainz, &service).await.unwrap(),
            Outcome::Sent
        );
        assert_eq!(library.scrobbles_waiting(Name::ListenBrainz).unwrap(), 0);
        let sent = service.sent.lock().unwrap();
        let names: Vec<_> = sent
            .iter()
            .map(|b| b[0]["track_metadata"]["track_name"].clone())
            .collect();
        assert_eq!(names, ["one", "two"]);
        assert_eq!(sent[0][0]["listened_at"], now / 1000);
        drop(sent);
        // Already sent, so recording the same listen again queues nothing.
        assert!(!library
            .queue_scrobble(Name::ListenBrainz, &play("one", now, 200))
            .unwrap());
    }
    #[tokio::test]
    async fn each_service_has_its_own_line() {
        let (_dir, library) = repo();
        let now = crate::library::now();
        for name in [Name::ListenBrainz, Name::LastFm] {
            assert!(library.queue_scrobble(name, &play("a", now, 150)).unwrap());
        }
        let mut short = play("b", now + 1, 20);
        short.track.duration_sec = 25;
        assert!(library.queue_scrobble(Name::ListenBrainz, &short).unwrap());
        assert!(!library.queue_scrobble(Name::LastFm, &short).unwrap());
        let service = Fake::answering(Outcome::Sent);
        flush(&library, Name::LastFm, &service).await.unwrap();
        assert_eq!(library.scrobbles_waiting(Name::LastFm).unwrap(), 0);
        assert_eq!(library.scrobbles_waiting(Name::ListenBrainz).unwrap(), 2);
        library.forget_scrobbles(Name::ListenBrainz).unwrap();
        assert!(!library
            .queue_scrobble(Name::LastFm, &play("a", now, 150))
            .unwrap());
    }

    #[test]
    fn what_waited_before_there_were_two_still_waits() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(SCHEMA).unwrap();
        db.execute(
            "INSERT INTO scrobbles (started_at, video_id, listen_json) VALUES (1, 'a', '{}')",
            [],
        )
        .unwrap();
        db.execute_batch(SERVICES).unwrap();
        let row: (String, i64) = db
            .query_row("SELECT service, sent FROM scrobbles", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(row, ("listenbrainz".into(), 0));
    }
}
