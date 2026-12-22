//! The broker over MQTT. TLS to the public broker hides the traffic from the network; the
//! broker itself only ever sees what `crypto` sealed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use rumqttc::tokio_rustls::rustls::{self, ClientConfig, RootCertStore};
use rumqttc::{
    AsyncClient, Event, MqttOptions, Outgoing, Packet, Proxy, ProxyAuth, ProxyType, QoS,
    TlsConfiguration, Transport,
};
use tokio::sync::{mpsc, Mutex};
use tokio::task::JoinHandle;

use super::{Broker, Link, LinkEvent, MAX_PAYLOAD};
use crate::error::{AppError, Code, Result};

const RETRY: Duration = Duration::from_secs(3);
/// How long a goodbye may take to leave.
const CLOSE: Duration = Duration::from_secs(3);

pub struct Mqtt {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    /// Kumo's local relay, when the user chose a proxy: MQTT must not go around it.
    pub proxy: Option<(String, u16)>,
}

impl Mqtt {
    /// The public broker Jam uses, named in docs/adr/0006-jam-broker.md.
    pub fn public(proxy: Option<(String, u16)>) -> Self {
        Self {
            host: "broker.hivemq.com".into(),
            port: 8883,
            tls: true,
            proxy,
        }
    }

    fn options(&self) -> Result<MqttOptions> {
        let id = super::crypto::random_id()?;
        let mut options = MqttOptions::new(id, self.host.clone(), self.port);
        options
            .set_keep_alive(Duration::from_secs(30))
            .set_clean_session(true)
            .set_max_packet_size(MAX_PAYLOAD + 1024, MAX_PAYLOAD + 1024);
        if self.tls {
            options.set_transport(Transport::tls_with_config(tls()?));
        }
        if let Some((addr, port)) = &self.proxy {
            options.set_proxy(Proxy {
                ty: ProxyType::Http,
                auth: ProxyAuth::None,
                addr: addr.clone(),
                port: *port,
            });
        }
        Ok(options)
    }
}

/// The system's certificates and an explicit provider. rumqttc's default configuration
/// panics here: this build holds two providers, and a release build aborts on a panic.
fn tls() -> Result<TlsConfiguration> {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if roots.is_empty() {
        return Err(failed("No system certificates"));
    }
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(failed)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(TlsConfiguration::Rustls(Arc::new(config)))
}

struct MqttLink {
    client: AsyncClient,
    closing: Arc<AtomicBool>,
    task: Mutex<Option<JoinHandle<()>>>,
}

impl Drop for MqttLink {
    fn drop(&mut self) {
        if let Some(task) = self.task.get_mut().take() {
            task.abort();
        }
    }
}

fn failed(e: impl std::fmt::Display) -> AppError {
    AppError::new(Code::Network, e.to_string())
}

impl Broker for Mqtt {
    fn open(&self, topic: &str) -> Result<(Arc<dyn Link>, mpsc::Receiver<LinkEvent>)> {
        let (client, mut connection) = AsyncClient::new(self.options()?, 64);
        let (events, receiver) = mpsc::channel(64);
        let closing = Arc::new(AtomicBool::new(false));
        let (subscriber, stop, topic) = (client.clone(), closing.clone(), topic.to_string());
        // Polling is what moves messages, and what reconnects.
        let task = tokio::spawn(async move {
            let mut online = false;
            loop {
                // A full channel means the session is gone; never wait on it, or the
                // goodbye would be stuck behind it.
                match connection.poll().await {
                    Ok(Event::Incoming(Packet::ConnAck(_))) => {
                        if let Err(e) = subscriber.try_subscribe(&topic, QoS::AtLeastOnce) {
                            tracing::warn!("jam: subscribe: {e}");
                        }
                    }
                    // Only now is nothing sent to this room missed.
                    Ok(Event::Incoming(Packet::SubAck(_))) => {
                        online = true;
                        let _ = events.try_send(LinkEvent::Connected);
                    }
                    Ok(Event::Incoming(Packet::Publish(message))) => {
                        let _ = events.try_send(LinkEvent::Message(message.payload.to_vec()));
                    }
                    Ok(Event::Outgoing(Outgoing::Disconnect)) => break,
                    Ok(_) => {}
                    Err(e) => {
                        if stop.load(Ordering::SeqCst) {
                            break;
                        }
                        // Reported once, not at every retry.
                        if std::mem::take(&mut online) {
                            let _ = events.try_send(LinkEvent::Lost);
                        }
                        tracing::warn!("jam: {e}");
                        tokio::time::sleep(RETRY).await;
                    }
                }
            }
        });
        let link = MqttLink {
            client,
            closing,
            task: Mutex::new(Some(task)),
        };
        Ok((Arc::new(link), receiver))
    }
}

