//! Phone remote: paired phones on the local network see the Player and send it a closed
//! set of messages. Nothing here reaches Tauri IPC, and nothing here owns playback:
//! commands are handed to the Player in the desktop WebView.

pub mod commands;
pub mod server;

use std::collections::HashMap;
use std::net::{IpAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch};

use crate::error::{AppError, Code, Result};

/// How long a pairing code on screen stays good.
const PAIRING_TTL: Duration = Duration::from_secs(5 * 60);
const MAX_DEVICES: usize = 20;
/// Messages waiting for one phone before new ones are dropped.
const BACKLOG: usize = 64;

/// What a phone may ask the Player to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PlayerCommand {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Seek { position: f64 },
    Volume { volume: f64 },
    Jump { position: u32 },
}

/// What the audio element on the phone reports.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioEvent {
    Timeupdate,
    Loadedmetadata,
    Playing,
    Waiting,
    Ended,
    Error,
}

/// Everything a phone can say.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FromPhone {
    Command {
        command: PlayerCommand,
    },
    PlayHere,
    PlayThere,
    #[serde(rename_all = "camelCase")]
    Audio {
        load_id: u64,
        event: AudioEvent,
        position: f64,
        duration: f64,
    },
}

/// The Player as a phone shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub track: Option<SnapshotTrack>,
    pub status: String,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub volume: f64,
    pub muted: bool,
    pub up_next: Vec<QueueRow>,
    pub language: String,
    /// The colours the desktop wears; only the page reads them.
    #[serde(default)]
    pub theme: serde_json::Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotTrack {
    pub title: String,
    pub artists: Vec<String>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QueueRow {
    pub position: u32,
    pub title: String,
    pub artists: Vec<String>,
}

/// What the desktop's audio engine asks of the phone's.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DeskAudio {
    #[serde(rename_all = "camelCase")]
    Load {
        load_id: u64,
        url: String,
    },
    Play,
    Pause,
    Seek {
        position: f64,
    },
    Volume {
        volume: f64,
        muted: bool,
    },
    Speed {
        speed: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ToPhone {
    State {
        state: Snapshot,
    },
    /// Whether this phone, or another one, is where the sound comes out.
    Output {
        here: bool,
        elsewhere: bool,
    },
    #[serde(rename_all = "camelCase")]
    Load {
        load_id: u64,
        url: String,
    },
    Play,
    Pause,
    Seek {
        position: f64,
    },
    Volume {
        volume: f64,
        muted: bool,
    },
    Speed {
        speed: f64,
    },
}

/// What the desktop WebView is told.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DeskEvent {
    Command {
        command: PlayerCommand,
    },
    /// The sound moved to a phone, or back. `keep_playing` is false when the phone was
    /// lost, so the computer's speakers do not start by themselves.
    #[serde(rename_all = "camelCase")]
    Output {
        name: Option<String>,
        keep_playing: bool,
    },
    #[serde(rename_all = "camelCase")]
    Audio {
        load_id: u64,
        event: AudioEvent,
        position: f64,
        duration: f64,
    },
    /// The number of open phone pages changed, or one of them needs the state.
    Clients {
        count: usize,
    },
}

/// The desktop WebView; faked in tests.
pub trait Desktop: Send + Sync {
    fn send(&self, event: DeskEvent);
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Device {
    id: String,
    name: String,
    /// SHA-256 of the token; the token itself is only on the phone.
    token_hash: String,
    last_seen: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    /// Off until the user turns it on. Kept out of Settings so that restoring a backup
    /// can never open the network.
    enabled: bool,
    devices: Vec<Device>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub last_seen: u64,
    pub connected: bool,
}

struct Client {
    device: String,
    tx: mpsc::Sender<ToPhone>,
}

/// The phone the sound comes out of, and what it needs to resume after reconnecting.
struct Output {
    device: String,
    load: Option<(u64, String)>,
    position: f64,
    playing: bool,
    volume: Option<(f64, bool)>,
    speed: Option<f64>,
    /// The connection whose loss the grace period now running is for.
    lost: Option<u64>,
    /// Dropped with the output, which ends any stream still being sent.
    live: watch::Sender<()>,
}

#[derive(Default)]
struct Inner {
    stored: Stored,
    pairing: Option<(String, Instant)>,
    clients: HashMap<u64, Client>,
    next_client: u64,
    snapshot: Option<Snapshot>,
    output: Option<Output>,
}

pub struct Hub {
    path: PathBuf,
    desktop: Arc<dyn Desktop>,
    /// How long the output phone may be gone before the computer takes the sound back.
    grace: Duration,
    inner: Mutex<Inner>,
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| AppError::new(Code::Internal, "No random numbers"))?;
    Ok(bytes)
}

fn digest(value: &str) -> String {
    URL_SAFE_NO_PAD.encode(ring::digest::digest(
        &ring::digest::SHA256,
        value.as_bytes(),
    ))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Addresses that only exist inside a home or office network, or on this machine.
pub fn is_lan(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        // Unique local (fc00::/7) and link local (fe80::/10); std's tests for them are
        // newer than the oldest Rust Kumo builds with.
        IpAddr::V6(ip) => {
            let first = ip.segments()[0];
            ip.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}

fn device_name(user_agent: &str) -> &'static str {
    ["iPhone", "iPad", "Android", "Macintosh", "Windows", "Linux"]
        .into_iter()
        .find(|name| user_agent.contains(name))
        .unwrap_or("Browser")
}

/// Redirects stay on the media hosts.
pub(crate) fn media_redirects() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() < 5 && playable(attempt.url().as_str()) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    })
}

