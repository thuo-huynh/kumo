//! "Listening to" on the user's Discord status, over Discord's local pipe. Off unless the
//! user turns it on. Discord knows whose status it is, so nobody signs in to anything
//! (ADR-0033). With no Discord running, nothing happens.

use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::settings::Language;
use crate::{covers, origin};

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
}

/// What to show, and the language of its buttons; no activity takes the status down but
/// keeps the pipe.
type Update = Option<(Language, Option<Activity>)>;

pub trait Pipe: Read + Write + Send {}
impl<T: Read + Write + Send> Pipe for T {}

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
fn read_frame(pipe: &mut dyn Pipe) -> std::io::Result<u32> {
    let mut head = [0_u8; 8];
    pipe.read_exact(&mut head)?;
    let [a, b, c, d, e, f, g, h] = head;
    let length = u32::from_le_bytes([e, f, g, h]);
    if length > MAX_FRAME {
        return Err(std::io::Error::other("an answer too long"));
    }
    pipe.read_exact(&mut vec![0; length as usize])?;
    Ok(u32::from_le_bytes([a, b, c, d]))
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

fn open(connect: &Connect) -> Option<Box<dyn Pipe>> {
    let mut pipe = connect()?;
    write_frame(
        pipe.as_mut(),
        HANDSHAKE,
        &json!({ "v": 1, "client_id": APP_ID }),
    )
    .ok()?;
    // Anything but a frame is Discord closing on an application it does not know.
    (read_frame(pipe.as_mut()).ok()? == FRAME).then_some(pipe)
}

fn run(updates: Receiver<Update>, connect: Connect, pace: Duration) {
    let mut open_pipe: Option<Box<dyn Pipe>> = None;
    let mut nonce = 0;
    while let Ok(mut update) = updates.recv() {
        // Only the latest matters.
        while let Ok(newer) = updates.try_recv() {
            update = newer;
        }
        let Some((language, activity)) = update else {
            // Closing the pipe takes the status down too.
            open_pipe = None;
            continue;
        };
        // Nothing to take down on a pipe that was never opened.
        if activity.is_none() && open_pipe.is_none() {
            continue;
        }
        nonce += 1;
        let body = command(activity.as_ref(), language, nonce);
        let send = |pipe: &mut dyn Pipe| {
            write_frame(pipe, FRAME, &body)?;
            read_frame(pipe)
        };
        // Discord may have been restarted since the last update, so try a second time.
        for _ in 0..2 {
            if open_pipe.is_none() {
                open_pipe = open(&connect);
            }
            let Some(pipe) = open_pipe.as_mut() else {
                break;
            };
            if send(pipe.as_mut()).is_ok() {
                break;
            }
            open_pipe = None;
        }
        std::thread::sleep(pace);
    }
}

/// The thread that talks to Discord, so a slow pipe holds nothing else up.
pub struct Presence(Sender<Update>);

impl Presence {
    pub fn start(connect: Connect, pace: Duration) -> Self {
        let (sender, updates) = channel();
        std::thread::spawn(move || run(updates, connect, pace));
        Self(sender)
    }

    pub fn local() -> Self {
        Self::start(Box::new(local_pipe), PACE)
    }

    pub fn show(&self, language: Language, activity: Option<Activity>) {
        let _ = self.0.send(Some((language, activity)));
    }

    pub fn clear(&self) {
        let _ = self.0.send(None);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// Records what is written and answers every read with an empty frame.
    struct Fake(Arc<Mutex<Vec<u8>>>, usize);

    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let answer = [FRAME.to_le_bytes(), 0_u32.to_le_bytes()].concat();
            let at = self.1 % answer.len();
            let n = buf.len().min(answer.len() - at);
            buf[..n].copy_from_slice(&answer[at..at + n]);
            self.1 += n;
            Ok(n)
        }
    }

    impl Write for Fake {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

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
        let written = Arc::new(Mutex::new(Vec::new()));
        let (sender, updates) = channel();
        let pipe = written.clone();
        let worker = std::thread::spawn(move || {
            run(
                updates,
                Box::new(move || Some(Box::new(Fake(pipe.clone(), 0)) as Box<dyn Pipe>)),
                Duration::ZERO,
            )
        });
        let wait = |count: usize| {
            while frames(&written.lock().unwrap()).len() < count {
                std::thread::yield_now();
            }
        };
        sender.send(Some((Language::En, Some(activity())))).unwrap();
        wait(2);
        sender.send(Some((Language::En, None))).unwrap();
        wait(3);
        drop(sender);
        worker.join().unwrap();

        let frames = frames(&written.lock().unwrap());
        assert_eq!(
            frames[0],
            (HANDSHAKE, json!({ "v": 1, "client_id": APP_ID }))
        );
        let shown = &frames[1].1["args"]["activity"];
        assert_eq!(shown["details"], "A ");
        assert_eq!(shown["type"], 2);
        assert_eq!(shown["timestamps"], json!({ "start": 1000, "end": 91000 }));
        assert_eq!(frames[2].1["args"]["activity"], Value::Null);
    }

    #[test]
    fn without_discord_nothing_happens() {
        let presence = Presence::start(Box::new(|| None), Duration::ZERO);
        presence.show(Language::En, None);
        presence.clear();
    }
}
