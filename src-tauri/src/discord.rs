//! "Listening to" on the user's Discord status, over Discord's local pipe. Off unless the
//! user turns it on. Discord knows whose status it is, so nobody signs in to anything
//! (ADR-0033). With no Discord running, nothing happens.

use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use crate::settings::Language;
use crate::{covers, jam, origin};

/// Kumo's own application on Discord. Its name there is what follows "Listening to", and
/// the number is no secret.
pub const APP_ID: &str = "1585935676224839692";

/// Discord takes about five updates in twenty seconds.
const PACE: Duration = Duration::from_secs(4);
/// Longest answer read from the pipe.
const MAX_FRAME: u32 = 64 * 1024;

/// Discord fetches pictures itself. A tag, so older versions keep their logo if it moves.
const LOGO: &str =
    "https://raw.githubusercontent.com/thuo-huynh/kumo/v0.2.1/src-tauri/icons/icon.png";
const HOME: &str = "https://github.com/thuo-huynh/kumo/releases/latest";
const COVER_SIZE: u32 = 544;
/// Longest address Discord takes; a longer one would lose the whole status.
const MAX_URL: usize = 256;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const PING: u32 = 3;
const PONG: u32 = 4;

/// How often an open pipe is looked at for a join.
const LISTEN_EVERY: Duration = Duration::from_secs(1);
/// How long Discord keeps a join for a program it has just started, by its documentation.
const HELD: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub video_id: String,
    pub title: String,
    pub artists: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    /// When the Track would have started, were it never paused, in milliseconds.
    pub started_at: i64,
    pub duration_sec: u32,
    /// The Jam this user hosts, when whoever sees the status may join it.
    pub jam: Option<Room>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    /// The invite code. Discord gives it to whoever presses Join.
    pub code: String,
    /// The host and the guests.
    pub people: usize,
}

enum Update {
    /// What to show, and the language of its buttons; no activity takes the status down but
    /// keeps the pipe.
    Show(Language, Box<Option<Activity>>),
    Clear,
    Listen,
}

pub trait Pipe: Read + Write + Send {
    /// Whether Discord has said something not read yet. A read without that would block, and
    /// on Windows hold up every write to the pipe with it.
    fn waiting(&mut self) -> std::io::Result<bool>;
}

#[cfg(windows)]
impl Pipe for std::fs::File {
    fn waiting(&mut self) -> std::io::Result<bool> {
        crate::win::pipe::waiting(self)
    }
}

/// Only Windows is told of joins between two updates.
#[cfg(unix)]
impl Pipe for std::os::unix::net::UnixStream {
    fn waiting(&mut self) -> std::io::Result<bool> {
        Ok(false)
    }
}

/// Told the code of a Jam to join.
pub type Join = Box<dyn Fn(String) + Send>;

/// Opens Discord's pipe, when Discord is running.
pub type Connect = Box<dyn Fn() -> Option<Box<dyn Pipe>> + Send>;

/// Discord listens on the first of ten names nothing else has taken.
fn local_pipe() -> Option<Box<dyn Pipe>> {
    (0..10).find_map(|i| {
        #[cfg(windows)]
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!(r"\\.\pipe\discord-ipc-{i}"));
        #[cfg(unix)]
        let opened = std::os::unix::net::UnixStream::connect(
            std::path::PathBuf::from(
                std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into()),
            )
            .join(format!("discord-ipc-{i}")),
        );
        opened.ok().map(|pipe| Box::new(pipe) as Box<dyn Pipe>)
    })
}

fn write_frame(pipe: &mut dyn Pipe, op: u32, body: &Value) -> std::io::Result<()> {
    let body = body.to_string();
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body.as_bytes());
    pipe.write_all(&frame)?;
    pipe.flush()
}

/// Every write is answered; an answer left unread would in time block Discord.
fn read_frame(pipe: &mut dyn Pipe) -> std::io::Result<Frame> {
    let mut head = [0_u8; 8];
    pipe.read_exact(&mut head)?;
    let [a, b, c, d, e, f, g, h] = head;
    let length = u32::from_le_bytes([e, f, g, h]);
    if length > MAX_FRAME {
        return Err(std::io::Error::other("an answer too long"));
    }
    let mut body = vec![0; length as usize];
    pipe.read_exact(&mut body)?;
    let body = serde_json::from_slice(&body).unwrap_or_default();
    Ok((u32::from_le_bytes([a, b, c, d]), body))
}

/// Discord wants between 2 and 128 characters.
fn text(value: &str) -> String {
    let mut text: String = value.chars().take(128).collect();
    while text.chars().count() < 2 {
        text.push(' ');
    }
    text
}

/// The cover, when Discord can fetch it: not one kept on this computer.
fn cover(activity: &Activity) -> Option<String> {
    let url = covers::sized(activity.cover_url.as_deref()?, COVER_SIZE);
    (url.starts_with("https://") && url.len() <= MAX_URL).then_some(url)
}