#[async_trait]
impl Link for MqttLink {
    async fn publish(&self, topic: &str, payload: Vec<u8>) -> Result<()> {
        // Never retained: nothing of a room stays on the broker.
        self.client
            .try_publish(topic, QoS::AtLeastOnce, false, payload)
            .map_err(failed)
    }

    async fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        let _ = self.client.try_disconnect();
        if let Some(mut task) = self.task.lock().await.take() {
            if tokio::time::timeout(CLOSE, &mut task).await.is_err() {
                task.abort();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Building the TLS settings must not panic for want of a crypto provider.
    #[test]
    fn the_public_broker_is_reached_over_tls_and_through_the_proxy() {
        let options = Mqtt::public(Some(("127.0.0.1".into(), 9)))
            .options()
            .unwrap();
        assert_eq!(options.broker_address(), ("broker.hivemq.com".into(), 8883));
        assert!(matches!(options.transport(), Transport::Tls(_)));
        assert!(options.proxy().is_some());
    }

    /// Leaves the machine: publishes one meaningless message to the public broker.
    #[tokio::test]
    #[ignore = "needs network access to the public broker"]
    async fn the_public_broker_answers() {
        let proxy = std::env::var("HTTPS_PROXY")
            .ok()
            .and_then(|a| url::Url::parse(&a).ok())
            .and_then(|u| Some((u.host_str()?.to_string(), u.port()?)));
        let topic = format!("k/{}", super::super::crypto::random_id().unwrap());
        let (link, mut events) = Mqtt::public(proxy).open(&topic).unwrap();
        let wait = Duration::from_secs(30);
        let first = tokio::time::timeout(wait, events.recv()).await;
        assert!(
            matches!(first, Ok(Some(LinkEvent::Connected))),
            "not connected"
        );
        link.publish(&topic, b"ping".to_vec()).await.unwrap();
        let echo = tokio::time::timeout(wait, events.recv()).await;
        assert!(matches!(echo, Ok(Some(LinkEvent::Message(_)))), "no echo");
        link.close().await;
    }

    /// Needs `mosquitto` on 127.0.0.1:18830. Goes there directly, then through Kumo's
    /// own proxy relay.
    #[tokio::test]
    #[ignore = "needs a local MQTT broker"]
    async fn a_message_travels_through_a_real_broker() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let relay = listener.local_addr().unwrap().port();
        let served = crate::proxy::Relay::new(crate::proxy::Upstream::Direct);
        tokio::spawn(async move { served.serve(listener).await });
        for proxy in [None, Some(("127.0.0.1".to_string(), relay))] {
            let broker = Mqtt {
                host: "127.0.0.1".into(),
                port: 18830,
                tls: false,
                proxy,
            };
            let (one, mut one_events) = broker.open("k/test").unwrap();
            let (two, mut two_events) = broker.open("k/other").unwrap();
            for events in [&mut one_events, &mut two_events] {
                assert!(matches!(events.recv().await, Some(LinkEvent::Connected)));
            }
            two.publish("k/test", b"sealed".to_vec()).await.unwrap();
            two.close().await;
            match one_events.recv().await {
                Some(LinkEvent::Message(payload)) => assert_eq!(payload, b"sealed"),
                _ => panic!("no message"),
            }
            one.close().await;
        }
    }
}
