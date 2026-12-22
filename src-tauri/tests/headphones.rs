//! Headphone profiles read from text, and crossfeed: what they do to the frames.

use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use kumo_lib::engine::core::Processor;
use kumo_lib::engine::correction::{Correction, Selected};
use kumo_lib::engine::crossfeed::Crossfeed;
use kumo_lib::error::Code;
use kumo_lib::profile::{self, Kind};

const PARAMETRIC: &str = include_str!("fixtures/headphones/ParametricEQ.txt");
const GRAPHIC: &str = include_str!("fixtures/headphones/GraphicEQ.txt");
const APO: &str = include_str!("fixtures/headphones/config.txt");
const RATE: u32 = 48_000;

#[test]
fn reads_parametric_graphic_and_equalizer_apo_files() {
    let p = profile::parse(PARAMETRIC).unwrap();
    assert_eq!((p.preamp_db, p.filters.len()), (-6.4, 4));
    assert_eq!(p.filters[0].kind, Kind::LowShelf);
    assert_eq!((p.filters[1].hz, p.filters[1].gain_db), (2000.0, -4.0));

    let g = profile::parse(GRAPHIC).unwrap();
    assert!(g.curve.len() > 100 && g.filters.is_empty());

    let a = profile::parse(APO).unwrap();
    assert_eq!(a.preamp_db, -3.0);
    let kinds: Vec<Kind> = a.filters.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, [Kind::Peak, Kind::LowShelf, Kind::HighPass]);
    // One octave.
    assert!((a.filters[0].q - 2f64.sqrt()).abs() < 1e-9);
}

#[test]
fn a_broken_file_says_which_line() {
    for (text, line) in [
        (
            "Preamp: -6 dB\nFilter 1: ON PK Fc abc Hz Gain 1 dB Q 1",
            "Line 2",
        ),
        ("Filter: ON PK Fc 100 Hz Gain 99 dB Q 1", "Line 1"),
        ("GraphicEQ: 100 1; 50 2", "Line 1"),
        ("Preamp: -1 dB\nConvolution: room.wav", "Line 2"),
        ("Channel: L", "Line 1"),
        ("<html>", "Line 1"),
        ("# nothing here\n", "No preamp or filter"),
    ] {
        let error = profile::parse(text).unwrap_err();
        assert_eq!(error.code, Code::InvalidInput);
        assert!(error.message.contains(line), "{text}: {}", error.message);
    }
    assert!(profile::parse(&"#\n".repeat(40_000)).is_err());
}

/// The level change of a tone at `hz` in each channel, after things have settled.
fn gain_db(processor: &mut dyn Processor, hz: f64, amplitude: [f32; 2]) -> [f64; 2] {
    let mut frames: Vec<f32> = (0..RATE as usize)
        .flat_map(|i| {
            let s = (2.0 * PI * hz * i as f64 / f64::from(RATE)).sin() as f32 * 0.25;
            [s * amplitude[0], s * amplitude[1]]
        })
        .collect();
    for block in frames.chunks_mut(1024) {
        processor.process(block);
    }
    let settled = &frames[frames.len() / 2..];
    [0, 1].map(|channel| {
        let power: f64 = settled
            .iter()
            .skip(channel)
            .step_by(2)
            .map(|&s| f64::from(s).powi(2))
            .sum::<f64>()
            / (settled.len() / 2) as f64;
        10.0 * (power / (0.25f64.powi(2) / 2.0)).log10()
    })
}

fn corrected(text: &str, hz: f64) -> f64 {
    let selected: Selected = Arc::new(Mutex::new(Some(Arc::new(profile::parse(text).unwrap()))));
    gain_db(&mut Correction::new(selected), hz, [1.0, 1.0])[0]
}

#[test]
fn the_correction_follows_the_profile() {
    // Preamp and the shelf at the bottom, preamp and the dip at 2 kHz.
    assert!((corrected(PARAMETRIC, 30.0) - -0.4).abs() < 0.5);
    assert!((corrected(PARAMETRIC, 2000.0) - -10.4).abs() < 0.7);
    // The graphic curve: -6 dB overall, +4 below, -5 at 3 kHz.
    for (hz, db) in [
        (40.0, -2.0),
        (500.0, -6.0),
        (3000.0, -11.0),
        (12_000.0, -6.0),
    ] {
        let got = corrected(GRAPHIC, hz);
        assert!((got - db).abs() < 1.0, "{hz} Hz: {got}");
    }
}

#[test]
fn without_a_profile_nothing_changes_and_a_new_one_fades_in() {
    let selected: Selected = Default::default();
    let mut correction = Correction::new(selected.clone());
    let mut frames = vec![0.5f32; 4096];
    correction.process(&mut frames);
    assert!(frames.iter().all(|&s| s == 0.5));
    *selected.lock().unwrap() = Some(Arc::new(profile::parse("Preamp: -20 dB").unwrap()));
    correction.process(&mut frames);
    assert!((frames[4094] - 0.05).abs() < 1e-4);
    assert!(frames
        .chunks(2)
        .collect::<Vec<_>>()
        .windows(2)
        .all(|w| (w[1][0] - w[0][0]).abs() < 0.002));
}

#[test]
fn crossfeed_moves_some_low_end_across_and_leaves_the_centre_alone() {
    let enabled = Arc::new(AtomicBool::new(true));
    let mut crossfeed = Crossfeed::new(enabled.clone());
    // Hard left: the right ear hears the bass, hardly the treble.
    let [left, right] = gain_db(&mut crossfeed, 100.0, [1.0, 0.0]);
    assert!(
        left > -4.0 && left < -1.0 && right > -13.0,
        "{left} {right}"
    );
    assert!(gain_db(&mut crossfeed, 8000.0, [1.0, 0.0])[1] < -25.0);
    let [left, right] = gain_db(&mut crossfeed, 100.0, [1.0, 1.0]);
    assert!(left.abs() < 0.01 && right.abs() < 0.01);
    enabled.store(false, Ordering::Relaxed);
    assert!(gain_db(&mut crossfeed, 100.0, [1.0, 0.0])[1] < -80.0);
}