/// This machine's address on the way to `to`. Connecting a UDP socket only picks a
/// route; nothing is sent.
pub(crate) fn address_towards(to: IpAddr) -> std::io::Result<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect((to, 9))?;
    Ok(socket.local_addr()?.ip())
}

/// The only addresses a phone's audio may be fetched from.
pub(crate) fn playable(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str()
                .is_some_and(|host| host.ends_with(".googlevideo.com"))
    })
}

/// What the Player may hand over: a stream, or an address of Kumo's own.
pub(crate) fn loadable(url: &str) -> bool {
    playable(url) || crate::files::id_of(url).is_some()
}

fn send(client: &Client, message: ToPhone) {
    // A phone that stopped reading misses messages rather than filling memory.
    let _ = client.tx.try_send(message);
}

impl Inner {
    /// Cuts a device off; true if it had the sound.
    fn forget(&mut self, id: &str) -> bool {
        let held = self.output.as_ref().is_some_and(|o| o.device == id);
        if held {
            self.to_device(id, ToPhone::Pause);
            self.output = None;
            self.announce_output();
        }
        self.stored.devices.retain(|d| d.id != id);
        self.clients.retain(|_, c| c.device != id);
        held
    }

    fn to_device(&self, device: &str, message: ToPhone) {
        for client in self.clients.values().filter(|c| c.device == device) {
            send(client, message.clone());
        }
    }

    fn announce_output(&self) {
        let holder = self.output.as_ref().map(|o| o.device.as_str());
        for client in self.clients.values() {
            let here = holder == Some(client.device.as_str());
            let elsewhere = holder.is_some() && !here;
            send(client, ToPhone::Output { here, elsewhere });
        }
    }

    fn name_of(&self, device: &str) -> Option<String> {
        self.stored
            .devices
            .iter()
            .find(|d| d.id == device)
            .map(|d| d.name.clone())
    }
}