/// Names the room for Discord, which shows it to everyone; the code cannot be told from it.
fn party(code: &str) -> String {
    let digest = Sha1::digest(format!("party {code}").as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn command(activity: Option<&Activity>, language: Language, nonce: u64) -> Value {
    let (listen, get) = match language {
        Language::Vi => ("Nghe trên YouTube Music", "Tải Kumo"),
        Language::En => ("Play on YouTube Music", "Get Kumo"),
    };
    let activity = activity.map(|a| {
        let mut shown = json!({
            // "Listening to"
            "type": 2,
            // The title, not the application's name, under the user's name.
            "status_display_type": 2,
            "details": text(&a.title),
            "timestamps": { "start": a.started_at },
        });
        if !a.artists.is_empty() {
            shown["state"] = text(&a.artists).into();
        }
        shown["assets"] = match cover(a) {
            Some(url) => {
                json!({ "large_image": url, "small_image": LOGO, "small_text": "Kumo" })
            }
            None => json!({ "large_image": LOGO }),
        };
        if let Some(album) = a.album.as_deref().filter(|album| !album.is_empty()) {
            shown["assets"]["large_text"] = text(album).into();
        }
        let get = json!({ "label": get, "url": HOME });
        shown["buttons"] = if origin::is_youtube(&a.video_id) {
            let url = format!("https://music.youtube.com/watch?v={}", a.video_id);
            shown["details_url"] = url.as_str().into();
            json!([{ "label": listen, "url": url }, get])
        } else {
            json!([get])
        };
        if let Some(room) = &a.jam {
            shown["party"] = json!({
                "id": party(&room.code),
                "size": [room.people, room.people.max(jam::MAX_GUESTS + 1)],
            });
            shown["secrets"] = json!({ "join": room.code });
            // Discord refuses a status that has both.
            shown.as_object_mut().map(|shown| shown.remove("buttons"));
        }
        if a.duration_sec > 0 {
            shown["timestamps"]["end"] = (a.started_at + i64::from(a.duration_sec) * 1000).into();
        }
        shown
    });
    json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": nonce.to_string(),
    })
}

/// One frame's kind and, when it is JSON, what it says.
type Frame = (u32, Value);

/// The code of the Jam in a frame that says the user pressed Join on someone's status.
fn joined((_, body): &Frame) -> Option<String> {
    (body["cmd"] == "DISPATCH" && body["evt"] == "ACTIVITY_JOIN")
        .then(|| body["data"]["secret"].as_str().map(str::to_string))
        .flatten()
}

/// Kumo's end of the pipe.
struct Line<'a> {
    pipe: Box<dyn Pipe>,
    join: &'a Join,
}

impl<'a> Line<'a> {
    fn open(connect: &Connect, join: &'a Join) -> Option<Self> {
        let mut line = Self {
            pipe: connect()?,
            join,
        };
        let hello = json!({ "v": 1, "client_id": APP_ID });
        write_frame(line.pipe.as_mut(), HANDSHAKE, &hello).ok()?;
        // Anything but a frame is Discord closing on an application it does not know.
        if read_frame(line.pipe.as_mut()).ok()?.0 != FRAME {
            return None;
        }
        let subscribe =
            json!({ "cmd": "SUBSCRIBE", "evt": "ACTIVITY_JOIN", "args": {}, "nonce": "join" });
        line.ask(&subscribe).ok()?;
        Some(line)
    }

    /// Takes in one frame; true for one that answers something Kumo sent.
    fn hear(&mut self) -> std::io::Result<bool> {
        let frame = read_frame(self.pipe.as_mut())?;
        match frame.0 {
            FRAME => {}
            PING => {
                write_frame(self.pipe.as_mut(), PONG, &frame.1)?;
                return Ok(false);
            }
            _ => return Err(std::io::Error::other("Discord closed the pipe")),
        }
        if let Some(code) = joined(&frame) {
            (self.join)(code);
        }
        Ok(frame.1["cmd"] != "DISPATCH")
    }

    /// Sends a command and reads up to its answer.
    fn ask(&mut self, command: &Value) -> std::io::Result<()> {
        write_frame(self.pipe.as_mut(), FRAME, command)?;
        while !self.hear()? {}
        Ok(())
    }

    /// Takes in what Discord said by itself.
    fn catch_up(&mut self) -> std::io::Result<()> {
        while self.pipe.waiting()? {
            self.hear()?;
        }
        Ok(())
    }
}

