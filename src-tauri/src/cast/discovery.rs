//! Looks for devices when the user asks, and only then.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use mdns_sd::{ServiceDaemon, ServiceEvent};
use tokio::net::UdpSocket;
use url::Url;

use super::{upnp, Kind};
use crate::error::{AppError, Code, Result};

/// How long devices get to answer.
pub const WAIT: Duration = Duration::from_secs(3);

/// How to reach a device that was found.
#[derive(Debug, Clone, PartialEq)]
pub enum Address {
    Chromecast(SocketAddr),
    /// The device description of a DLNA renderer or a Sonos speaker.
    Upnp(Url),
}

impl Address {
    pub fn ip(&self) -> Option<IpAddr> {
        match self {
            Address::Chromecast(address) => Some(address.ip()),
            Address::Upnp(location) => upnp::ip_of(location),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub address: Address,
}

/// Cast devices, found by mDNS.
pub async fn chromecasts() -> Result<Vec<Found>> {
    let fail = |e: mdns_sd::Error| AppError::new(Code::Network, e.to_string());
    let daemon = ServiceDaemon::new().map_err(fail)?;
    let events = daemon.browse("_googlecast._tcp.local.").map_err(fail)?;
    let mut found: Vec<Found> = Vec::new();
    let until = tokio::time::Instant::now() + WAIT;
    while let Ok(Ok(event)) = tokio::time::timeout_at(until, events.recv_async()).await {
        let ServiceEvent::ServiceResolved(info) = event else {
            continue;
        };
        let Some(ip) = info
            .get_addresses_v4()
            .into_iter()
            .map(IpAddr::V4)
            .find(|ip| crate::remote::is_lan(*ip))
        else {
            continue;
        };
        let id = format!(
            "cast:{}",
            info.get_property_val_str("id").unwrap_or(&info.fullname)
        );
        if found.iter().all(|f| f.id != id) {
            found.push(Found {
                id,
                name: info
                    .get_property_val_str("fn")
                    .unwrap_or("Chromecast")
                    .to_string(),
                kind: Kind::Chromecast,
                address: Address::Chromecast(SocketAddr::new(ip, info.port)),
            });
        }
    }
    let _ = daemon.shutdown();
    Ok(found)
}

const SSDP: &str = "239.255.255.250:1900";
const TARGETS: [&str; 2] = [
    "urn:schemas-upnp-org:device:MediaRenderer:1",
    "urn:schemas-upnp-org:device:ZonePlayer:1",
];

/// The description a device that answered the search points to. It must be on the device
/// that answered, so nobody can send Kumo elsewhere.
fn location(answer: &str, from: IpAddr) -> Option<Url> {
    let value = answer.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("location")
            .then(|| value.trim())
    })?;
    let url = Url::parse(value).ok()?;
    (upnp::ip_of(&url) == Some(from) && crate::remote::is_lan(from)).then_some(url)
}

async fn search(local: IpAddr) -> std::io::Result<Vec<Url>> {
    // Bound to the LAN address, so the search leaves on that network.
    let socket = UdpSocket::bind((local, 0)).await?;
    for target in TARGETS {
        let search = format!(
            "M-SEARCH * HTTP/1.1\r\nHOST: {SSDP}\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {target}\r\n\r\n"
        );
        socket.send_to(search.as_bytes(), SSDP).await?;
    }
    let mut found = Vec::new();
    let mut buffer = [0; 2048];
    let until = tokio::time::Instant::now() + WAIT;
    while let Ok(received) = tokio::time::timeout_at(until, socket.recv_from(&mut buffer)).await {
        let (length, from) = received?;
        let answer = String::from_utf8_lossy(&buffer[..length]);
        if let Some(url) = location(&answer, from.ip()) {
            if !found.contains(&url) {
                found.push(url);
            }
        }
    }
    Ok(found)
}

/// DLNA renderers and Sonos speakers, found by SSDP.
pub async fn upnp(local: IpAddr) -> Result<Vec<Found>> {
    let locations = search(local)
        .await
        .map_err(|e| AppError::new(Code::Network, e.to_string()))?;
    upnp::devices(locations).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_answer_may_only_point_at_the_device_that_sent_it() {
        let answer =
            "HTTP/1.1 200 OK\r\nLocation: http://192.168.1.9:1400/xml/device_description.xml\r\n\r\n";
        let device: IpAddr = "192.168.1.9".parse().unwrap();
        assert_eq!(
            location(answer, device).unwrap().path(),
            "/xml/device_description.xml"
        );
        assert_eq!(location(answer, "192.168.1.8".parse().unwrap()), None);
        let outside = "LOCATION: http://8.8.8.8/d.xml\r\n";
        assert_eq!(location(outside, "8.8.8.8".parse().unwrap()), None);
        let name = "LOCATION: http://router.example/d.xml\r\n";
        assert_eq!(location(name, device), None);
    }
}
