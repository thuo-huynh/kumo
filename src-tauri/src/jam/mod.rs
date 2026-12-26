//! Jam: a host and guests listening together through a public MQTT broker. The broker only
//! carries ciphertext: the room key is in the invite code, which never goes through it.
//! The host alone decides what enters the Queue. See docs/adr/0008-jam-broker.md.

pub mod commands;
pub(crate) mod crypto;
pub mod mqtt;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::blend::{self, Blend, Summary};
use crate::error::{AppError, Code, Result};
use crate::model::{AlbumRef, Track};
use crypto::{Invite, Room, Signer};

/// The code in an invite link or in a pasted code, when it is one Kumo can read.
pub fn invite_code(text: &str) -> Option<String> {
    let code = text.trim().trim_end_matches('/');
    Invite::parse(code).ok().map(|invite| invite.code())
}

/// Largest sealed message accepted.
const MAX_PAYLOAD: usize = 128 * 1024;
const UP_NEXT: usize = 50;
/// Guests in the room at once.
pub const MAX_GUESTS: usize = 64;
/// Sender ids a host remembers, to refuse replays; past this, those who left are forgotten.
const MAX_SENDERS: usize = 1024;
/// Tracks all guests together may add in `WINDOW`.
const ADDS: usize = 30;
const WINDOW: Duration = Duration::from_secs(60);

/// What guests may do. Enforced by the host, whatever a guest's app claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    Listen,
    /// Add to the end of the Queue.
    #[default]
    Add,
    /// Also Play next.
    PlayNext,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playback {
    pub track: Option<Track>,
    pub up_next: Vec<Track>,
    pub playing: bool,
    pub position_sec: f64,
    /// As a factor; hosts before this was sent play at 1.
    #[serde(default = "normal_speed")]
    pub speed: f64,
}