fn run(updates: Receiver<Update>, connect: Connect, join: Join, pace: Duration) {
    let mut line: Option<Line> = None;
    let mut nonce = 0;
    // While Discord holds a join for Kumo, the pipe stays open with nothing to show.
    let mut listening: Option<Instant> = None;
    loop {
        // Nobody can join without a pipe, so then there is nothing to wake up for.
        let update = if line.is_some() {
            updates.recv_timeout(LISTEN_EVERY)
        } else {
            updates.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        if listening.is_some_and(|until| Instant::now() >= until) {
            listening = None;
        }
        let mut status = None;
        let mut next = match update {
            Ok(update) => Some(update),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // Only the latest status matters.
        while let Some(update) = next {
            match update {
                Update::Listen => listening = Some(Instant::now() + HELD),
                Update::Show(language, activity) => status = Some(Some((language, *activity))),
                Update::Clear => status = Some(None),
            }
            next = updates.try_recv().ok();
        }
        let shown = match status {
            // Closing the pipe takes the status down too.
            Some(None) if listening.is_none() => {
                line = None;
                continue;
            }
            Some(None) => Some((Language::default(), None)),
            Some(shown) => shown,
            None => None,
        };
        let Some((language, activity)) = shown else {
            if listening.is_some() && line.is_none() {
                line = Line::open(&connect, &join);
            }
            if line.as_mut().is_some_and(|line| line.catch_up().is_err()) {
                line = None;
            }
            continue;
        };
        // Nothing to take down on a pipe that was never opened.
        if activity.is_none() && line.is_none() {
            continue;
        }
        nonce += 1;
        let body = command(activity.as_ref(), language, nonce);
        // Discord may have been restarted since the last update, so try a second time.
        for _ in 0..2 {
            if line.is_none() {
                line = Line::open(&connect, &join);
            }
            let Some(open) = line.as_mut() else {
                break;
            };
            if open.ask(&body).is_ok() {
                break;
            }
            line = None;
        }
        std::thread::sleep(pace);
    }
}

/// The thread that talks to Discord, so a slow pipe holds nothing else up.
pub struct Presence(Sender<Update>);

impl Presence {
    pub fn start(connect: Connect, join: Join, pace: Duration) -> Self {
        let (sender, updates) = channel();
        std::thread::spawn(move || run(updates, connect, join, pace));
        Self(sender)
    }

    /// `join` is given the Jam's code when the user presses Join on someone's status.
    pub fn local(join: Join) -> Self {
        Self::start(Box::new(local_pipe), join, PACE)
    }

    pub fn show(&self, language: Language, activity: Option<Activity>) {
        let _ = self.0.send(Update::Show(language, Box::new(activity)));
    }

    pub fn clear(&self) {
        let _ = self.0.send(Update::Clear);
    }

    /// Discord started Kumo for a join, and holds it until Kumo asks.
    pub fn listen(&self) {
        let _ = self.0.send(Update::Listen);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use super::*;

    fn frame(op: u32, body: &str) -> Vec<u8> {
        let head = [op.to_le_bytes(), (body.len() as u32).to_le_bytes()].concat();
        [&head, body.as_bytes()].concat()
    }

    /// Records what is written. Reads get what Discord says by itself, then empty answers.
    struct Fake {
        written: Arc<Mutex<Vec<u8>>>,
        says: Arc<Mutex<VecDeque<u8>>>,
    }

    impl Pipe for Fake {
        fn waiting(&mut self) -> std::io::Result<bool> {
            Ok(!self.says.lock().unwrap().is_empty())
        }
    }

    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let mut says = self.says.lock().unwrap();
            if says.is_empty() {
                says.extend(frame(FRAME, ""));
            }
            says.read(buf)
        }
    }

    impl Write for Fake {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.written.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Discord as one test sees it.
    #[derive(Default, Clone)]
    struct Client {
        written: Arc<Mutex<Vec<u8>>>,
        says: Arc<Mutex<VecDeque<u8>>>,
        joined: Arc<Mutex<Vec<String>>>,
    }

    impl Client {
        fn presence(&self) -> Presence {
            let (pipe, joined) = (self.clone(), self.joined.clone());
            Presence::start(
                Box::new(move || {
                    Some(Box::new(Fake {
                        written: pipe.written.clone(),
                        says: pipe.says.clone(),
                    }))
                }),
                Box::new(move |code| joined.lock().unwrap().push(code)),
                Duration::ZERO,
            )
        }

        fn frames(&self) -> Vec<(u32, Value)> {
            frames(&self.written.lock().unwrap())
        }
    }

    fn wait(what: &str, done: impl Fn() -> bool) {
        let until = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < until, "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    const JOIN: &str = r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN","data":{"secret":"KJ1-x"}}"#;

    fn frames(mut bytes: &[u8]) -> Vec<(u32, Value)> {
        let mut frames = Vec::new();
        while bytes.len() >= 8 {
            let op = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            let length = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
            frames.push((op, serde_json::from_slice(&bytes[8..8 + length]).unwrap()));
            bytes = &bytes[8 + length..];
        }
        frames
    }

    fn activity() -> Activity {
        Activity {
            video_id: "abc-1".into(),
            title: "A".into(),
            artists: "Bo".into(),
            album: Some("First".into()),
            cover_url: Some("https://lh3.googleusercontent.com/x=w60-h60-l90-rj".into()),
            started_at: 1000,
            duration_sec: 90,
            jam: None,
        }
    }

    fn shown(activity: &Activity) -> Value {
        command(Some(activity), Language::En, 1)["args"]["activity"].clone()
    }

    #[test]
    fn a_track_shows_its_title_cover_album_and_a_way_to_play_it() {
        let shown = shown(&activity());
        assert_eq!(shown["status_display_type"], 2);
        assert_eq!(
            shown["assets"],
            json!({
                "large_image": "https://lh3.googleusercontent.com/x=w544-h544-l90-rj",
                "large_text": "First",
                "small_image": LOGO,
                "small_text": "Kumo",
            })
        );
        let song = "https://music.youtube.com/watch?v=abc-1";
        assert_eq!(shown["details_url"], song);
        assert_eq!(
            shown["buttons"],
            json!([
                { "label": "Play on YouTube Music", "url": song },
                { "label": "Get Kumo", "url": HOME },
            ])
        );
    }

    #[test]
    fn a_file_on_this_computer_shows_the_logo_and_nothing_of_where_it_is() {
        let shown = shown(&Activity {
            video_id: "local:3f2a".into(),
            artists: String::new(),
            album: None,
            cover_url: Some("C:\\Music\\cover.jpg".into()),
            ..activity()
        });
        assert_eq!(shown["assets"], json!({ "large_image": LOGO }));
        assert_eq!(shown["buttons"].as_array().unwrap().len(), 1);
        assert!(shown.get("details_url").is_none());
        assert!(shown.get("state").is_none());
        assert!(!shown.to_string().contains("Music"));
    }

    #[test]
    fn it_shakes_hands_then_shows_and_takes_down_the_track() {
        let client = Client::default();
        let presence = client.presence();
        presence.show(Language::En, Some(activity()));
        wait("shown", || client.frames().len() == 3);
        presence.show(Language::En, None);
        wait("taken down", || client.frames().len() == 4);

        let frames = client.frames();
        assert_eq!(
            frames[0],
            (HANDSHAKE, json!({ "v": 1, "client_id": APP_ID }))
        );
        assert_eq!(frames[1].1["evt"], "ACTIVITY_JOIN");
        let shown = &frames[2].1["args"]["activity"];
        assert_eq!(shown["details"], "A ");
        assert_eq!(shown["type"], 2);
        assert_eq!(shown["timestamps"], json!({ "start": 1000, "end": 91000 }));
        assert_eq!(frames[3].1["args"]["activity"], Value::Null);
    }

    #[test]
    fn a_hosted_jam_can_be_joined_and_its_code_is_only_in_the_secret() {
        let code = format!("KJ1-{}", "x".repeat(86));
        let shown = shown(&Activity {
            jam: Some(Room {
                code: code.clone(),
                people: 3,
            }),
            ..activity()
        });
        assert_eq!(shown["secrets"], json!({ "join": code }));
        assert_eq!(shown["party"]["size"], json!([3, 65]));
        assert!(shown.get("buttons").is_none());
        // Longer than 128 characters, Discord refuses the whole status.
        assert!(code.len() <= 128);
        assert_eq!(shown.to_string().matches(&code).count(), 1);
    }

    #[test]
    fn a_join_is_passed_on_whenever_it_comes_and_pings_are_answered() {
        let client = Client::default();
        let presence = client.presence();
        presence.show(Language::En, Some(activity()));
        wait("shown", || client.frames().len() == 3);
        // Said between two updates.
        let said = [frame(PING, "{}"), frame(FRAME, JOIN)].concat();
        client.says.lock().unwrap().extend(said);
        wait("joined", || *client.joined.lock().unwrap() == ["KJ1-x"]);
        assert_eq!(client.frames()[3].0, PONG);
    }

    #[test]
    fn started_by_discord_it_asks_for_the_join_with_nothing_to_show() {
        let client = Client::default();
        // The first frame answers the handshake; the join comes before the next answer.
        let said = [frame(FRAME, ""), frame(FRAME, JOIN)].concat();
        client.says.lock().unwrap().extend(said);
        let presence = client.presence();
        presence.listen();
        wait("joined", || *client.joined.lock().unwrap() == ["KJ1-x"]);
        assert_eq!(client.frames().len(), 2);
    }

    #[test]
    fn without_discord_nothing_happens() {
        let presence = Presence::start(Box::new(|| None), Box::new(|_| {}), Duration::ZERO);
        presence.show(Language::En, None);
        presence.listen();
        presence.clear();
    }
}
