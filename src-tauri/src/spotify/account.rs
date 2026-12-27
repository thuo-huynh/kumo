//! The user's Spotify account, read the way Spotify's own web player reads it. The API is
//! not an official one: Spotify changes it without notice. Nothing is written to the account.
//! How it works was learned from ShadeTube 0.17 (`src/spotify`).

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::live::Live;
use super::{invalid, text, totp, Export, Kind, List, MAX_ITEMS};
use crate::error::{AppError, Code, Result};
use crate::import::Item;
use crate::scrobble::Store;

const SITE: &str = "https://open.spotify.com/";
const TIME_URL: &str = "https://open.spotify.com/api/server-time";
const TOKEN_URL: &str = "https://open.spotify.com/api/token";
/// Where the web player's scripts are, on its page and on its own server.
const SCRIPTS: &str = "/cdn/build/web-player/";
const SCRIPT_HOST: &str = "https://open.spotifycdn.com";

/// The secret of the one-time code, and its number. Spotify changes it now and then;
/// `SECRETS_URL` is a public list of them, asked only when this one is turned down.
const SECRET: (u64, &str) = (
    61,
    "GM3TMMJTGYZTQNZVGM4DINJZHA4TGOBYGMZTCMRTGEYDSMJRHE4TEOBUG4YTCMRUGQ4DQOJUGQYTAMRRGA2TCMJSHE3TCMBY",
);
const SECRETS_URL: &str =
    "https://gist.githubusercontent.com/raw/22ed9c6ba463899e933427f7de1f0eef/nuances.json";

/// The web player names a query by the hash of its text. When Spotify retires one, the new
/// one is read from the web player's script.
const QUERIES: [(&str, &str); 5] = [
    (
        "profileAttributes",
        "08ffb4730af3746e04a8301396f20875dbbce10c75243803091a9274eacc8ac0",
    ),
    (
        "libraryV3",
        "390c78e5b951029bad359785e69b07b536a509c581cbcd0aded5e5067f187455",
    ),
    (
        "fetchPlaylist",
        "243c0ba2736f16da721e3a227004bbcdb8df6c846f198bd478172e00aa1faf42",
    ),
    (
        "fetchLibraryTracks",
        "087278b20b743578a6262c2b0b4bcd20d879c503cc359a2285baf083ef944240",
    ),
    (
        "home",
        "76243c78b0e20ecdbe41b794dec8cbe73f75e585b0a7201b8d2e84578412847a",
    ),
];

pub(super) const SONGS_AT_ONCE: usize = 100;
const LISTS_AT_ONCE: usize = 50;
/// How often to wait and ask again when Spotify says it is too much.
const WAITS: u32 = 3;
const LONGEST_WAIT: Duration = Duration::from_secs(30);

pub struct Reply {
    pub status: u16,
    pub body: String,
    /// How long Spotify asks to be left alone.
    pub wait: Option<Duration>,
}

/// The requests; faked in tests. `sp_dc` is the session cookie.
#[async_trait]
pub trait Wire: Send + Sync {
    async fn get(&self, url: &str, sp_dc: Option<&str>) -> Result<Reply>;
    /// `languages` is what names come in, where Spotify makes them up.
    async fn query(
        &self,
        token: &str,
        sp_dc: &str,
        body: &Value,
        languages: Option<&str>,
    ) -> Result<Reply>;
}

/// What is kept, sealed. The cookie opens the whole account, so it is never printed.
#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    sp_dc: String,
    /// The account's id, to tell the user's own playlists.
    user: String,
    pub name: String,
}

impl Session {
    pub fn user(&self) -> &str {
        &self.user
    }

    pub(super) fn sp_dc(&self) -> &str {
        &self.sp_dc
    }
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Session(redacted)")
    }
}

/// A key good for an hour or less, had for the cookie.
#[derive(Clone)]
struct Token {
    value: String,
    until_ms: u64,
}

