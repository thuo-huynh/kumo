//! IPC and the background sending for `scrobble.rs`.

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::error::{AppError, Code, Result};
use crate::model::Track;
use crate::scrobble::{self, Account, ListenBrainz, Outcome, Service, Store};
use crate::AppState;

/// How often listens that are waiting are tried again.
const RETRY: Duration = Duration::from_secs(5 * 60);

pub struct Scrobbling {
    pub store: Store,
    pub service: ListenBrainz,
    /// One sending at a time, so no listen goes twice.
    sending: tokio::sync::Mutex<()>,
    refused: std::sync::atomic::AtomicBool,
}

impl Scrobbling {
    pub fn new(store: Store, client: reqwest::Client) -> Self {
        Self {
            store,
            service: ListenBrainz(client),
            sending: Default::default(),
            refused: Default::default(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    user_name: Option<String>,
    waiting: u32,
    /// The token stopped working.
    refused: bool,
}

fn status(app: &AppHandle) -> Result<Status> {
    let scrobbling = app.state::<Scrobbling>();
    Ok(Status {
        supported: scrobbling.store.supported(),
        user_name: scrobbling.store.load().map(|a| a.user_name),
        waiting: app.state::<AppState>().library.scrobbles_waiting()?,
        refused: scrobbling
            .refused
            .load(std::sync::atomic::Ordering::Relaxed),
    })
}

/// Sends what waits, if there is an account to send it to.
pub async fn send_waiting(app: AppHandle) {
    let scrobbling = app.state::<Scrobbling>();
    let _one = scrobbling.sending.lock().await;
    let Some(account) = scrobbling.store.load() else {
        return;
    };
    let library = &app.state::<AppState>().library;
    match scrobble::flush(library, &scrobbling.service, &account.token).await {
        Ok(outcome) => scrobbling.refused.store(
            outcome == Outcome::Unauthorized,
            std::sync::atomic::Ordering::Relaxed,
        ),
        Err(e) => tracing::warn!("scrobbling: {e:?}"),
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
pub fn scrobble_status(app: AppHandle) -> Result<Status> {
    status(&app)
}

#[tauri::command]
pub async fn scrobble_sign_in(app: AppHandle, token: String) -> Result<Status> {
    let token = token.trim().to_string();
    if token.is_empty() || !token.chars().all(|c| c.is_ascii_graphic()) {
        return Err(AppError::new(Code::InvalidInput, "Not a user token"));
    }
    let scrobbling = app.state::<Scrobbling>();
    let user_name = scrobbling
        .service
        .validate(&token)
        .await?
        .ok_or_else(|| AppError::new(Code::InvalidInput, "ListenBrainz refused this token"))?;
    scrobbling.store.save(&Account { token, user_name })?;
    scrobbling
        .refused
        .store(false, std::sync::atomic::Ordering::Relaxed);
    status(&app)
}

#[tauri::command]
pub fn scrobble_sign_out(app: AppHandle) -> Result<Status> {
    app.state::<Scrobbling>().store.clear()?;
    app.state::<AppState>().library.forget_scrobbles()?;
    status(&app)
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
    let scrobbling = app.state::<Scrobbling>();
    if let (Some(account), Some(body)) = (scrobbling.store.load(), scrobble::playing_now(&track)) {
        scrobbling.service.submit(&account.token, &body).await;
    }
    Ok(())
}
