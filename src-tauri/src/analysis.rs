//! Tempo, key and loudness of the audio of a video: kept in the database once measured,
//! and measured on request for Tracks not heard yet.

use std::sync::Arc;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::engine::analysis::Analysis;
use crate::engine::job;
use crate::engine::loudness::Loudness;
use crate::engine::media::{Cancel, Limits, Media, Network};
use crate::error::Result;
use crate::library::LibraryRepo;

/// Migration step "analysis". Not part of a backup: it can be measured again.
pub const SCHEMA: &str = "
    CREATE TABLE analysis (
        video_id TEXT PRIMARY KEY, bpm REAL, downbeat REAL, confidence REAL NOT NULL,
        key INTEGER, loudness REAL, peak REAL, end_sec REAL NOT NULL);";

/// What the frontend shows and sorts by.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackTone {
    pub video_id: String,
    pub bpm: Option<f64>,
    /// 0 to 11 are C to B major, 12 to 23 C to B minor.
    pub key: Option<u8>,
}

impl LibraryRepo {
    pub fn analysis(&self, video_id: &str) -> Result<Option<Analysis>> {
        let found = self
            .db()
            .query_row(
                "SELECT bpm, downbeat, confidence, key, loudness, peak, end_sec
                 FROM analysis WHERE video_id = ?1",
                [video_id],
                |r| {
                    let loudness: Option<f64> = r.get(4)?;
                    let peak: Option<f64> = r.get(5)?;
                    Ok(Analysis {
                        bpm: r.get(0)?,
                        downbeat: r.get(1)?,
                        confidence: r.get(2)?,
                        key: r.get(3)?,
                        loudness: loudness.zip(peak).map(|(integrated, peak)| Loudness {
                            integrated,
                            peak: peak as f32,
                        }),
                        end: r.get(6)?,
                    })
                },
            )
            .optional()?;
        Ok(found)
    }

    pub fn save_analysis(&self, video_id: &str, a: &Analysis) -> Result<()> {
        self.db().execute(
            "INSERT OR REPLACE INTO analysis VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                video_id,
                a.bpm,
                a.downbeat,
                a.confidence,
                a.key,
                a.loudness.map(|l| l.integrated),
                a.loudness.map(|l| f64::from(l.peak)),
                a.end
            ],
        )?;
        Ok(())
    }

    /// Those of `video_ids` already analysed, under the audio each one plays.
    pub fn tones(&self, video_ids: &[String]) -> Result<Vec<TrackTone>> {
        let mut found = Vec::new();
        for video_id in video_ids {
            if let Some(a) = self.analysis(&self.source_of(video_id)?)? {
                found.push(TrackTone {
                    video_id: video_id.clone(),
                    bpm: a.bpm,
                    key: a.key,
                });
            }
        }
        Ok(found)
    }
}

/// Analyses the videos not analysed yet, one at a time, until done or cancelled. One
/// that cannot be fetched or read is passed over. `progress` hears `(done, total)`.
pub fn run(
    library: &LibraryRepo,
    video_ids: &[String],
    network: Arc<dyn Network>,
    url_of: impl Fn(&str) -> Result<String>,
    cancel: &Cancel,
    progress: impl Fn(usize, usize),
) {
    for (done, video_id) in video_ids.iter().enumerate() {
        if cancel.is_cancelled() {
            return;
        }
        progress(done, video_ids.len());
        if cancel.is_cancelled() {
            break;
        }
        let analyse = || -> Result<()> {
            let source = library.source_of(video_id)?;
            if library.analysis(&source)?.is_some() {
                return Ok(());
            }
            let media = Media::open(network.clone(), url_of(&source)?, Limits::default());
            library.save_analysis(&source, &job::analyse(&media, cancel)?)
        };
        if let Err(e) = analyse() {
            tracing::warn!(video_id, "not analysed: {e:?}");
        }
    }
    progress(video_ids.len(), video_ids.len());
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::engine::media::{FetchError, Part};
    use crate::error::{AppError, Code};

    const BEAT: &[u8] = include_bytes!("../tests/fixtures/audio/beat128.webm");

    struct Files;

    impl Network for Files {
        fn fetch(&self, _: &str, start: u64, len: u64) -> std::result::Result<Part, FetchError> {
            let from = (start as usize).min(BEAT.len());
            let to = (from + len as usize).min(BEAT.len());
            Ok(Part {
                bytes: BEAT[from..to].to_vec(),
                total: BEAT.len() as u64,
            })
        }

        fn refresh(&self, _: &str) -> std::result::Result<String, AppError> {
            Err(AppError::new(Code::Stream, "no other URL"))
        }
    }

    #[test]
    fn a_batch_keeps_what_it_measures_passes_over_failures_and_stops() {
        let dir = tempfile::tempdir().unwrap();
        let library = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
        let ids: Vec<String> = ["beat", "gone", "later"].map(String::from).into();
        let asked = Mutex::new(Vec::new());
        let cancel = Cancel::default();
        let seen = Mutex::new(Vec::new());
        run(
            &library,
            &ids,
            Arc::new(Files),
            |id| {
                asked.lock().unwrap().push(id.to_string());
                if id == "gone" {
                    return Err(AppError::new(Code::Stream, "no"));
                }
                Ok(id.into())
            },
            &cancel,
            |done, total| {
                seen.lock().unwrap().push((done, total));
                // Stop before the third.
                if done == 2 {
                    cancel.cancel();
                }
            },
        );
        assert_eq!(*seen.lock().unwrap(), [(0, 3), (1, 3), (2, 3), (3, 3)]);
        let tones = library.tones(&ids).unwrap();
        assert_eq!(tones.len(), 1, "{tones:?}");
        assert!((tones[0].bpm.unwrap() - 128.0).abs() < 0.3, "{tones:?}");
        assert_eq!(tones[0].key, Some(21), "A minor");
        let kept = library.analysis("beat").unwrap().unwrap();
        assert!((kept.downbeat.unwrap() - 0.2).abs() < 0.03, "{kept:?}");
        assert!((kept.end - 34.0).abs() < 0.1 && kept.loudness.is_some());
    }
}