pub struct Account<W: Wire = Live> {
    store: Store<Session>,
    wire: W,
    token: Mutex<Option<Token>>,
    secret: Mutex<(u64, String)>,
    hashes: Mutex<HashMap<String, String>>,
}

/// Where a list comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// Spotify's address of a playlist, or one made for the account's other lists.
    pub address: String,
    /// Someone else's playlist, read whole: Kumo's copy loses what theirs lost.
    pub follows: bool,
    /// The picture of a playlist.
    pub cover: Option<String>,
}

/// Everything read, in the order it is to be brought in.
#[derive(Debug)]
pub struct Library {
    pub lists: Vec<List>,
    /// One for each list.
    pub sources: Vec<Source>,
    pub items: Vec<Item>,
    pub skipped: Vec<String>,
}

pub fn live() -> reqwest::Result<Live> {
    Live::new()
}

pub(super) fn signed_out() -> AppError {
    AppError::new(Code::SignedOut, "Spotify does not take this session")
}

pub(super) fn changed(what: &str) -> AppError {
    AppError::new(Code::Parse, format!("Spotify answers differently: {what}"))
}

fn lost(query: &str) -> AppError {
    AppError::new(Code::Internal, format!("Spotify retired {query}"))
}

fn lock<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_millis() as u64
}

/// The session in what the user pasted: the bare value, `sp_dc=…`, a whole Cookie header or
/// a line of cookies.txt.
fn pasted(input: &str) -> Option<String> {
    let edge = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ';' | ',');
    let value = match input.split_once("sp_dc") {
        Some((_, rest)) => rest
            .trim_start_matches(|c| edge(c) || c == '=')
            .split(edge)
            .next()?,
        None => input.trim_matches(edge),
    };
    let fits = |c: char| c.is_ascii_graphic() && !edge(c) && c != '\\';
    (value.len() >= 40 && value.chars().all(fits)).then(|| value.to_string())
}

/// The session in a `(name, value, domain)` cookie jar.
pub fn session_in<'a>(
    jar: impl IntoIterator<Item = (&'a str, &'a str, &'a str)>,
) -> Option<String> {
    jar.into_iter()
        .filter(|(name, _, domain)| {
            let host = domain.trim_start_matches('.');
            *name == "sp_dc" && (host == "spotify.com" || host.ends_with(".spotify.com"))
        })
        .find_map(|(_, value, _)| pasted(value))
}

/// The scripts of the web player a page of it loads, always from Spotify's own server.
fn scripts(html: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (at, _) in html.match_indices(SCRIPTS) {
        let file = html[at + SCRIPTS.len()..]
            .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '~')))
            .next()
            .unwrap_or_default();
        let url = format!("{SCRIPT_HOST}{SCRIPTS}{file}");
        if file.starts_with("web-player.") && file.ends_with(".js") && !found.contains(&url) {
            found.push(url);
        }
    }
    found
}

/// The hash a script has for a query: `"libraryV3","query","<64 hex>"`.
fn hash_in(script: &str, query: &str) -> Option<String> {
    let head = format!("\"{query}\",\"query\",\"");
    script.match_indices(&head).find_map(|(at, _)| {
        let (hash, _) = script[at + head.len()..].split_once('"')?;
        (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hash.to_string())
    })
}

enum Minted {
    Token(Token),
    /// The session is no good.
    Refused,
    /// Turned down for another reason, which a new secret may cure.
    Odd(u16),
}

impl<W: Wire> Account<W> {
    pub fn new(store: Store<Session>, wire: W) -> Self {
        Self {
            store,
            wire,
            token: Mutex::default(),
            secret: Mutex::new((SECRET.0, SECRET.1.to_string())),
            hashes: Mutex::default(),
        }
    }

    pub fn supported(&self) -> bool {
        self.store.supported()
    }

    pub fn session(&self) -> Option<Session> {
        self.store.load()
    }

