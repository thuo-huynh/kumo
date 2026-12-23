//! The System Media Transport Controls: hardware media keys, the media flyout and the
//! lock screen. Buttons go back to the Player, which owns playback.

use std::cell::RefCell;

use tauri::{AppHandle, Emitter, Manager};
use windows::core::{Ref, HSTRING};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
    SystemMediaTransportControls, SystemMediaTransportControlsButton,
    SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::Storage::Streams::{
    DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

use crate::system_media::NowPlaying;

thread_local! {
    // Made and used on the thread that owns the window.
    static CONTROLS: RefCell<Option<SystemMediaTransportControls>> = const { RefCell::new(None) };
}

/// 100-nanosecond ticks.
fn span(seconds: f64) -> TimeSpan {
    TimeSpan {
        Duration: (seconds.max(0.0) * 1e7) as i64,
    }
}

fn create(app: &AppHandle, window: HWND) -> windows::core::Result<SystemMediaTransportControls> {
    let interop = windows::core::factory::<
        SystemMediaTransportControls,
        ISystemMediaTransportControlsInterop,
    >()?;
    let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(window)? };
    controls.SetIsPlayEnabled(true)?;
    controls.SetIsPauseEnabled(true)?;
    controls.SetIsNextEnabled(true)?;
    controls.SetIsPreviousEnabled(true)?;

    let buttons = app.clone();
    controls.ButtonPressed(&TypedEventHandler::new(
        move |_, args: Ref<SystemMediaTransportControlsButtonPressedEventArgs>| {
            let action = match args.ok()?.Button()? {
                SystemMediaTransportControlsButton::Play => "play",
                SystemMediaTransportControlsButton::Pause => "pause",
                SystemMediaTransportControlsButton::Next => "next",
                SystemMediaTransportControlsButton::Previous => "previous",
                _ => return Ok(()),
            };
            let _ = buttons.emit("player-action", action);
            Ok(())
        },
    ))?;
    let seeks = app.clone();
    controls.PlaybackPositionChangeRequested(&TypedEventHandler::new(
        move |_, args: Ref<PlaybackPositionChangeRequestedEventArgs>| {
            let wanted = args.ok()?.RequestedPlaybackPosition()?;
            let _ = seeks.emit("player-seek", wanted.Duration as f64 / 1e7);
            Ok(())
        },
    ))?;
    Ok(controls)
}

fn thumbnail(bytes: &[u8]) -> windows::core::Result<RandomAccessStreamReference> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    RandomAccessStreamReference::CreateFromStream(&stream)
}

fn show(
    controls: &SystemMediaTransportControls,
    now: Option<&NowPlaying>,
    cover: Option<&[u8]>,
) -> windows::core::Result<()> {
    let Some(now) = now else {
        return controls.SetIsEnabled(false);
    };
    controls.SetIsEnabled(true)?;
    controls.SetPlaybackStatus(if now.playing {
        MediaPlaybackStatus::Playing
    } else {
        MediaPlaybackStatus::Paused
    })?;
    controls.SetPlaybackRate(now.speed)?;
    let display = controls.DisplayUpdater()?;
    display.SetType(MediaPlaybackType::Music)?;
    let music = display.MusicProperties()?;
    music.SetTitle(&HSTRING::from(&now.title))?;
    music.SetArtist(&HSTRING::from(&now.artists))?;
    music.SetAlbumTitle(&HSTRING::from(&now.album))?;
    if let Some(Ok(cover)) = cover.map(thumbnail) {
        display.SetThumbnail(&cover)?;
    }
    display.Update()?;
    let timeline = SystemMediaTransportControlsTimelineProperties::new()?;
    timeline.SetStartTime(span(0.0))?;
    timeline.SetMinSeekTime(span(0.0))?;
    timeline.SetPosition(span(now.position.min(now.duration)))?;
    timeline.SetMaxSeekTime(span(now.duration))?;
    timeline.SetEndTime(span(now.duration))?;
    controls.UpdateTimelineProperties(&timeline)
}

pub fn update(app: &AppHandle, now: Option<NowPlaying>, cover: Option<Vec<u8>>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let result = CONTROLS.with_borrow_mut(|controls| {
            if controls.is_none() {
                // Nothing to remove before the first Track.
                if now.is_none() {
                    return Ok(());
                }
                let Some(window) = handle.get_webview_window("main") else {
                    return Ok(());
                };
                let Ok(hwnd) = window.hwnd() else {
                    return Ok(());
                };
                *controls = Some(create(&handle, HWND(hwnd.0 as _))?);
            }
            match controls {
                Some(controls) => show(controls, now.as_ref(), cover.as_deref()),
                None => Ok(()),
            }
        });
        if let Err(e) = result {
            tracing::warn!("media controls: {e}");
        }
    });
}
