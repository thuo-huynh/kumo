//! IPC and the background sending for `scrobble.rs` and `lastfm.rs`.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, Code, Result};
use crate::history::Play;
use crate::lastfm::{self, LastFm};
use crate::library::LibraryRepo;
use crate::model::Track;
use crate::premium::commands::Dpapi;
use crate::scrobble::{self, Account, ListenBrainz, Name, Outcome, Service, Store};
use crate::AppState;

/// How often listens that are waiting are tried again.
const RETRY: Duration = Duration::from_secs(5 * 60);
const SERVICES: [Name; 2] = [Name::ListenBrainz, Name::LastFm];

pub struct Scrobbling {
    listenbrainz: Store<Account>,
    lastfm: Store<lastfm::Account>,
    client: reqwest::Client,
    /// A sign-in to Last.fm that waits for a yes in the browser.
    asked: Mutex<Option<(lastfm::Key, String)>>,
    /// One sending at a time, so no listen goes twice.
    sending: tokio::sync::Mutex<()>,
    refused: [AtomicBool; 2],
}

impl Scrobbling {
    pub fn new(dir: &Path, client: reqwest::Client) -> Self {
        Self {
            listenbrainz: Store::new(dir.join("listenbrainz.bin"), Box::new(Dpapi)),
            lastfm: Store::new(dir.join("lastfm.bin"), Box::new(Dpapi)),
            client,
            asked: Default::default(),
            sending: Default::default(),
            refused: Default::default(),
        }
    }

    /// The service with the user's account, if there is one.
    fn service(&self, name: Name) -> Option<Box<dyn Service>> {
        let client = self.client.clone();
        Some(match name {
            Name::ListenBrainz => Box::new(ListenBrainz {
                client,
                token: self.listenbrainz.load()?.token,
            }),
            Name::LastFm => Box::new(LastFm {
                client,
                account: self.lastfm.load()?,
            }),
        })
    }

    fn user_name(&self, name: Name) -> Option<String> {
        match name {
            Name::ListenBrainz => self.listenbrainz.load().map(|a| a.user_name),
            Name::LastFm => self.lastfm.load().map(|a| a.user_name),
        }
    }

    fn refused(&self, name: Name) -> &AtomicBool {
        &self.refused[name as usize]
    }

    /// Puts a listen in line for each account; says whether anything is new there.
    pub fn queue(&self, library: &LibraryRepo, play: &Play) -> Result<bool> {
        let mut new = false;
        for name in SERVICES {
            if self.user_name(name).is_some() {
                new |= library.queue_scrobble(name, play)?;
            }
        }
        Ok(new)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    user_name: Option<String>,
    waiting: u32,
    /// The token or key stopped working.
    refused: bool,
}

fn status(app: &AppHandle, name: Name) -> Result<Status> {
    let scrobbling = app.state::<Scrobbling>();
    Ok(Status {
        supported: scrobbling.listenbrainz.supported(),
        user_name: scrobbling.user_name(name),
        waiting: app.state::<AppState>().library.scrobbles_waiting(name)?,
        refused: scrobbling.refused(name).load(Ordering::Relaxed),
    })
}

/// Sends what waits, if there is an account to send it to.
pub async fn send_waiting(app: AppHandle) {
    let scrobbling = app.state::<Scrobbling>();
    let _one = scrobbling.sending.lock().await;
    let library = &app.state::<AppState>().library;
    for name in SERVICES {
        let Some(service) = scrobbling.service(name) else {
            continue;
        };
        match scrobble::flush(library, name, service.as_ref()).await {
            Ok(outcome) => scrobbling
                .refused(name)
                .store(outcome == Outcome::Unauthorized, Ordering::Relaxed),
            Err(e) => tracing::warn!("scrobbling: {e:?}"),
        }
    }
}

/// Tries now and then for as long as Kumo runs.
pub async fn keep_sending(app: AppHandle) {
    loop {
        send_waiting(app.clone()).await;
        tokio::time::sleep(RETRY).await;
    }
}

#[tauri::command]
pub fn scrobble_status(app: AppHandle, service: Name) -> Result<Status> {
    status(&app, service)
}

#[tauri::command]
pub async fn scrobble_sign_in(app: AppHandle, token: String) -> Result<Status> {
    let token = token.trim().to_string();
    if token.is_empty() || !token.chars().all(|c| c.is_ascii_graphic()) {
        return Err(AppError::new(Code::InvalidInput, "Not a user token"));
    }
    let scrobbling = app.state::<Scrobbling>();
    let service = ListenBrainz {
        client: scrobbling.client.clone(),
        token,
    };
    let user_name = service
        .validate()
        .await?
        .ok_or_else(|| AppError::new(Code::InvalidInput, "ListenBrainz refused this token"))?;
    let token = service.token;
    scrobbling
        .listenbrainz
        .save(&Account { token, user_name })?;
    signed_in(&app, Name::ListenBrainz)
}

fn signed_in(app: &AppHandle, name: Name) -> Result<Status> {
    app.state::<Scrobbling>()
        .refused(name)
        .store(false, Ordering::Relaxed);
    status(app, name)
}

/// Opens the page of Last.fm on which the user lets Kumo scrobble for them.
#[tauri::command]
pub async fn lastfm_start(app: AppHandle, key: String, secret: String) -> Result<()> {
    let scrobbling = app.state::<Scrobbling>();
    if !scrobbling.lastfm.supported() {
        return Err(AppError::new(Code::Internal, "Scrobbling needs Windows"));
    }
    let key = lastfm::Key::new(&key, &secret)
        .ok_or_else(|| AppError::new(Code::InvalidInput, "Not an API key and its secret"))?;
    let token = lastfm::token(&scrobbling.client, &key).await?;
    app.opener()
        .open_url(key.allow_address(&token), None::<&str>)
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
    *scrobbling
        .asked
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some((key, token));
    Ok(())
}

/// After the user said yes there.
#[tauri::command]
pub async fn lastfm_finish(app: AppHandle) -> Result<Status> {
    let scrobbling = app.state::<Scrobbling>();
    let asked = || {
        scrobbling
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    };
    let (key, token) = asked()
        .clone()
        .ok_or_else(|| AppError::new(Code::InvalidInput, "Nothing was started"))?;
    let account = lastfm::session(&scrobbling.client, &key, &token).await?;
    scrobbling.lastfm.save(&account)?;
    *asked() = None;
    signed_in(&app, Name::LastFm)
}

#[tauri::command]
pub fn scrobble_sign_out(app: AppHandle, service: Name) -> Result<Status> {
    let scrobbling = app.state::<Scrobbling>();
    match service {
        Name::ListenBrainz => scrobbling.listenbrainz.clear()?,
        Name::LastFm => scrobbling.lastfm.clear()?,
    }
    app.state::<AppState>().library.forget_scrobbles(service)?;
    status(&app, service)
}

#[tauri::command]
pub async fn scrobble_now_playing(
    app: AppHandle,
    state: State<'_, AppState>,
    track: Track,
) -> Result<()> {
    if state.history.is_private() {
        return Ok(());
    }
    let Some(metadata) = scrobble::metadata(&track) else {
        return Ok(());
    };
    let scrobbling = app.state::<Scrobbling>();
    let tell = |name| {
        let service = scrobbling.service(name);
        let metadata = &metadata;
        async move {
            if let Some(service) = service {
                service.playing_now(metadata).await;
            }
        }
    };
    tokio::join!(tell(Name::ListenBrainz), tell(Name::LastFm));
    Ok(())
}
