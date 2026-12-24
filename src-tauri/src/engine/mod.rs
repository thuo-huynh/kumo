//! The native audio engine (ADR-0006): the second implementation of the frontend's
//! `AudioEngine`. The Player stays the only owner of the Queue.

pub mod analysis;
mod automix;
pub mod biquad;
pub mod core;
pub mod correction;
pub mod crossfeed;
pub(crate) mod deck;
pub(crate) mod decode;
pub mod encode;
pub mod eq;
pub mod gain;
pub mod http;
pub mod ipc;
pub mod job;
mod limiter;
pub mod loudness;
pub mod media;
pub mod runtime;
pub mod sink;
pub mod sound;
pub mod spectrum;
mod stream;
mod stretch;
mod voice;
