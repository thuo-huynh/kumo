//! DLNA renderers and Sonos speakers: both take UPnP AVTransport and RenderingControl
//! calls over SOAP. They are asked how they are doing; nothing is subscribed to.

use std::net::IpAddr;
use std::time::Duration;

use async_trait::async_trait;
use roxmltree::{Document, Node};
use url::{Host, Url};

use super::discovery::{Address, Found};
use super::{Kind, Media, Renderer, State, Status};
use crate::error::{AppError, Code, Result};

const TRANSPORT: &str = "urn:schemas-upnp-org:service:AVTransport:1";
const RENDERING: &str = "urn:schemas-upnp-org:service:RenderingControl:1";
const TOPOLOGY: &str = "urn:schemas-upnp-org:service:ZoneGroupTopology:1";
/// Polls a device may sit stopped after being told to play.
const PATIENCE: u32 = 15;
/// A device that stops this close to the end has played the Track out.
const NEAR_END: f64 = 5.0;
const MAX_ANSWER: usize = 256 * 1024;

fn unreachable(message: impl Into<String>) -> AppError {
    AppError::new(Code::Network, message)
}

fn refused(message: impl Into<String>) -> AppError {
    AppError::new(Code::Stream, message)
}

/// The address in a URL; names are not accepted.
pub fn ip_of(url: &Url) -> Option<IpAddr> {
    if url.scheme() != "http" {
        return None;
    }
    match url.host()? {
        Host::Ipv4(ip) => Some(ip.into()),
        Host::Ipv6(ip) => Some(ip.into()),
        Host::Domain(_) => None,
    }
}

/// Straight to the device: never through the user's proxy, never redirected.
fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))
}

async fn text(mut response: reqwest::Response) -> Result<String> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| unreachable(e.without_url().to_string()))?
    {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_ANSWER {
            return Err(unreachable("The device sent too much"));
        }
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

fn named<'a, 'i>(node: Node<'a, 'i>, name: &'a str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.descendants()
        .filter(move |n| n.tag_name().name() == name)
}

fn value(node: Node, name: &str) -> Option<String> {
    named(node, name)
        .next()
        .map(|n| n.text().unwrap_or_default().trim().to_string())
}

fn field(xml: &str, name: &str) -> Option<String> {
    let document = Document::parse(xml).ok()?;
    value(document.root(), name)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Description {
    pub name: String,
    pub udn: String,
    pub sonos: bool,
    pub transport: Url,
    pub rendering: Option<Url>,
    pub topology: Option<Url>,
}

/// Reads a device description. Control addresses must stay on the device.
pub fn parse_description(xml: &str, location: &Url) -> Option<Description> {
    let document = Document::parse(xml).ok()?;
    let root = document.root();
    let control = |kind: &str| {
        let service = named(root, "service").find(|s| {
            // Any version of the service will take version 1 calls.
            value(*s, "serviceType").is_some_and(|t| t.starts_with(kind.trim_end_matches('1')))
        })?;
        let url = location.join(&value(service, "controlURL")?).ok()?;
        (ip_of(&url) == ip_of(location)).then_some(url)
    };
    Some(Description {
        name: value(root, "friendlyName")?,
        udn: value(root, "UDN")?,
        sonos: value(root, "manufacturer").is_some_and(|m| m.contains("Sonos")),
        transport: control(TRANSPORT)?,
        rendering: control(RENDERING),
        topology: control(TOPOLOGY),
    })
}

async fn describe(http: &reqwest::Client, location: &Url) -> Result<Description> {
    let response = http
        .get(location.clone())
        .send()
        .await
        .map_err(|e| unreachable(e.without_url().to_string()))?;
    parse_description(&text(response).await?, location)
        .ok_or_else(|| refused("Not a device Kumo can play on"))
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

async fn soap(
    http: &reqwest::Client,
    url: &Url,
    service: &str,
    action: &str,
    arguments: &[(&str, &str)],
) -> Result<String> {
    let arguments: String = arguments
        .iter()
        .map(|(name, value)| format!("<{name}>{}</{name}>", escape(value)))
        .collect();
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>\
         <u:{action} xmlns:u=\"{service}\">{arguments}</u:{action}></s:Body></s:Envelope>"
    );
    let response = http
        .post(url.clone())
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPACTION", format!("\"{service}#{action}\""))
        .body(body)
        .send()
        .await
        .map_err(|e| unreachable(e.without_url().to_string()))?;
    let ok = response.status().is_success();
    let answer = text(response).await?;
    if ok {
        return Ok(answer);
    }
    let code = field(&answer, "errorCode").unwrap_or_default();
    Err(refused(format!("The device refused {action} {code}")))
}

