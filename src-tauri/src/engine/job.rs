//! A second pass over a stream that is in RAM anyway, on a thread that gives way:
//! it measures the Track while another decode plays it.

use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use super::decode::Decode;
use super::loudness::{Loudness, Meter};
use super::media::{Cancel, Media};
use crate::error::Result;

/// Packets between two short sleeps, so the thread never holds a core.
const BURST: usize = 64;
const BREATH: Duration = Duration::from_millis(1);

pub struct Job {
    result: Receiver<Option<Loudness>>,
    cancel: Cancel,
}

/// `None` when nothing could be measured.
pub fn measure(media: &Media, cancel: &Cancel) -> Result<Option<Loudness>> {
    let mut decode = Decode::open(media, cancel, 0.0)?;
    let mut meter = Meter::new(decode.rate);
    let mut packets = 0;
    while let Some(block) = decode.next_block()? {
        meter.push(block);
        packets += 1;
        if packets % BURST == 0 {
            std::thread::sleep(BREATH);
        }
    }
    Ok(meter.loudness())
}

impl Job {
    pub fn start(media: Arc<Media>) -> Self {
        let (sender, result) = sync_channel(1);
        // Quiet: it takes what is downloaded and never moves the download about.
        let cancel = Cancel::quiet();
        let cancelled = cancel.clone();
        std::thread::spawn(move || {
            let measured = measure(&media, &cancelled).unwrap_or(None);
            let _ = sender.send(measured);
        });
        Self { result, cancel }
    }

    /// The outer `None` while it is still at work.
    pub fn poll(&self) -> Option<Option<Loudness>> {
        match self.result.try_recv() {
            Ok(found) => Some(found),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(None),
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
