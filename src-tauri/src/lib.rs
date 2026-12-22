pub mod accent;
pub mod backup;
pub mod catalog;
mod commands;
pub mod covers;
mod desktop;
pub mod error;
pub mod library;
pub mod lyrics;
pub mod model;
pub mod settings;
pub mod sponsor;
pub mod stream;

use std::time::Duration;

use tauri::Manager;

use catalog::{CatalogService, YtMusicSource};
use covers::{CoverCache, Http, CACHE_LIMIT};
use library::LibraryRepo;
use settings::SettingsRepo;
use stream::{CachedResolver, InnertubeResolver};

pub struct AppState {
    catalog: CatalogService<YtMusicSource>,
    streams: CachedResolver<InnertubeResolver>,
    library: LibraryRepo,
    settings: SettingsRepo,
    covers: CoverCache<Http>,
    lyrics: lyrics::Lrclib,
    web: reqwest::Client,
    accents: std::sync::Mutex<std::collections::HashMap<(String, bool), accent::Accent>>,
    data_dir: std::path::PathBuf,
}

/// `kumo-cover://localhost/?url=<cover url>&size=<pixels>`
async fn cover_response(app: tauri::AppHandle, uri: String) -> tauri::http::Response<Vec<u8>> {
    let query: std::collections::HashMap<_, _> = url::Url::parse(&uri)
        .map(|u| u.query_pairs().into_owned().collect())
        .unwrap_or_default();
    let size = query.get("size").and_then(|s| s.parse().ok()).unwrap_or(0);
    let url = query.get("url").map(String::as_str).unwrap_or_default();
    let result = app.state::<AppState>().covers.get(url, size).await;
    let builder = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*");
    match result {
        Ok(bytes) => {
            let mime = image::guess_format(&bytes)
                .map(|f| f.to_mime_type())
                .unwrap_or("image/jpeg");
            builder.header("Content-Type", mime).body(bytes)
        }
        Err(_) => builder.status(404).body(Vec::new()),
    }
    .unwrap_or_default()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kumo=info".into()),
        )
        .try_init();

    tauri::Builder::default()
        // First, so a second launch only brings the running window back.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            desktop::show(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![desktop::AUTOSTART_ARG]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            // %LOCALAPPDATA%\Kumo, independent of the bundle identifier.
            let data_dir = app.path().local_data_dir()?.join("Kumo");
            backup::record_crashes(data_dir.join("crashes"));
            app.manage(AppState {
                catalog: CatalogService::new(YtMusicSource::new()?),
                streams: CachedResolver::new(
                    InnertubeResolver::default(),
                    Duration::from_secs(5 * 60),
                    32,
                ),
                library: LibraryRepo::open(&data_dir.join("kumo.db"))?,
                settings: SettingsRepo::new(data_dir.join("settings.json")),
                covers: CoverCache::new(
                    data_dir.join("cache").join("images"),
                    CACHE_LIMIT,
                    Http(
                        reqwest::Client::builder()
                            .timeout(Duration::from_secs(20))
                            .build()?,
                    ),
                ),
                lyrics: lyrics::Lrclib(
                    reqwest::Client::builder()
                        .timeout(Duration::from_secs(15))
                        .build()?,
                ),
                web: reqwest::Client::builder()
                    .timeout(Duration::from_secs(10))
                    .build()?,
                accents: Default::default(),
                data_dir,
            });
            let settings = app.state::<AppState>().settings.get();
            desktop::tray(app.handle(), settings.language)?;
            if let Err(e) = desktop::hotkeys(app.handle(), settings.global_hotkeys) {
                tracing::warn!("global hotkeys: {e}");
            }
            if settings.start_hidden && std::env::args().any(|a| a == desktop::AUTOSTART_ARG) {
                desktop::hide(app.handle());
            }
            Ok(())
        })
        // WebView2 keeps the page "visible" while its window is minimized. Hiding the webview
        // is what sets `document.hidden`, which stops progress updates and animations.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<AppState>().settings.get().close_to_tray {
                    api.prevent_close();
                    desktop::hide(window.app_handle());
                }
            }
            if let tauri::WindowEvent::Resized(_) = event {
                if let Some(webview) = window.app_handle().get_webview_window(window.label()) {
                    let view: &tauri::Webview = webview.as_ref();
                    let _ = if window.is_minimized().unwrap_or(false) {
                        view.hide()
                    } else {
                        view.show()
                    };
                }
            }
        })
        .register_asynchronous_uri_scheme_protocol("kumo-cover", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let uri = request.uri().to_string();
            tauri::async_runtime::spawn(async move {
                responder.respond(cover_response(app, uri).await);
            });
        })
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!())
        .expect("error while running Kumo");
}
