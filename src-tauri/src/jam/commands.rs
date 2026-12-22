//! IPC for the main window.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use super::mqtt::Mqtt;
use super::{Desktop, Jam, JamEvent, Permission, Playback};
use crate::error::Result;
use crate::model::Track;

struct WebView(AppHandle);

impl Desktop for WebView {
    fn send(&self, event: JamEvent) {
        if let Err(e) = self.0.emit_to("main", "jam://event", event) {
            tracing::warn!("jam event: {e}");
        }
    }
}

/// `relayed` is whether Kumo's proxy relay runs, whose address is then in `HTTP_PROXY`.
pub fn new(app: &AppHandle, relayed: bool) -> Jam {
    let proxy = relayed
        .then(|| std::env::var("HTTP_PROXY").ok())
        .flatten()
        .and_then(|address| url::Url::parse(&address).ok())
        .and_then(|url| Some((url.host_str()?.to_string(), url.port()?)));
    Jam::new(
        Arc::new(Mqtt::public(proxy)),
        Arc::new(WebView(app.clone())),
    )
}

#[derive(Serialize)]
pub struct Invitation {
    code: String,
    link: String,
}

#[tauri::command]
pub async fn jam_host(
    jam: State<'_, Jam>,
    name: String,
    permission: Permission,
) -> Result<Invitation> {
    let code = jam.host(&name, permission).await?;
    let link = format!("{}{code}", super::crypto::LINK);
    Ok(Invitation { code, link })
}

#[tauri::command]
pub async fn jam_join(jam: State<'_, Jam>, code: String, name: String) -> Result<()> {
    jam.join(&code, &name).await
}

#[tauri::command]
pub async fn jam_leave(jam: State<'_, Jam>) -> Result<()> {
    jam.leave().await;
    Ok(())
}

#[tauri::command]
pub async fn jam_permission(jam: State<'_, Jam>, permission: Permission) -> Result<()> {
    jam.set_permission(permission).await
}

#[tauri::command]
pub async fn jam_publish(jam: State<'_, Jam>, playback: Playback) -> Result<()> {
    jam.publish(playback).await
}

/// Consent to a Blend. The taste summary is made here, so the WebView never holds it.
#[tauri::command]
pub async fn jam_blend(app: tauri::State<'_, crate::AppState>, jam: State<'_, Jam>) -> Result<()> {
    let filter = crate::smart_lists::Filter {
        blocks: app.library.blocks()?,
        skip_explicit: app.settings.get().skip_explicit,
    };
    let summary = crate::blend::summarize(&app.library, &filter)?;
    jam.blend(summary).await
}

#[tauri::command]
pub async fn jam_add(jam: State<'_, Jam>, track: Track, next: bool) -> Result<()> {
    jam.add(track, next).await
}