impl Hub {
    pub fn new(path: PathBuf, desktop: Arc<dyn Desktop>, grace: Duration) -> Arc<Self> {
        let stored = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Arc::new(Self {
            path,
            desktop,
            grace,
            inner: Mutex::new(Inner {
                stored,
                ..Inner::default()
            }),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, stored: &Stored) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec_pretty(stored)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        let temp = self.path.with_extension("json.tmp");
        std::fs::write(&temp, json)?;
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }

    pub fn enabled(&self) -> bool {
        self.lock().stored.enabled
    }

    pub fn set_enabled(&self, enabled: bool) -> Result<()> {
        let mut inner = self.lock();
        inner.stored.enabled = enabled;
        self.save(&inner.stored)
    }

    /// A one-time code for the QR on screen; a new one replaces the old.
    pub fn new_pairing_code(&self) -> Result<String> {
        let code = URL_SAFE_NO_PAD.encode(random::<16>()?);
        self.lock().pairing = Some((digest(&code), Instant::now() + PAIRING_TTL));
        Ok(code)
    }

    /// Trades the code for a device token. The code works once.
    pub fn pair(&self, code: &str, user_agent: &str) -> Result<Option<String>> {
        let mut inner = self.lock();
        let good = inner
            .pairing
            .as_ref()
            .is_some_and(|(hash, until)| *hash == digest(code) && Instant::now() < *until);
        if !good {
            return Ok(None);
        }
        inner.pairing = None;
        let token = URL_SAFE_NO_PAD.encode(random::<32>()?);
        let mut evicted = None;
        if inner.stored.devices.len() >= MAX_DEVICES {
            let oldest = inner.stored.devices[0].id.clone();
            evicted = Some(inner.forget(&oldest));
        }
        inner.stored.devices.push(Device {
            id: URL_SAFE_NO_PAD.encode(random::<9>()?),
            name: device_name(user_agent).into(),
            token_hash: digest(&token),
            last_seen: now(),
        });
        let saved = self.save(&inner.stored);
        let count = inner.clients.len();
        drop(inner);
        if let Some(held) = evicted {
            self.tell_forgotten(held, count);
        }
        saved?;
        Ok(Some(token))
    }

    /// The paired device holding `token`.
    pub fn device_of(&self, token: &str) -> Option<String> {
        let hash = digest(token);
        self.lock()
            .stored
            .devices
            .iter()
            .find(|d| d.token_hash == hash)
            .map(|d| d.id.clone())
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let inner = self.lock();
        inner
            .stored
            .devices
            .iter()
            .map(|d| DeviceInfo {
                id: d.id.clone(),
                name: d.name.clone(),
                last_seen: d.last_seen,
                connected: inner.clients.values().any(|c| c.device == d.id),
            })
            .collect()
    }

    pub fn output_name(&self) -> Option<String> {
        let inner = self.lock();
        inner.output.as_ref().and_then(|o| inner.name_of(&o.device))
    }

    /// Forgets a device: its token stops working and its connections close.
    pub fn revoke(&self, id: &str) -> Result<()> {
        // One lock, so the device cannot take the output again halfway through.
        let (held, count, saved) = {
            let mut inner = self.lock();
            let held = inner.forget(id);
            (held, inner.clients.len(), self.save(&inner.stored))
        };
        self.tell_forgotten(held, count);
        saved
    }

    fn tell_forgotten(&self, held_output: bool, count: usize) {
        if held_output {
            self.desktop.send(DeskEvent::Output {
                name: None,
                keep_playing: false,
            });
        }
        self.desktop.send(DeskEvent::Clients { count });
    }

    /// Closes every connection and forgets the code, when the server stops.
    pub fn disconnect_all(&self) {
        self.release(false);
        {
            let mut inner = self.lock();
            inner.clients.clear();
            inner.pairing = None;
        }
        self.desktop.send(DeskEvent::Clients { count: 0 });
    }

    /// A phone page opened its socket. Returns what to send it from now on.
    pub(crate) fn connect(&self, device: &str) -> Option<(u64, mpsc::Receiver<ToPhone>)> {
        let (tx, rx) = mpsc::channel(BACKLOG);
        let (id, count) = {
            let mut inner = self.lock();
            // Checked under the same lock as the insert, so a revoke cannot slip between.
            let known = inner.stored.devices.iter_mut().find(|d| d.id == device)?;
            known.last_seen = now();
            if let Err(e) = self.save(&inner.stored) {
                tracing::warn!("remote: could not save devices: {e}");
            }
            let client = Client {
                device: device.into(),
                tx,
            };
            if let Some(state) = inner.snapshot.clone() {
                send(&client, ToPhone::State { state });
            }
            let here = inner.output.as_ref().is_some_and(|o| o.device == device);
            let elsewhere = inner.output.is_some() && !here;
            send(&client, ToPhone::Output { here, elsewhere });
            if let Some(output) = inner.output.as_ref().filter(|_| here) {
                if let Some((load_id, _)) = output.load {
                    send(&client, load_message(load_id));
                    send(
                        &client,
                        ToPhone::Seek {
                            position: output.position,
                        },
                    );
                    if output.playing {
                        send(&client, ToPhone::Play);
                    }
                }
                if let Some((volume, muted)) = output.volume {
                    send(&client, ToPhone::Volume { volume, muted });
                }
                if let Some(speed) = output.speed {
                    send(&client, ToPhone::Speed { speed });
                }
            }
            inner.next_client += 1;
            let id = inner.next_client;
            inner.clients.insert(id, client);
            (id, inner.clients.len())
        };
        self.desktop.send(DeskEvent::Clients { count });
        Some((id, rx))
    }

    pub(crate) fn disconnect(self: &Arc<Self>, id: u64) {
        let (gone, count) = {
            let mut inner = self.lock();
            let client = inner.clients.remove(&id);
            let gone = client.map(|c| c.device).filter(|device| {
                inner.output.as_ref().is_some_and(|o| &o.device == device)
                    && !inner.clients.values().any(|c| &c.device == device)
            });
            if let Some(output) = inner.output.as_mut().filter(|_| gone.is_some()) {
                output.lost = Some(id);
            }
            (gone, inner.clients.len())
        };
        self.desktop.send(DeskEvent::Clients { count });
        if let Some(device) = gone {
            let hub = self.clone();
            tokio::spawn(async move {
                tokio::time::sleep(hub.grace).await;
                let still_gone = {
                    let inner = hub.lock();
                    // A later loss has a grace period of its own.
                    inner.output.as_ref().is_some_and(|o| o.lost == Some(id))
                        && !inner.clients.values().any(|c| c.device == device)
                };
                if still_gone {
                    hub.release(false);
                }
            });
        }
    }

    /// A message from the open socket `id`, belonging to `device`.
    pub(crate) fn receive(&self, id: u64, device: &str, message: FromPhone) {
        // A revoked socket may still have messages in flight.
        if !self.lock().clients.contains_key(&id) {
            return;
        }
        match message {
            FromPhone::Command { command } => self.desktop.send(DeskEvent::Command { command }),
            FromPhone::PlayHere => {
                let name = {
                    let mut inner = self.lock();
                    if inner.output.as_ref().is_some_and(|o| o.device == device) {
                        return;
                    }
                    inner.output = Some(Output {
                        device: device.into(),
                        load: None,
                        position: 0.0,
                        playing: false,
                        volume: None,
                        speed: None,
                        lost: None,
                        live: watch::channel(()).0,
                    });
                    inner.announce_output();
                    inner.name_of(device)
                };
                self.desktop.send(DeskEvent::Output {
                    name,
                    keep_playing: true,
                });
            }
            FromPhone::PlayThere => self.release(true),
            FromPhone::Audio {
                load_id,
                event,
                position,
                duration,
            } => {
                {
                    let mut inner = self.lock();
                    let Some(output) = inner.output.as_mut().filter(|o| o.device == device) else {
                        return;
                    };
                    if !matches!(&output.load, Some((id, _)) if *id == load_id) {
                        return;
                    }
                    if matches!(event, AudioEvent::Timeupdate | AudioEvent::Playing) {
                        output.position = position;
                    }
                }
                self.desktop.send(DeskEvent::Audio {
                    load_id,
                    event,
                    position,
                    duration,
                });
            }
        }
    }

    /// Takes the sound back from whichever phone has it.
    pub fn release(&self, keep_playing: bool) {
        {
            let mut inner = self.lock();
            let Some(output) = inner.output.take() else {
                return;
            };
            inner.to_device(&output.device, ToPhone::Pause);
            inner.announce_output();
        }
        self.desktop.send(DeskEvent::Output {
            name: None,
            keep_playing,
        });
    }

    pub fn publish(&self, state: Snapshot) {
        let mut inner = self.lock();
        for client in inner.clients.values() {
            send(
                client,
                ToPhone::State {
                    state: state.clone(),
                },
            );
        }
        inner.snapshot = Some(state);
    }

    pub fn audio(&self, message: DeskAudio) -> Result<()> {
        let mut inner = self.lock();
        let Some(output) = inner.output.as_mut() else {
            return Ok(());
        };
        let forward = match message {
            DeskAudio::Load { load_id, url } => {
                if !loadable(&url) {
                    return Err(AppError::new(Code::InvalidInput, "Not an audio stream"));
                }
                output.load = Some((load_id, url));
                output.position = 0.0;
                output.playing = false;
                load_message(load_id)
            }
            DeskAudio::Play => {
                output.playing = true;
                ToPhone::Play
            }
            DeskAudio::Pause => {
                output.playing = false;
                ToPhone::Pause
            }
            DeskAudio::Seek { position } => {
                output.position = position;
                ToPhone::Seek { position }
            }
            DeskAudio::Volume { volume, muted } => {
                output.volume = Some((volume, muted));
                ToPhone::Volume { volume, muted }
            }
            DeskAudio::Speed { speed } => {
                output.speed = Some(speed);
                ToPhone::Speed { speed }
            }
        };
        let device = output.device.clone();
        inner.to_device(&device, forward);
        Ok(())
    }

    /// A new upstream address for load `load_id`, when the old one expired.
    pub(crate) fn replace_url(&self, device: &str, load_id: u64, url: &str) {
        let mut inner = self.lock();
        let output = inner.output.as_mut().filter(|o| o.device == device);
        if let Some((id, old)) = output.and_then(|o| o.load.as_mut()) {
            if *id == load_id {
                *old = url.into();
            }
        }
    }

    /// The upstream address of load `load_id`, for the device that holds the output.
    pub(crate) fn stream_for(
        &self,
        device: &str,
        load_id: u64,
    ) -> Option<(String, watch::Receiver<()>)> {
        let inner = self.lock();
        let output = inner.output.as_ref().filter(|o| o.device == device)?;
        let (id, url) = output.load.as_ref()?;
        (*id == load_id).then(|| (url.clone(), output.live.subscribe()))
    }
}

fn load_message(load_id: u64) -> ToPhone {
    ToPhone::Load {
        load_id,
        url: format!("/stream/{load_id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_addresses_count_as_the_local_network() {
        for ip in [
            "192.168.1.4",
            "10.0.0.2",
            "172.16.5.5",
            "127.0.0.1",
            "169.254.3.3",
            "::1",
            "fd12::1",
            "fe80::1",
            "::ffff:192.168.1.4",
        ] {
            assert!(is_lan(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "8.8.8.8",
            "172.32.0.1",
            "100.64.0.1",
            "2001:db8::1",
            "::ffff:8.8.8.8",
        ] {
            assert!(!is_lan(ip.parse().unwrap()), "{ip}");
        }
    }

    #[derive(Default)]
    struct Told(Mutex<Vec<DeskEvent>>);

    impl Desktop for Told {
        fn send(&self, event: DeskEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    fn hub(dir: &tempfile::TempDir, grace: u64) -> (Arc<Hub>, Arc<Told>) {
        let told = Arc::new(Told::default());
        let path = dir.path().join("remote.json");
        let hub = Hub::new(path, told.clone(), Duration::from_millis(grace));
        (hub, told)
    }

    fn pair(hub: &Hub) -> String {
        let code = hub.new_pairing_code().unwrap();
        let token = hub.pair(&code, "iPhone").unwrap().unwrap();
        hub.device_of(&token).unwrap()
    }

    #[tokio::test]
    async fn each_time_the_output_phone_goes_it_gets_the_whole_grace() {
        let dir = tempfile::tempdir().unwrap();
        let (hub, _) = hub(&dir, 400);
        let device = pair(&hub);
        let wait = |ms| tokio::time::sleep(Duration::from_millis(ms));
        let (first, _rx) = hub.connect(&device).unwrap();
        hub.receive(first, &device, FromPhone::PlayHere);
        hub.disconnect(first);
        wait(250).await;
        let (second, _rx) = hub.connect(&device).unwrap();
        hub.disconnect(second);
        // Past the end of the first grace, within the second.
        wait(250).await;
        assert!(hub.output_name().is_some());
        wait(400).await;
        assert!(hub.output_name().is_none());
    }

    #[test]
    fn a_device_pushed_out_by_a_new_pairing_is_cut_off() {
        let dir = tempfile::tempdir().unwrap();
        let (hub, told) = hub(&dir, 50);
        let oldest = pair(&hub);
        let (id, mut rx) = hub.connect(&oldest).unwrap();
        hub.receive(id, &oldest, FromPhone::PlayHere);
        for _ in 0..MAX_DEVICES {
            pair(&hub);
        }
        while rx.try_recv().is_ok() {}
        assert_eq!(rx.try_recv(), Err(mpsc::error::TryRecvError::Disconnected));
        assert!(hub.output_name().is_none());
        assert!(told.0.lock().unwrap().contains(&DeskEvent::Output {
            name: None,
            keep_playing: false,
        }));
    }

    #[test]
    fn audio_is_only_proxied_from_youtube() {
        assert!(playable(
            "https://rr1---sn-a.googlevideo.com/videoplayback?x=1"
        ));
        assert!(!playable("http://rr1.googlevideo.com/videoplayback"));
        assert!(!playable("https://googlevideo.com.example.org/"));
        assert!(!playable("https://192.168.1.1/admin"));
    }
}