    /// Keeps the session once Spotify took it.
    pub async fn sign_in(&self, cookie: &str) -> Result<()> {
        if !self.supported() {
            return Err(AppError::new(Code::Internal, "Signing in needs Windows"));
        }
        let sp_dc = pasted(cookie).ok_or_else(|| invalid("Not an sp_dc cookie"))?;
        *lock(&self.token) = None;
        let answer = self.query(&sp_dc, "profileAttributes", json!({})).await?;
        let profile = &answer["me"]["profile"];
        let user = text(profile, "username");
        if user.is_empty() {
            return Err(changed("profile"));
        }
        let name = Some(text(profile, "name")).filter(|n| !n.is_empty());
        self.store.save(&Session {
            sp_dc,
            name: name.unwrap_or_else(|| user.clone()),
            user,
        })
    }

    pub async fn sign_out(&self) -> Result<()> {
        *lock(&self.token) = None;
        self.store.clear()
    }

    async fn mint(&self, sp_dc: &str, secret: &(u64, String)) -> Result<Minted> {
        // The code is for Spotify's clock; without it the computer's own is near enough.
        let server = self.wire.get(TIME_URL, None).await.ok();
        let seconds = server
            .and_then(|r| serde_json::from_str::<Value>(&r.body).ok()?["serverTime"].as_u64())
            .unwrap_or_else(|| now_ms() / 1000);
        let code = totp::code(&secret.1, seconds)
            .ok_or_else(|| AppError::new(Code::Internal, "Bad one-time secret"))?;
        let url = format!(
            "{TOKEN_URL}?reason=transport&productType=web-player&totp={code}&totpServer={code}&totpVer={}",
            secret.0
        );
        let reply = self.wire.get(&url, Some(sp_dc)).await?;
        match reply.status {
            200 => {}
            401 => return Ok(Minted::Refused),
            400..=499 if !matches!(reply.status, 408 | 429) => {
                return Ok(Minted::Odd(reply.status));
            }
            status => {
                return Err(AppError::new(
                    Code::Network,
                    format!("Spotify: HTTP {status}"),
                ));
            }
        }
        let answer: Value = serde_json::from_str(&reply.body).map_err(|_| changed("token"))?;
        // A session that ended gets the token of somebody signed out.
        if answer["isAnonymous"] == true {
            return Ok(Minted::Refused);
        }
        let value = text(&answer, "accessToken");
        if value.is_empty() {
            return Err(changed("token"));
        }
        let until_ms = answer["accessTokenExpirationTimestampMs"].as_u64();
        Ok(Minted::Token(Token {
            value,
            until_ms: until_ms.unwrap_or_else(|| now_ms() + 30 * 60_000),
        }))
    }

    /// The newest secret on the public list, if it is newer than the one in use.
    async fn newer_secret(&self, than: u64) -> Option<(u64, String)> {
        let reply = self.wire.get(SECRETS_URL, None).await.ok()?;
        let list: Value = serde_json::from_str(&reply.body).ok()?;
        let newest = list
            .as_array()?
            .iter()
            .filter_map(|s| Some((s["v"].as_u64()?, s["s"].as_str()?)))
            .max()?;
        (newest.0 > than && totp::code(newest.1, 0).is_some())
            .then(|| (newest.0, newest.1.to_string()))
    }

    async fn token(&self, sp_dc: &str) -> Result<String> {
        let kept = lock(&self.token).clone();
        if let Some(token) = kept.filter(|t| now_ms() + 60_000 < t.until_ms) {
            return Ok(token.value);
        }
        let secret = lock(&self.secret).clone();
        let mut minted = self.mint(sp_dc, &secret).await?;
        if !matches!(minted, Minted::Token(_)) {
            if let Some(newer) = self.newer_secret(secret.0).await {
                minted = self.mint(sp_dc, &newer).await?;
                *lock(&self.secret) = newer;
            }
        }
        match minted {
            Minted::Token(token) => {
                let value = token.value.clone();
                *lock(&self.token) = Some(token);
                Ok(value)
            }
            Minted::Refused => Err(signed_out()),
            Minted::Odd(status) => Err(changed(&format!("token, HTTP {status}"))),
        }
    }

