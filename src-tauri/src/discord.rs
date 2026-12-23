//! "Listening to" on the user's Discord status, over Discord's local pipe. Off unless the
//! user turns it on and names their Discord application. With no Discord running, nothing
//! happens.

use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};

/// Discord takes about five updates in twenty seconds.
const PACE: Duration = Duration::from_secs(4);
/// Longest answer read from the pipe.
const MAX_FRAME: u32 = 64 * 1024;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub title: String,
    pub artists: String,
    /// When the Track would have started, were it never paused, in milliseconds.
    pub started_at: i64,
    pub duration_sec: u32,
}

/// The application to show as, and what to show; no activity takes the status down.
type Update = Option<(String, Option<Activity>)>;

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

fn command(activity: Option<&Activity>, nonce: u64) -> Value {
    let activity = activity.map(|a| {
        let mut shown = json!({
            // "Listening to"
            "type": 2,
            "details": text(&a.title),
            "state": text(&a.artists),
            "timestamps": { "start": a.started_at },
        });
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

struct Open {
    pipe: Box<dyn Pipe>,
    app_id: String,
}

fn open(connect: &Connect, app_id: &str) -> Option<Open> {
    let mut pipe = connect()?;
    write_frame(
        pipe.as_mut(),
        HANDSHAKE,
        &json!({ "v": 1, "client_id": app_id }),
    )
    .ok()?;
    // Anything but a frame is Discord closing on an application it does not know.
    (read_frame(pipe.as_mut()).ok()? == FRAME).then(|| Open {
        pipe,
        app_id: app_id.to_string(),
    })
}

fn run(updates: Receiver<Update>, connect: Connect, pace: Duration) {
    let mut open_pipe: Option<Open> = None;
    let mut nonce = 0;
    while let Ok(mut update) = updates.recv() {
        // Only the latest matters.
        while let Ok(newer) = updates.try_recv() {
            update = newer;
        }
        let Some((app_id, activity)) = update else {
            // Closing the pipe takes the status down too.
            open_pipe = None;
            continue;
        };
        if open_pipe.as_ref().is_some_and(|o| o.app_id != app_id) {
            open_pipe = None;
        }
        // Nothing to take down on a pipe that was never opened.
        if activity.is_none() && open_pipe.is_none() {
            continue;
        }
        nonce += 1;
        let body = command(activity.as_ref(), nonce);
        let send = |o: &mut Open| {
            write_frame(o.pipe.as_mut(), FRAME, &body)?;
            read_frame(o.pipe.as_mut())
        };
        // Discord may have been restarted since the last update, so try a second time.
        for _ in 0..2 {
            if open_pipe.is_none() {
                open_pipe = open(&connect, &app_id);
            }
            let Some(o) = open_pipe.as_mut() else { break };
            if send(o).is_ok() {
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

    pub fn show(&self, app_id: &str, activity: Option<Activity>) {
        let _ = self.0.send(Some((app_id.to_string(), activity)));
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
        let activity = Activity {
            title: "A".into(),
            artists: "Bo".into(),
            started_at: 1000,
            duration_sec: 90,
        };
        let wait = |count: usize| {
            while frames(&written.lock().unwrap()).len() < count {
                std::thread::yield_now();
            }
        };
        sender.send(Some(("42".into(), Some(activity)))).unwrap();
        wait(2);
        sender.send(Some(("42".into(), None))).unwrap();
        wait(3);
        drop(sender);
        worker.join().unwrap();

        let frames = frames(&written.lock().unwrap());
        assert_eq!(frames[0], (HANDSHAKE, json!({ "v": 1, "client_id": "42" })));
        let shown = &frames[1].1["args"]["activity"];
        assert_eq!(shown["details"], "A ");
        assert_eq!(shown["type"], 2);
        assert_eq!(shown["timestamps"], json!({ "start": 1000, "end": 91000 }));
        assert_eq!(frames[2].1["args"]["activity"], Value::Null);
    }

    #[test]
    fn without_discord_nothing_happens() {
        let presence = Presence::start(Box::new(|| None), Duration::ZERO);
        presence.show("42", None);
        presence.clear();
    }
}
