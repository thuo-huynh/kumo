//! Fits the lyrics of the Track being played to its own recording (ADR-0031).

use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::engine::decode::Decode;
use crate::engine::job::give_way;
use crate::engine::media::{Cancel, Limits, Media};
use crate::error::{AppError, Code, Result};
use crate::fit::{fit, Printer, Prints};
use crate::import::Songs;
use crate::lyrics::{self, named, parse_lrc};
use crate::model::Track;
use crate::origin::Origin;
use crate::titles::{another_version, same_artist};
use crate::{files, playback, AppState};

/// The song has to be the recording that its lyrics were timed on.
const APART_SEC: f64 = 2.0;
/// Packets between two short sleeps, as when analysing.
const BURST: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// The lyrics now have times.
    Fitted,
    /// They stay without, for good.
    Unsure,
    /// Kumo cannot hear this Track: the WebView plays it and keeps no copy.
    Unheard,
}

/// The video whose lyrics are being fitted, and what stops it.
#[derive(Default)]
pub struct Fitting(Mutex<Option<(String, Vec<Cancel>)>>);

impl Fitting {
    fn start(&self, video_id: &str, stops: Vec<Cancel>) {
        let mut current = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let old = current.replace((video_id.to_string(), stops));
        old.iter()
            .for_each(|(_, stops)| stops.iter().for_each(Cancel::cancel));
    }

    /// The next one may have started already, and goes on.
    fn stop(&self, video_id: &str) {
        let mut current = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, stops)) = current.take_if(|(id, _)| id == video_id) {
            stops.iter().for_each(Cancel::cancel);
        }
    }
}

/// The Catalog's own recording of the song in `track`, as long as `seconds`.
pub async fn song_of(songs: &dyn Songs, track: &Track, seconds: f64) -> Result<Option<Track>> {
    let name = named(&track.title, &track.artists);
    let artist = track.artists.first().map_or("", String::as_str);
    let apart = |t: &Track| (f64::from(t.duration_sec) - seconds).abs();
    let found = songs.songs(format!("{artist} {name}").trim()).await?;
    Ok(found
        .into_iter()
        .filter(|t| t.video_id != track.video_id && apart(t) <= APART_SEC)
        .filter(|t| named(&t.title, &track.artists) == name)
        .filter(|t| t.artists.iter().any(|a| same_artist(&track.artists, a)))
        .filter(|t| !another_version(&t.title, &track.title))
        .min_by(|a, b| apart(a).total_cmp(&apart(b))))
}

/// The whole stream as prints, on a thread that gives way.
pub fn prints(media: &Media, cancel: &Cancel) -> Result<Prints> {
    let mut decode = Decode::open(media, cancel, 0.0)?;
    let mut printer = Printer::new(decode.rate);
    let mut packets = 0;
    while let Some(block) = decode.next_block()? {
        printer.push(block);
        packets += 1;
        if packets % BURST == 0 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        if cancel.is_cancelled() {
            return Err(AppError::new(Code::Internal, "Fitting stopped"));
        }
    }
    Ok(printer.finish())
}

fn run(app: &AppHandle, track: &Track, quiet: &Cancel, cancel: &Cancel) -> Result<Outcome> {
    let state = app.state::<AppState>();
    let id = track.video_id.as_str();
    let Some(take) = lyrics::unfitted(&state.library, id)? else {
        return Ok(Outcome::Unsure);
    };
    let network = Arc::new(crate::engine::ipc::network(app)?);
    let open = |url| Media::open(network.clone(), url, Limits::default());

    // Its own audio is never fetched for this: it is on disk, being kept, or being played.
    let source = state.library.source_of(id)?;
    let (video, reads) = if playback::open(app, id)?.is_some() {
        (Arc::new(open(files::url(id))), cancel)
    } else {
        match crate::engine::ipc::heard(app, &source) {
            Some(media) => (media, quiet),
            None => return Ok(Outcome::Unheard),
        }
    };

    let track = &Track {
        title: take.title.clone().unwrap_or_else(|| track.title.clone()),
        ..track.clone()
    };
    let wait = tauri::async_runtime::block_on(song_of(&state.catalog, track, take.seconds))?;
    let Some(song) = wait.filter(|song| song.video_id != source) else {
        lyrics::fitted(&state.library, id, &take, None)?;
        return Ok(Outcome::Unsure);
    };
    let sung = state.library.source_of(&song.video_id)?;
    let url = if playback::on_disk(&state, &song.video_id, &sung)?.is_some() {
        files::url(&song.video_id)
    } else {
        tauri::async_runtime::block_on(state.streams.resolve(&sung, false))?.url
    };
    let song = prints(&open(url), cancel)?;
    let video = prints(&video, reads)?;
    let lines = parse_lrc(take.synced.as_deref().unwrap_or_default());
    let lines = fit(&lines, &song, &video);
    if cancel.is_cancelled() {
        return Err(AppError::new(Code::Internal, "Fitting stopped"));
    }
    let done = lyrics::fitted(&state.library, id, &take, lines.as_deref())?;
    Ok(if done {
        Outcome::Fitted
    } else {
        Outcome::Unsure
    })
}