fn normal_speed() -> f64 {
    1.0
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            track: None,
            up_next: Vec::new(),
            playing: false,
            position_sec: 0.0,
            speed: normal_speed(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomState {
    pub host: String,
    pub permission: Permission,
    pub guests: Vec<String>,
    pub playback: Playback,
}

/// Guest to host.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)] // Short-lived, one at a time.
enum Up {
    Hello {
        name: String,
    },
    /// Consent to a Blend, with what the guest puts in.
    Blend {
        summary: Summary,
    },
    Add {
        track: Track,
        next: bool,
    },
    Bye,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FromGuest {
    from: String,
    seq: u64,
    message: Up,
}

/// Host to guests.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)] // Short-lived, one at a time.
enum Down {
    State {
        room: RoomState,
    },
    Denied {
        to: String,
    },
    Blend {
        to: String,
        blend: Blend,
    },
    /// A Blend is between two people.
    BlendRefused {
        to: String,
    },
    End,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FromHost {
    seq: u64,
    message: Down,
}

/// What the desktop WebView is told.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum JamEvent {
    /// Whether the broker can be reached.
    Link {
        connected: bool,
    },
    /// Host: a guest was allowed to add a Track.
    Request {
        from: String,
        track: Track,
        next: bool,
    },
    /// Host: who is in.
    Guests {
        guests: Vec<String>,
    },
    /// Guest: what the host is playing.
    Room {
        room: RoomState,
    },
    Denied,
    Ended,
    /// Host: the guest asks for a Blend and waits for the host to agree.
    BlendOffer {
        from: String,
    },
    /// Both: the Blend they agreed to.
    Blend {
        blend: Blend,
    },
    BlendRefused,
}

pub trait Desktop: Send + Sync {
    fn send(&self, event: JamEvent);
}

pub enum LinkEvent {
    /// Connected and subscribed, also after a reconnection.
    Connected,
    Lost,
    Message(Vec<u8>),
}

/// The MQTT broker; faked in tests.
pub trait Broker: Send + Sync {
    /// Connects and subscribes to `topic`.
    fn open(&self, topic: &str) -> Result<(Arc<dyn Link>, mpsc::Receiver<LinkEvent>)>;
}

#[async_trait]
pub trait Link: Send + Sync {
    async fn publish(&self, topic: &str, payload: Vec<u8>) -> Result<()>;
    /// Delivers what was published, then disconnects.
    async fn close(&self);
}

/// Sends nothing a stranger's text could abuse: ids are checked, text is cut, and covers
/// must come from YouTube's image hosts.
fn clean_track(track: Track) -> Option<Track> {
    let id = |value: &str| {
        (1..=64).contains(&value.len())
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    if !id(&track.video_id) || track.title.trim().is_empty() {
        return None;
    }
    Some(Track {
        video_id: track.video_id,
        title: cut(&track.title, 300),
        artists: track.artists.iter().take(10).map(|a| cut(a, 200)).collect(),
        artist_id: track.artist_id.filter(|v| id(v)),
        album: track.album.map(|album| AlbumRef {
            browse_id: album.browse_id.filter(|v| id(v)),
            title: cut(&album.title, 300),
        }),
        duration_sec: track.duration_sec.min(24 * 60 * 60),
        thumbnail_url: track
            .thumbnail_url
            .filter(|url| url.len() <= 1000 && crate::covers::allowed(url)),
        explicit: track.explicit,
    })
}

fn cut(value: &str, chars: usize) -> String {
    value.chars().take(chars).collect()
}

pub(crate) fn clean_name(name: &str) -> String {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
    if name.is_empty() {
        "?".into()
    } else {
        cut(&name, 40)
    }
}

fn clean_playback(playback: Playback) -> Playback {
    Playback {
        track: playback.track.and_then(clean_track),
        up_next: playback
            .up_next
            .into_iter()
            .take(UP_NEXT)
            .filter_map(clean_track)
            .collect(),
        playing: playback.playing,
        position_sec: playback.position_sec.clamp(0.0, 86_400.0),
        speed: playback.speed.clamp(0.25, 4.0),
    }
}

/// A summary from the other side is a stranger's data like any other.
pub(crate) fn clean_summary(summary: Summary) -> Summary {
    let weight = |w: f64| {
        if w.is_finite() {
            w.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    Summary {
        artists: summary
            .artists
            .into_iter()
            .take(blend::TOP_ARTISTS)
            .map(|a| blend::Artist {
                name: cut(&a.name, 200),
                weight: weight(a.weight),
            })
            .collect(),
        tracks: summary
            .tracks
            .into_iter()
            .take(blend::TOP_TRACKS)
            .filter_map(|f| {
                Some(blend::Favourite {
                    track: clean_track(f.track)?,
                    weight: weight(f.weight),
                })
            })
            .collect(),
    }
}

fn clean_blend(blend: Blend) -> Blend {
    let [host, guest] = blend.names;
    // One side for each Track or none at all, so a Track left out takes its side along.
    let sided = blend.sides.len() == blend.tracks.len();
    let mut sides = blend.sides.into_iter();
    let mut cleaned = Blend {
        score: blend.score.min(100),
        names: [clean_name(&host), clean_name(&guest)],
        tracks: vec![],
        sides: vec![],
        shared: blend
            .shared
            .iter()
            .take(blend::TOP_ARTISTS)
            .map(|name| cut(name, 200))
            .collect(),
    };
    for track in blend.tracks.into_iter().take(blend::TOP_TRACKS) {
        let side = sides.next();
        if let Some(track) = clean_track(track) {
            cleaned.tracks.push(track);
            cleaned.sides.extend(side.filter(|_| sided));
        }
    }
    cleaned
}

struct Guest {
    name: String,
    seq: u64,
    /// The host's `seq` when they left; `None` while in the room.
    left: Option<u64>,
}

struct Host {
    signer: Signer,
    name: String,
    permission: Permission,
    playback: Playback,
    published: Instant,
    guests: HashMap<String, Guest>,
    adds: VecDeque<Instant>,
    seq: u64,
    /// The host's consent to a Blend, waiting for the guest's.
    mine: Option<Summary>,
    /// A guest's, waiting for the host's: its id and what it put in.
    theirs: Option<(String, Summary)>,
}

impl Host {
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .guests
            .values()
            .filter(|g| g.left.is_none())
            .map(|g| g.name.clone())
            .collect();
        names.sort();
        names
    }

    /// The room as of now: the position has moved on since it was published.
    fn state(&self) -> Down {
        let mut playback = self.playback.clone();
        if playback.playing {
            playback.position_sec += self.published.elapsed().as_secs_f64() * playback.speed;
        }
        Down::State {
            room: RoomState {
                host: self.name.clone(),
                permission: self.permission,
                guests: self.names(),
                playback,
            },
        }
    }

    fn seal(&mut self, room: &Room, message: Down) -> Option<Vec<u8>> {
        self.seq += 1;
        let json = serde_json::to_vec(&FromHost {
            seq: self.seq,
            message,
        })
        .ok()?;
        room.seal_down(&self.signer, &json).ok()
    }

    /// Anyone coming or going withdraws the consent given while they were not there.
    fn forget_blend(&mut self) {
        self.mine = None;
        self.theirs = None;
    }

    /// Makes the Blend once both have agreed.
    fn try_blend(&mut self, desktop: &dyn Desktop) -> Option<Down> {
        if self.mine.is_none() || self.theirs.is_none() {
            return None;
        }
        let (mine, (to, theirs)) = (self.mine.take()?, self.theirs.take()?);
        let guest = self.guests.get(&to)?.name.clone();
        let made = blend::blend([self.name.clone(), guest], &mine, &theirs);
        desktop.send(JamEvent::Blend {
            blend: made.clone(),
        });
        Some(Down::Blend { to, blend: made })
    }

    /// Returns what to publish.
    fn receive(&mut self, message: FromGuest, desktop: &dyn Desktop) -> Option<Down> {
        let FromGuest { from, seq, message } = message;
        if let Some(guest) = self.guests.get_mut(&from) {
            // The broker may deliver twice, or replay.
            if seq <= guest.seq {
                return None;
            }
            guest.seq = seq;
        } else if !matches!(message, Up::Hello { .. }) || self.names().len() >= MAX_GUESTS {
            return None;
        } else if self.guests.len() >= MAX_SENDERS {
            let longest_gone = self
                .guests
                .iter()
                .filter_map(|(id, g)| Some((g.left?, id.clone())))
                .min();
            self.guests.remove(&longest_gone?.1);
        }
        match message {
            Up::Hello { name } => {
                self.forget_blend();
                let name = clean_name(&name);
                self.guests.insert(
                    from,
                    Guest {
                        name,
                        seq,
                        left: None,
                    },
                );
                desktop.send(JamEvent::Guests {
                    guests: self.names(),
                });
                Some(self.state())
            }
            Up::Bye => {
                self.forget_blend();
                self.guests.get_mut(&from)?.left = Some(self.seq);
                desktop.send(JamEvent::Guests {
                    guests: self.names(),
                });
                Some(self.state())
            }
            Up::Blend { summary } => {
                if self.guests.get(&from)?.left.is_some() {
                    return None;
                }
                if self.names().len() != 1 {
                    return Some(Down::BlendRefused { to: from });
                }
                let name = self.guests.get(&from)?.name.clone();
                self.theirs = Some((from, clean_summary(summary)));
                let made = self.try_blend(desktop);
                if made.is_none() {
                    desktop.send(JamEvent::BlendOffer { from: name });
                }
                made
            }
            Up::Add { track, next } => {
                let allowed = match self.permission {
                    Permission::Listen => false,
                    Permission::Add => !next,
                    Permission::PlayNext => true,
                };
                while self.adds.front().is_some_and(|at| at.elapsed() > WINDOW) {
                    self.adds.pop_front();
                }
                let guest = self.guests.get(&from)?;
                match clean_track(track) {
                    Some(track) if allowed && guest.left.is_none() && self.adds.len() < ADDS => {
                        self.adds.push_back(Instant::now());
                        desktop.send(JamEvent::Request {
                            from: guest.name.clone(),
                            track,
                            next,
                        });
                        None
                    }
                    _ => Some(Down::Denied { to: from }),
                }
            }
        }
    }
}

struct Member {
    host_key: Vec<u8>,
    id: String,
    name: String,
    seq: u64,
    host_seq: u64,
    ended: bool,
    /// This guest agreed to a Blend and waits for it.
    asked: bool,
}

impl Member {
    fn seal(&mut self, room: &Room, message: Up) -> Option<Vec<u8>> {
        self.seq += 1;
        let json = serde_json::to_vec(&FromGuest {
            from: self.id.clone(),
            seq: self.seq,
            message,
        })
        .ok()?;
        room.seal_up(&json).ok()
    }

    fn receive(&mut self, message: FromHost, desktop: &dyn Desktop) {
        if self.ended || message.seq <= self.host_seq {
            return;
        }
        self.host_seq = message.seq;
        match message.message {
            Down::State { mut room } => {
                room.host = clean_name(&room.host);
                room.guests = room
                    .guests
                    .iter()
                    .take(MAX_GUESTS)
                    .map(|n| clean_name(n))
                    .collect();
                room.playback = clean_playback(room.playback);
                desktop.send(JamEvent::Room { room });
            }
            Down::Denied { to } => {
                if to == self.id {
                    desktop.send(JamEvent::Denied);
                }
            }
            Down::Blend { to, blend } => {
                // Only one that was asked for.
                if to == self.id && std::mem::take(&mut self.asked) {
                    desktop.send(JamEvent::Blend {
                        blend: clean_blend(blend),
                    });
                }
            }
            Down::BlendRefused { to } => {
                if to == self.id && std::mem::take(&mut self.asked) {
                    desktop.send(JamEvent::BlendRefused);
                }
            }
            Down::End => {
                self.ended = true;
                desktop.send(JamEvent::Ended);
            }
        }
    }
}

// One of these exists at a time, so their sizes do not matter.
#[allow(clippy::large_enum_variant)]
enum Role {
    Host(Host),
    Guest(Member),
}

struct Session {
    room: Room,
    role: Role,
}

impl Session {
    /// The topic to publish on and the sealed message, if this calls for one.
    fn handle(&mut self, event: LinkEvent, desktop: &dyn Desktop) -> Option<(String, Vec<u8>)> {
        let Self { room, role } = self;
        match event {
            LinkEvent::Lost => {
                desktop.send(JamEvent::Link { connected: false });
                None
            }
            LinkEvent::Connected => {
                desktop.send(JamEvent::Link { connected: true });
                match role {
                    Role::Host(host) => {
                        let state = host.state();
                        Some((room.down.clone(), host.seal(room, state)?))
                    }
                    Role::Guest(member) => {
                        let name = member.name.clone();
                        Some((room.up.clone(), member.seal(room, Up::Hello { name })?))
                    }
                }
            }
            LinkEvent::Message(payload) => {
                if payload.len() > MAX_PAYLOAD {
                    return None;
                }
                // Anything not sealed with this room's key is dropped without a word.
                match role {
                    Role::Host(host) => {
                        let json = room.open_up(&payload)?;
                        let message = serde_json::from_slice(&json).ok()?;
                        let reply = host.receive(message, desktop)?;
                        Some((room.down.clone(), host.seal(room, reply)?))
                    }
                    Role::Guest(member) => {
                        let json = room.open_down(&member.host_key, &payload)?;
                        member.receive(serde_json::from_slice(&json).ok()?, desktop);
                        None
                    }
                }
            }
        }
    }
}

struct Active {
    session: Arc<Mutex<Session>>,
    link: Arc<dyn Link>,
    task: tokio::task::JoinHandle<()>,
}

// Also when one is replaced without `leave`.
impl Drop for Active {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn lock(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(|e| e.into_inner())
}

fn not_in_a_jam() -> AppError {
    AppError::new(Code::InvalidInput, "Not in a Jam")
}

/// At most one Jam at a time. Nothing connects until one is hosted or joined.
pub struct Jam {
    broker: Arc<dyn Broker>,
    desktop: Arc<dyn Desktop>,
    active: tokio::sync::Mutex<Option<Active>>,
}

impl Jam {
    pub fn new(broker: Arc<dyn Broker>, desktop: Arc<dyn Desktop>) -> Self {
        Self {
            broker,
            desktop,
            active: Default::default(),
        }
    }

    fn start(&self, room: Room, role: Role) -> Result<Active> {
        let topic = match role {
            Role::Host(_) => &room.up,
            Role::Guest(_) => &room.down,
        };
        let (link, mut events) = self.broker.open(topic)?;
        let session = Arc::new(Mutex::new(Session { room, role }));
        let (shared, out, desktop) = (session.clone(), link.clone(), self.desktop.clone());
        let task = tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                let reply = lock(&shared).handle(event, desktop.as_ref());
                if let Some((topic, payload)) = reply {
                    if let Err(e) = out.publish(&topic, payload).await {
                        tracing::warn!("jam: {e}");
                    }
                }
            }
        });
        Ok(Active {
            session,
            link,
            task,
        })
    }

    /// Opens a new room and returns its invite code.
    pub async fn host(&self, name: &str, permission: Permission) -> Result<String> {
        self.leave().await;
        let (invite, signer) = Invite::create()?;
        let code = invite.code();
        let host = Host {
            signer,
            name: clean_name(name),
            permission,
            playback: Playback::default(),
            published: Instant::now(),
            guests: HashMap::new(),
            adds: VecDeque::new(),
            seq: 0,
            mine: None,
            theirs: None,
        };
        let room = Room::new(&invite)?;
        *self.active.lock().await = Some(self.start(room, Role::Host(host))?);
        Ok(code)
    }

    pub async fn join(&self, code: &str, name: &str) -> Result<()> {
        let invite = Invite::parse(code)?;
        self.leave().await;
        let member = Member {
            host_key: invite.host.to_vec(),
            id: crypto::random_id()?,
            name: clean_name(name),
            seq: 0,
            host_seq: 0,
            ended: false,
            asked: false,
        };
        let room = Room::new(&invite)?;
        *self.active.lock().await = Some(self.start(room, Role::Guest(member))?);
        Ok(())
    }

    /// Says goodbye and disconnects. A host ends the room for everyone.
    pub async fn leave(&self) {
        let Some(active) = self.active.lock().await.take() else {
            return;
        };
        let farewell = {
            let mut session = lock(&active.session);
            let Session { room, role } = &mut *session;
            match role {
                Role::Host(host) => host.seal(room, Down::End).map(|p| (room.down.clone(), p)),
                Role::Guest(member) => member.seal(room, Up::Bye).map(|p| (room.up.clone(), p)),
            }
        };
        active.task.abort();
        if let Some((topic, payload)) = farewell {
            let _ = active.link.publish(&topic, payload).await;
        }
        active.link.close().await;
    }

    async fn send(
        &self,
        make: impl FnOnce(&Room, &mut Role) -> Option<(String, Vec<u8>)>,
    ) -> Result<()> {
        let active = self.active.lock().await;
        let active = active.as_ref().ok_or_else(not_in_a_jam)?;
        let message = {
            let mut session = lock(&active.session);
            let Session { room, role } = &mut *session;
            make(room, role)
        };
        match message {
            Some((topic, payload)) => active.link.publish(&topic, payload).await,
            None => Err(not_in_a_jam()),
        }
    }

    /// Host: what is playing now.
    pub async fn publish(&self, playback: Playback) -> Result<()> {
        self.send(|room, role| match role {
            Role::Host(host) => {
                host.playback = clean_playback(playback);
                host.published = Instant::now();
                let state = host.state();
                Some((room.down.clone(), host.seal(room, state)?))
            }
            Role::Guest(_) => None,
        })
        .await
    }

    /// Host: changes what guests may do.
    pub async fn set_permission(&self, permission: Permission) -> Result<()> {
        self.send(|room, role| match role {
            Role::Host(host) => {
                host.permission = permission;
                let state = host.state();
                Some((room.down.clone(), host.seal(room, state)?))
            }
            Role::Guest(_) => None,
        })
        .await
    }

    /// Agrees to a Blend, putting `summary` in. It is made when both have agreed.
    pub async fn blend(&self, summary: Summary) -> Result<()> {
        let active = self.active.lock().await;
        let active = active.as_ref().ok_or_else(not_in_a_jam)?;
        let message = {
            let mut session = lock(&active.session);
            let Session { room, role } = &mut *session;
            match role {
                Role::Guest(member) => {
                    member.asked = true;
                    member
                        .seal(room, Up::Blend { summary })
                        .map(|p| (room.up.clone(), p))
                }
                Role::Host(host) => {
                    if host.names().len() != 1 {
                        return Err(AppError::new(
                            Code::InvalidInput,
                            "A Blend is between two people",
                        ));
                    }
                    host.mine = Some(summary);
                    host.try_blend(self.desktop.as_ref())
                        .and_then(|down| Some((room.down.clone(), host.seal(room, down)?)))
                }
            }
        };
        match message {
            Some((topic, payload)) => active.link.publish(&topic, payload).await,
            None => Ok(()),
        }
    }

    /// Guest: asks the host to add a Track.
    pub async fn add(&self, track: Track, next: bool) -> Result<()> {
        self.send(|room, role| match role {
            Role::Guest(member) => {
                Some((room.up.clone(), member.seal(room, Up::Add { track, next })?))
            }
            Role::Host(_) => None,
        })
        .await
    }
}

#[cfg(test)]
mod tests;