/// Sonos speakers in a group are one to play on, led by its coordinator.
pub fn zone_groups(state: &str) -> Vec<(String, String, Url)> {
    let Ok(document) = Document::parse(state) else {
        return Vec::new();
    };
    named(document.root(), "ZoneGroup")
        .filter_map(|group| {
            let coordinator = group.attribute("Coordinator")?;
            let visible: Vec<_> = named(group, "ZoneGroupMember")
                .filter(|m| m.attribute("Invisible") != Some("1"))
                .collect();
            let leader = visible
                .iter()
                .find(|m| m.attribute("UUID") == Some(coordinator))?;
            let location = Url::parse(leader.attribute("Location")?).ok()?;
            if !ip_of(&location).is_some_and(crate::remote::is_lan) {
                return None;
            }
            let mut name = leader.attribute("ZoneName")?.to_string();
            if visible.len() > 1 {
                name = format!("{name} + {}", visible.len() - 1);
            }
            Some((coordinator.to_string(), name, location))
        })
        .collect()
}

/// What can be played on among the descriptions a search found.
pub async fn devices(locations: Vec<Url>) -> Result<Vec<Found>> {
    let http = client()?;
    let described =
        futures_util::future::join_all(locations.iter().map(|l| describe(&http, l))).await;
    let mut found = Vec::new();
    let mut topology = None;
    for (location, description) in locations.iter().zip(described) {
        let Ok(device) = description else {
            continue;
        };
        if device.sonos {
            topology = topology.or(device.topology);
            continue;
        }
        found.push(Found {
            id: format!("dlna:{}", device.udn),
            name: device.name,
            kind: Kind::Dlna,
            address: Address::Upnp(location.clone()),
        });
    }
    // Any one Sonos speaker knows all of them.
    if let Some(url) = topology {
        let state = match soap(&http, &url, TOPOLOGY, "GetZoneGroupState", &[]).await {
            Ok(answer) => field(&answer, "ZoneGroupState").unwrap_or_default(),
            // The DLNA renderers are still worth showing.
            Err(e) => {
                tracing::warn!("cast discovery: {e}");
                String::new()
            }
        };
        found.extend(
            zone_groups(&state)
                .into_iter()
                .map(|(id, name, location)| Found {
                    id: format!("sonos:{id}"),
                    name,
                    kind: Kind::Sonos,
                    address: Address::Upnp(location),
                }),
        );
    }
    Ok(found)
}