/// Answers when it is done. A second call, or `lyrics_fit_stop`, ends the first.
#[tauri::command]
pub async fn lyrics_fit(
    app: AppHandle,
    fitting: State<'_, Fitting>,
    track: Track,
) -> Result<Outcome> {
    let mine = matches!(Origin::of(&track.video_id), Origin::Youtube | Origin::Local);
    if !mine || app.state::<AppState>().settings.get().lyrics_fit_off {
        return Ok(Outcome::Unsure);
    }
    let (quiet, cancel) = (Cancel::quiet(), Cancel::default());
    fitting.start(&track.video_id, vec![quiet.clone(), cancel.clone()]);
    let (send, receive) = tokio::sync::oneshot::channel();
    // A thread of its own, as its priority stays lowered.
    std::thread::spawn(move || {
        give_way();
        let _ = send.send(run(&app, &track, &quiet, &cancel));
    });
    receive
        .await
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?
}

#[tauri::command]
pub fn lyrics_fit_stop(fitting: State<Fitting>, video_id: String) {
    fitting.stop(&video_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;

    struct Catalog(Vec<Track>);

    #[async_trait]
    impl Songs for Catalog {
        async fn songs(&self, query: &str) -> Result<Vec<Track>> {
            assert_eq!(query, "Jack - J97 tam thái tử");
            Ok(self.0.clone())
        }
        async fn by_id(&self, _: &str) -> Result<Track> {
            unreachable!()
        }
    }

    fn track(id: &str, title: &str, artist: &str, seconds: u32) -> Track {
        Track {
            title: title.into(),
            duration_sec: seconds,
            ..crate::history::tests::track(id, artist)
        }
    }

    #[tokio::test]
    async fn the_song_is_the_recording_that_was_timed() {
        let video = track("mv", "JACK - J97 | TAM THÁI TỬ", "Jack - J97", 298);
        let all = vec![
            track("live", "Tam Thái Tử (Live)", "Jack - J97", 227),
            track("cover", "Tam Thái Tử", "Somebody", 227),
            track("long", "Tam Thái Tử", "Jack - J97", 240),
            track("near", "Tam Thái Tử", "Jack - J97", 229),
            track("song", "TAM THÁI TỬ", "J97", 227),
            track("other", "Anh Yêu Em", "Jack - J97", 227),
        ];
        let id = |t: Option<Track>| t.map(|t| t.video_id);
        let found = song_of(&Catalog(all.clone()), &video, 227.0).await.unwrap();
        assert_eq!(id(found).as_deref(), Some("song"));
        let found = song_of(&Catalog(all[..3].to_vec()), &video, 227.0).await;
        assert_eq!(id(found.unwrap()), None);
    }

    #[test]
    fn a_new_fitting_ends_the_one_before() {
        let fitting = Fitting::default();
        let first = Cancel::default();
        fitting.start("a", vec![first.clone()]);
        assert!(!first.is_cancelled());
        let second = Cancel::default();
        fitting.start("b", vec![second.clone()]);
        assert!(first.is_cancelled());
        fitting.stop("a");
        assert!(!second.is_cancelled());
        fitting.stop("b");
        assert!(second.is_cancelled());
    }
}