    fn hash(&self, query: &str) -> String {
        let learned = lock(&self.hashes).get(query).cloned();
        let known = || QUERIES.iter().find(|(name, _)| *name == query);
        learned
            .or_else(|| known().map(|(_, hash)| hash.to_string()))
            .unwrap_or_default()
    }

    /// Looks up a query's present hash in the web player's own script.
    async fn learn(&self, query: &str) -> Result<String> {
        let page = self.wire.get(SITE, None).await?;
        for script in scripts(&page.body) {
            let script = self.wire.get(&script, None).await?;
            if let Some(hash) = hash_in(&script.body, query) {
                lock(&self.hashes).insert(query.to_string(), hash.clone());
                return Ok(hash);
            }
        }
        tracing::warn!(query, "no hash for it in Spotify's web player");
        // Not `changed`: no query of this name works, whatever it asks for.
        Err(lost(query))
    }

    pub(super) async fn query(&self, sp_dc: &str, query: &str, variables: Value) -> Result<Value> {
        self.query_in(sp_dc, query, variables, None).await
    }

    pub(super) async fn query_in(
        &self,
        sp_dc: &str,
        query: &str,
        variables: Value,
        languages: Option<&str>,
    ) -> Result<Value> {
        let mut hash = self.hash(query);
        let (mut learned, mut renewed, mut waits) = (false, false, 0);
        loop {
            let token = self.token(sp_dc).await?;
            let body = json!({
                "variables": variables,
                "operationName": query,
                "extensions": { "persistedQuery": { "version": 1, "sha256Hash": hash } },
            });
            let reply = self.wire.query(&token, sp_dc, &body, languages).await?;
            let answer: Value = serde_json::from_str(&reply.body).unwrap_or_default();
            let errors = answer["errors"].as_array().is_some_and(|e| !e.is_empty());
            let retired = reply.status == 412
                || (errors || reply.status >= 400) && {
                    let body = reply.body.to_lowercase();
                    body.contains("invalid query hash") || body.contains("persistedquerynotfound")
                };
            match reply.status {
                _ if retired && !learned => {
                    learned = true;
                    hash = self.learn(query).await?;
                }
                200..=299 if !errors && answer["data"].is_object() => {
                    return Ok(answer["data"].clone());
                }
                _ if retired => return Err(lost(query)),
                401 if !renewed => {
                    renewed = true;
                    *lock(&self.token) = None;
                }
                429 if waits < WAITS => {
                    waits += 1;
                    let wait = reply.wait.unwrap_or(Duration::from_secs(2));
                    tokio::time::sleep(wait.min(LONGEST_WAIT)).await;
                }
                status @ (408 | 429 | 500..) => {
                    let message = format!("Spotify: HTTP {status}");
                    return Err(AppError::new(Code::Network, message));
                }
                status => {
                    tracing::warn!(query, status, "Spotify turned a query down");
                    return Err(changed(query));
                }
            }
        }
    }

    /// Every entry of a list that comes in pages, and whether that is all Spotify counts.
    /// `at` finds the list in an answer.
    async fn pages(
        &self,
        sp_dc: &str,
        query: &str,
        variables: Value,
        at: &str,
    ) -> Result<(Vec<Value>, bool)> {
        let step = variables["limit"].as_u64().unwrap_or(1) as usize;
        let mut all = Vec::new();
        // As many pages as the largest library has, should the total never be reached.
        for _ in 0..=MAX_ITEMS / step {
            let mut variables = variables.clone();
            variables["offset"] = json!(all.len());
            let answer = self.query(sp_dc, query, variables).await?;
            let page = answer.pointer(at).ok_or_else(|| changed(query))?;
            let items = page["items"].as_array().ok_or_else(|| changed(query))?;
            all.extend(items.iter().cloned());
            let total = page["totalCount"].as_u64();
            if total.is_some_and(|total| all.len() as u64 >= total) {
                return Ok((all, true));
            }
            if items.is_empty() || total.is_none() {
                break;
            }
        }
        Ok((all, false))
    }

