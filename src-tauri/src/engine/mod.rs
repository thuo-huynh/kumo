//! The native audio engine (ADR-0006): the second implementation of the frontend's
//! `AudioEngine`. The Player stays the only owner of the Queue.

pub mod analysis;
mod automix;
pub mod core;
mod deck;
mod decode;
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
mod stream;
mod stretch;
