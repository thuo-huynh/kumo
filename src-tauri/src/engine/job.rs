//! A second pass over a stream that is in RAM anyway, on a thread that gives way:
//! it analyses the Track while another decode plays it.

use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use super::analysis::{Analysis, Analyzer};
use super::decode::Decode;
use super::media::{Cancel, Media};
use crate::error::{AppError, Code, Result};

/// Packets between two short sleeps, so the thread never holds a core.
const BURST: usize = 64;
const BREATH: Duration = Duration::from_millis(1);

pub struct Job {
    result: Receiver<Option<Analysis>>,
    cancel: Cancel,
}

/// Puts this thread behind the ones that make sound and draw the window.
pub fn give_way() {
    #[cfg(windows)]
    // SAFETY: the pseudo handle of the calling thread is always valid.
    unsafe {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

/// The whole stream, unless `cancel` stops it first.
pub fn analyse(media: &Media, cancel: &Cancel) -> Result<Analysis> {
    let mut decode = Decode::open(media, cancel, 0.0)?;
    let mut analyzer = Analyzer::new(decode.rate);
    let mut packets = 0;
    while let Some(block) = decode.next_block()? {
        analyzer.push(block);
        packets += 1;
        if packets % BURST == 0 {
            std::thread::sleep(BREATH);
        }
        if cancel.is_cancelled() {
            return Err(AppError::new(Code::Internal, "Analysis stopped"));
        }
    }
    Ok(analyzer.finish())
}

impl Job {
    pub fn start(media: Arc<Media>) -> Self {
        let (sender, result) = sync_channel(1);
        // Quiet: it takes what is downloaded and never moves the download about.
        let cancel = Cancel::quiet();
        let cancelled = cancel.clone();
        std::thread::spawn(move || {
            give_way();
            let _ = sender.send(analyse(&media, &cancelled).ok());
        });
        Self { result, cancel }
    }

    /// The outer `None` while it is still at work.
    pub fn poll(&self) -> Option<Option<Analysis>> {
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