    async fn collection(&self, sp_dc: &str, filter: &str) -> Result<Vec<Value>> {
        let variables = json!({
            "order": null,
            "textFilter": "",
            "features": ["LIKED_SONGS", "YOUR_EPISODES_V2", "PRERELEASES", "PRERELEASES_V2", "EVENTS"],
            "filters": [filter],
            "limit": LISTS_AT_ONCE,
            // Those in folders too.
            "flatten": filter == "Playlists",
            "expandedFolders": [],
            "folderUri": null,
            "includeFoldersWhenFlattening": true,
        });
        let (entries, _) = self
            .pages(sp_dc, "libraryV3", variables, "/me/libraryV3")
            .await?;
        let mut seen = HashSet::new();
        Ok(entries
            .into_iter()
            .map(|e| e["item"]["data"].clone())
            .filter(|data| {
                let uri = text(data, "uri");
                !uri.is_empty() && seen.insert(uri)
            })
            .collect())
    }

    /// Liked songs, playlists, albums and Artists. A session Spotify refuses is forgotten.
    pub async fn library(&self) -> Result<Library> {
        let session = self.session().ok_or_else(signed_out)?;
        let read = self.read(&session).await;
        if read.as_ref().is_err_and(|e| e.code == Code::SignedOut) {
            self.sign_out().await?;
        }
        read
    }

    /// The user's own first, playlists of other people last: matching takes a while.
    async fn read(&self, session: &Session) -> Result<Library> {
        let sp_dc = &session.sp_dc;
        let mut library = Reading::default();
        let of_user = |what: &str| Source {
            address: format!("{what}:{}", session.user),
            follows: false,
            cover: None,
        };

        let variables = json!({ "limit": SONGS_AT_ONCE, "order": null });
        let at = "/me/library/tracks";
        let (liked, _) = self
            .pages(sp_dc, "fetchLibraryTracks", variables, at)
            .await?;
        let liked = liked.iter().filter_map(|entry| {
            let track = &entry["track"];
            song(&track["data"], &text(track, "_uri"))
        });
        library.add(
            Kind::Liked,
            String::new(),
            of_user("liked"),
            liked.collect(),
        );

        let mut playlists = self.collection(sp_dc, "Playlists").await?;
        // Without liked songs again, folders, and the queue of podcast episodes.
        playlists.retain(|p| p["__typename"] == "Playlist" && p["format"] != "listen-later");
        let owner = |p: &Value| text(&p["ownerV2"]["data"], "username");
        let (own, others): (Vec<_>, Vec<_>) = playlists
            .into_iter()
            .partition(|p| owner(p) == session.user);
        for list in &own {
            self.playlist(sp_dc, list, false, &mut library).await?;
        }

        let albums = self.collection(sp_dc, "Albums").await?;
        let albums = albums.iter().filter_map(|data| {
            let artists = names(&data["artists"]);
            named(data, text(data, "name"), artists, &data["coverArt"])
        });
        library.add(
            Kind::Albums,
            String::new(),
            of_user("albums"),
            albums.collect(),
        );

        let artists = self.collection(sp_dc, "Artists").await?;
        let artists = artists.iter().filter_map(|data| {
            let name = text(&data["profile"], "name");
            named(data, name, Vec::new(), &data["visuals"]["avatarImage"])
        });
        library.add(
            Kind::Artists,
            String::new(),
            of_user("artists"),
            artists.collect(),
        );

        for list in &others {
            self.playlist(sp_dc, list, true, &mut library).await?;
        }
        if library.opened == 0 && !library.skipped.is_empty() {
            return Err(changed("fetchPlaylist"));
        }
        library.export.check()?;
        Ok(Library {
            lists: library.export.lists,
            sources: library.sources,
            items: library.export.items,
            skipped: library.skipped,
        })
    }

