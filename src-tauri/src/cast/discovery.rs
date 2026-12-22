//! Looks for devices when the user asks, and only then.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use mdns_sd::{ServiceDaemon, ServiceEvent};

use super::Kind;
use crate::error::{AppError, Code, Result};

/// How long devices get to answer.
pub const WAIT: Duration = Duration::from_secs(3);

/// How to reach a device that was found.
#[derive(Debug, Clone, PartialEq)]
pub enum Address {
    Chromecast(SocketAddr),
}

impl Address {
    pub fn ip(&self) -> IpAddr {
        match self {
            Address::Chromecast(address) => address.ip(),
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