/// `0:03:05` -> 185.
fn seconds(time: &str) -> Option<f64> {
    let mut total = 0.0;
    let mut parts = 0;
    for part in time.split(':') {
        total = total * 60.0 + part.parse::<f64>().ok()?;
        parts += 1;
    }
    (parts == 3).then_some(total)
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The DIDL-Lite a renderer shows, and without which Sonos refuses the address.
fn metadata(media: &Media) -> String {
    let track = &media.track;
    let artist = escape(&track.artists.join(", "));
    let art = track
        .cover
        .as_ref()
        .map(|url| format!("<upnp:albumArtURI>{}</upnp:albumArtURI>", escape(url)))
        .unwrap_or_default();
    format!(
        "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
         xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\">\
         <item id=\"0\" parentID=\"-1\" restricted=\"1\"><dc:title>{title}</dc:title>\
         <dc:creator>{artist}</dc:creator><upnp:artist>{artist}</upnp:artist>{art}\
         <upnp:class>object.item.audioItem.musicTrack</upnp:class>\
         <res protocolInfo=\"http-get:*:{mime}:*\" duration=\"{duration}\">{url}</res>\
         </item></DIDL-Lite>",
        title = escape(&track.title),
        mime = escape(&media.content_type),
        duration = clock(track.duration_sec),
        url = escape(&media.url),
    )
}

pub struct Upnp {
    http: reqwest::Client,
    transport: Url,
    rendering: Option<Url>,
    /// The last part of the address loaded; empty before the first load.
    loaded: String,
    want_play: bool,
    /// It has played or paused this load.
    started: bool,
    /// A position to go to once the device can.
    seek_to: Option<f64>,
    stalled: u32,
    status: Status,
}

impl Upnp {
    pub async fn open(location: &Url) -> Result<Self> {
        if !ip_of(location).is_some_and(crate::remote::is_lan) {
            return Err(unreachable("Not a device on this network"));
        }
        let http = client()?;
        let device = describe(&http, location).await?;
        let mut upnp = Self {
            http,
            transport: device.transport,
            rendering: device.rendering,
            loaded: String::new(),
            want_play: false,
            started: false,
            seek_to: None,
            stalled: 0,
            status: Status::default(),
        };
        // Fails now rather than on the first Track.
        upnp.call("GetTransportInfo", &[]).await?;
        Ok(upnp)
    }

    async fn call(&mut self, action: &str, extra: &[(&str, &str)]) -> Result<String> {
        let mut arguments = vec![("InstanceID", "0")];
        arguments.extend_from_slice(extra);
        soap(&self.http, &self.transport, TRANSPORT, action, &arguments).await
    }

    async fn render(&self, action: &str, extra: &[(&str, &str)]) -> Result<Option<String>> {
        let Some(url) = &self.rendering else {
            return Ok(None);
        };
        let mut arguments = vec![("InstanceID", "0"), ("Channel", "Master")];
        arguments.extend_from_slice(extra);
        soap(&self.http, url, RENDERING, action, &arguments)
            .await
            .map(Some)
    }

    /// A call a device may refuse while it is between states; `poll` makes up for it.
    async fn try_call(&mut self, action: &str, extra: &[(&str, &str)]) -> Result<bool> {
        match self.call(action, extra).await {
            Ok(_) => Ok(true),
            Err(e) if e.code == Code::Network => Err(e),
            Err(e) => {
                tracing::debug!("cast: {e}");
                Ok(false)
            }
        }
    }

    async fn go_to(&mut self, position: f64) -> Result<bool> {
        let target = clock(position);
        self.try_call("Seek", &[("Unit", "REL_TIME"), ("Target", &target)])
            .await
    }
}

#[async_trait]
impl Renderer for Upnp {
    fn needs_aac(&self) -> bool {
        true
    }

    async fn current_volume(&mut self) -> Result<f64> {
        let answer = self
            .render("GetVolume", &[])
            .await?
            .ok_or_else(|| refused("No volume control"))?;
        field(&answer, "CurrentVolume")
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| (v / 100.0).clamp(0.0, 1.0))
            .ok_or_else(|| refused("No volume control"))
    }

    async fn load(&mut self, media: &Media, at: f64, autoplay: bool) -> Result<()> {
        // Some renderers take a new address only when stopped.
        self.try_call("Stop", &[]).await?;
        let metadata = metadata(media);
        self.call(
            "SetAVTransportURI",
            &[
                ("CurrentURI", &media.url),
                ("CurrentURIMetaData", &metadata),
            ],
        )
        .await?;
        self.loaded = media.url.rsplit('/').next().unwrap_or_default().into();
        self.want_play = autoplay;
        self.started = false;
        self.seek_to = (at > 0.0).then_some(at);
        self.stalled = 0;
        self.status = Status {
            state: State::Buffering,
            position: at,
            duration: media.track.duration_sec,
        };
        if autoplay {
            self.call("Play", &[("Speed", "1")]).await?;
        }
        Ok(())
    }

    async fn play(&mut self) -> Result<()> {
        self.want_play = true;
        self.stalled = 0;
        self.try_call("Play", &[("Speed", "1")]).await?;
        Ok(())
    }

    async fn pause(&mut self) -> Result<()> {
        self.want_play = false;
        self.try_call("Pause", &[]).await?;
        Ok(())
    }

    async fn seek(&mut self, position: f64) -> Result<()> {
        self.status.position = position;
        self.seek_to = (!self.started || !self.go_to(position).await?).then_some(position);
        Ok(())
    }

    async fn set_volume(&mut self, volume: f64, muted: bool) -> Result<()> {
        let level = ((volume.clamp(0.0, 1.0) * 100.0).round() as u32).to_string();
        self.render("SetVolume", &[("DesiredVolume", &level)])
            .await?;
        self.render("SetMute", &[("DesiredMute", if muted { "1" } else { "0" })])
            .await?;
        Ok(())
    }

    async fn poll(&mut self) -> Result<Status> {
        let info = self.call("GetTransportInfo", &[]).await?;
        if self.loaded.is_empty() || self.status.state == State::Gone {
            return Ok(self.status);
        }
        let state = field(&info, "CurrentTransportState").unwrap_or_default();
        let position = self.call("GetPositionInfo", &[]).await?;
        let uri = field(&position, "TrackURI").unwrap_or_default();
        if !uri.is_empty() && !uri.contains(&self.loaded) {
            self.status.state = State::Gone;
            return Ok(self.status);
        }
        if let Some(duration) = field(&position, "TrackDuration")
            .and_then(|d| seconds(&d))
            .filter(|d| *d > 0.0)
        {
            self.status.duration = duration;
        }
        let reported = field(&position, "RelTime").and_then(|t| seconds(&t));
        self.status.state = match state.as_str() {
            "PLAYING" | "PAUSED_PLAYBACK" => {
                self.started = true;
                let playing = state == "PLAYING";
                if let Some(target) = self.seek_to {
                    if self.go_to(target).await? {
                        self.seek_to = None;
                    }
                    State::Buffering
                } else {
                    if let Some(position) = reported {
                        self.status.position = position;
                    }
                    if playing && !self.want_play {
                        self.try_call("Pause", &[]).await?;
                        State::Paused
                    } else if playing {
                        State::Playing
                    } else {
                        State::Paused
                    }
                }
            }
            "STOPPED" | "NO_MEDIA_PRESENT" => {
                let Status {
                    position, duration, ..
                } = self.status;
                if !self.started {
                    if !self.want_play {
                        State::Paused
                    } else {
                        self.stalled += 1;
                        if self.stalled > PATIENCE {
                            State::Failed
                        } else {
                            State::Buffering
                        }
                    }
                } else if duration > 0.0 && position >= duration - NEAR_END {
                    State::Finished
                } else {
                    // Stopped there, by a person or another controller.
                    State::Gone
                }
            }
            _ => State::Buffering,
        };
        Ok(self.status)
    }

    async fn close(&mut self) {
        if self.status.state != State::Gone && !self.loaded.is_empty() {
            let _ = self.call("Stop", &[]).await;
        }
    }
}

#[cfg(test)]
mod tests;