    async fn playlist(
        &self,
        sp_dc: &str,
        list: &Value,
        follows: bool,
        library: &mut Reading,
    ) -> Result<()> {
        let name = Some(text(list, "name")).filter(|n| !n.is_empty());
        let name = name.unwrap_or_else(|| "Spotify".into());
        let variables = json!({
            "uri": list["uri"],
            "limit": SONGS_AT_ONCE,
            "enableWatchFeedEntrypoint": false,
        });
        let at = "/playlistV2/content";
        let (entries, whole) = match self.pages(sp_dc, "fetchPlaylist", variables, at).await {
            Ok(read) => read,
            // One playlist that is gone or closed does not stop the others.
            Err(e) if e.code == Code::Parse => {
                library.skipped.push(name);
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        library.opened += 1;
        let songs = entries
            .iter()
            .map(|entry| &entry["itemV2"]["data"])
            .filter(|data| data["__typename"] == "Track")
            .filter_map(|data| song(data, ""));
        let source = Source {
            address: text(list, "uri"),
            follows: follows && whole,
            cover: picture(&list["images"]["items"][0]),
        };
        library.add(Kind::Playlist, name, source, songs.collect());
        Ok(())
    }
}

#[derive(Default)]
struct Reading {
    export: Export,
    sources: Vec<Source>,
    skipped: Vec<String>,
    /// Playlists Spotify gave.
    opened: usize,
}

impl Reading {
    fn add(&mut self, kind: Kind, name: String, source: Source, entries: Vec<(String, Item)>) {
        let before = self.export.lists.len();
        self.export.add(kind, name, entries);
        // An empty list is left out.
        if self.export.lists.len() > before {
            self.sources.push(source);
        }
    }
}

pub(super) fn names(artists: &Value) -> Vec<String> {
    let artists = artists["items"].as_array().into_iter().flatten();
    artists
        .map(|a| text(&a["profile"], "name"))
        .filter(|name| !name.is_empty())
        .collect()
}

/// The smallest picture that is large enough for a card, else the first there is.
pub(super) fn picture(image: &Value) -> Option<String> {
    let sources = image["sources"].as_array()?;
    let width = |s: &&Value| s["width"].as_u64().unwrap_or(0);
    let enough = sources.iter().filter(|s| width(s) >= 300).min_by_key(width);
    let url = text(enough.or(sources.first())?, "url");
    super::is_cover(&url).then_some(url)
}

fn named(
    data: &Value,
    title: String,
    artists: Vec<String>,
    image: &Value,
) -> Option<(String, Item)> {
    let item = Item {
        title,
        artists,
        cover: picture(image),
        ..Item::default()
    };
    let uri = text(data, "uri");
    (!uri.is_empty() && !item.title.is_empty()).then_some((uri, item))
}

/// `uri` is the entry's own, where the song does not carry one.
pub(super) fn song(data: &Value, uri: &str) -> Option<(String, Item)> {
    let own = Some(text(data, "uri")).filter(|u| !u.is_empty());
    let title = text(data, "name");
    let uri = own.unwrap_or_else(|| uri.to_string());
    let length = ["trackDuration", "duration"]
        .iter()
        .find_map(|key| data[*key]["totalMilliseconds"].as_u64());
    let item = Item {
        title,
        artists: names(&data["artists"]),
        duration_sec: (length.unwrap_or(0) / 1000) as u32,
        album: Some(text(&data["albumOfTrack"], "name")).filter(|a| !a.is_empty()),
        cover: picture(&data["albumOfTrack"]["coverArt"]),
        explicit: data["contentRating"]["label"] == "EXPLICIT",
        ..Item::default()
    };
    (!uri.is_empty() && !item.title.is_empty()).then_some((uri, item))
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
