//! The native audio engine (ADR-0006): the second implementation of the frontend's
//! `AudioEngine`. The Player stays the only owner of the Queue.

pub mod biquad;
pub mod core;
pub mod correction;
pub mod crossfeed;
mod deck;
mod decode;
pub mod encode;
pub mod gain;
pub mod http;
pub mod ipc;
pub mod media;
pub mod runtime;
pub mod sink;
pub mod spectrum;
