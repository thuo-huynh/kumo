pub mod about;
pub mod accent;
pub mod analysis;
pub mod backup;
pub mod blend;
pub mod browse;
pub mod cast;
pub mod catalog;
mod commands;
pub mod covers;
pub mod credits;
mod data_commands;
mod desktop;
pub mod discord;
mod download_commands;
pub mod downloads;
pub mod engine;
pub mod error;
pub mod export;
pub mod files;
pub mod fingerprint;
pub mod fit;
pub mod fit_commands;
pub mod headphones;
pub mod history;
pub mod import;
mod import_commands;
pub mod installer_look;
mod invites;
pub mod jam;
pub mod lastfm;
pub mod library;
pub mod local;
mod local_commands;
pub mod lyrics;
pub mod model;
pub mod musicbrainz;
pub mod netease;
pub mod on_air;
pub mod origin;
pub mod output;
mod past;
mod playback;
pub mod premium;
pub mod profile;
pub mod proxy;
pub mod publish;
pub mod queues;
pub mod radio;
pub mod recognize;
mod region;
pub mod remote;
pub mod romanize;
pub mod rules;
pub mod scrobble;
mod scrobble_commands;
pub mod settings;
mod sign_in;
pub mod smart_lists;
pub mod song_cache;
pub mod spoken;
mod spoken_commands;
pub mod sponsor;
pub mod spotify;
mod station_commands;
pub mod stations;
pub mod stats;
pub mod stream;
mod system_media;
pub mod titles;
pub mod upcoming;
mod update;
pub mod videos;
#[cfg(windows)]
mod win;
pub mod youtube_lyrics;

use std::time::Duration;

use tauri::{Manager, WebviewWindowBuilder};

use catalog::{CatalogService, YtMusicSource};
use covers::{CoverCache, Http, CACHE_LIMIT};
use library::LibraryRepo;
use settings::SettingsRepo;
use stream::{CachedResolver, Fallback, InnertubeResolver, YtDlp};

pub struct AppState {
    catalog: CatalogService<YtMusicSource>,
    streams: CachedResolver<Fallback<InnertubeResolver, YtDlp>>,
    pictures: CachedResolver<InnertubeResolver<videos::Pictures>>,
    /// Premium's 256 kbps audio, for a signed-in user who turned it on.
    max: premium::Max,
    spotify: spotify::account::Account,
    library: LibraryRepo,
    history: history::History,
    settings: SettingsRepo,
    covers: CoverCache<Http>,
    cache: song_cache::SongCache,
    /// Covers of what a directory found, which nothing keeps yet.
    shown: covers::Shown,
    lyrics: lyrics::Lrclib,
    web: reqwest::Client,
    accents: std::sync::Mutex<std::collections::HashMap<(String, bool), accent::Accent>>,
    data_dir: std::path::PathBuf,
    /// Running only when a proxy was set at launch.
    relay: Option<proxy::Relay>,
    webview_proxy: Option<url::Url>,
}

/// Kumo's folder: `%LOCALAPPDATA%\Kumo`, independent of the bundle identifier. A file
/// named `portable` beside the program keeps everything beside it instead.
/// Returns that folder, and the WebView's own when it is there too.
fn data_dir() -> (std::path::PathBuf, Option<std::path::PathBuf>) {
    match update::portable() {
        Some(dir) => {
            let data = dir.join("data");
            // Not through WEBVIEW2_USER_DATA_FOLDER: that moves the sign-in windows into the
            // same folder, and WebView2 opens no window there with other browser options.
            let webview = data.join("webview");
            (data, Some(webview))
        }
        None => {
            let local = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
            (local.join("Kumo"), None)
        }
    }
}

/// Points this process, and so every HTTP client in it, at a local relay when the user
/// chose a proxy. Returns the relay and its address, which the WebView needs too.
fn start_relay(value: &str) -> Option<(proxy::Relay, url::Url)> {
    if value.is_empty() {
        return None;
    }
    let start = || -> error::Result<(proxy::Relay, url::Url)> {
        let relay = proxy::Relay::new(proxy::parse(value)?);
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let address = format!("http://{}", listener.local_addr()?);
        for name in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
            std::env::set_var(name, &address);
        }
        std::env::set_var("NO_PROXY", "localhost,127.0.0.1");
        let served = relay.clone();
        tauri::async_runtime::spawn(async move {
            match tokio::net::TcpListener::from_std(listener) {
                Ok(listener) => served.serve(listener).await,
                Err(e) => tracing::error!("proxy relay: {e}"),
            }
        });
        let address = url::Url::parse(&address)
            .map_err(|e| error::AppError::new(error::Code::Internal, e.to_string()))?;
        Ok((relay, address))
    };
    start()
        .map_err(|e| tracing::error!("proxy not applied: {e:?}"))
        .ok()
}

/// `kumo-cover://localhost/?url=<cover url>&size=<pixels>`
async fn cover_response(app: tauri::AppHandle, uri: String) -> tauri::http::Response<Vec<u8>> {
    let query: std::collections::HashMap<_, _> = url::Url::parse(&uri)
        .map(|u| u.query_pairs().into_owned().collect())
        .unwrap_or_default();
    let size = query.get("size").and_then(|s| s.parse().ok()).unwrap_or(0);
    let url = query.get("url").map(String::as_str).unwrap_or_default();
    let result = playback::cover(&app.state::<AppState>(), url, size).await;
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

/// What wry passes to WebView2 by default, plus `HardwareMediaKeyHandling`: Kumo shows the
/// Track to Windows itself (`system_media`), or it would appear as msedgewebview2.exe.
const WEBVIEW_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,\
HardwareMediaKeyHandling --autoplay-policy=no-user-gesture-required";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kumo=info".into()),
        )
        .try_init();

    let (data_dir, webview_dir) = data_dir();
    // Before any HTTP client exists, and before the other threads start.
    let relay = start_relay(
        &SettingsRepo::new(data_dir.join("settings.json"))
            .get()
            .proxy,
    );
    let webview_proxy = relay.as_ref().map(|(_, address)| address.clone());
    let relay = relay.map(|(relay, _)| relay);

    tauri::Builder::default()
        // First, so a second launch only brings the running window back.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            desktop::show(app);
            invites::opened(app, &args);
        }))
        .plugin(desktop::autostart())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(move |app| {
            backup::record_crashes(data_dir.join("crashes"));
            tauri::async_runtime::spawn(sign_in::sweep(data_dir.clone()));
            let max = premium::Max::new(
                std::sync::Arc::new(premium::Store::new(
                    data_dir.join("youtube-session.bin"),
                    Box::new(premium::commands::Dpapi),
                )),
                premium::Live::default(),
            );
            app.manage(AppState {
                catalog: CatalogService::new(YtMusicSource::new()?),
                streams: CachedResolver::new(
                    Fallback(InnertubeResolver::default(), YtDlp::find()),
                    Duration::from_secs(5 * 60),
                    32,
                ),
                pictures: CachedResolver::new(
                    InnertubeResolver::default(),
                    Duration::from_secs(5 * 60),
                    4,
                ),
                max,
                spotify: spotify::account::Account::new(
                    scrobble::Store::new(
                        data_dir.join("spotify-session.bin"),
                        Box::new(premium::commands::Dpapi),
                    ),
                    spotify::account::live()?,
                ),
                library: LibraryRepo::open(&data_dir.join("kumo.db"))?,
                history: Default::default(),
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
                cache: song_cache::SongCache::new(
                    data_dir.join("cache").join("songs"),
                    std::sync::Arc::new(playback::Live::new(app.handle())?),
                    {
                        let app = app.handle().clone();
                        move |source, file, bytes| {
                            let state = app.state::<AppState>();
                            let limit = playback::cache_limit(&state.settings.get());
                            song_cache::keep(&state.library, limit, source, file, bytes)?;
                            download_commands::changed(&app);
                            Ok(())
                        }
                    },
                ),
                shown: covers::Shown::default(),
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
                relay,
                webview_proxy: webview_proxy.clone(),
            });
            app.manage(scrobble_commands::Scrobbling::new(
                &app.state::<AppState>().data_dir,
                app.state::<AppState>().web.clone(),
            ));
            tauri::async_runtime::spawn(scrobble_commands::keep_sending(app.handle().clone()));
            app.manage(invites::Invites::default());
            app.manage(discord::Presence::local({
                let app = app.handle().clone();
                Box::new(move |code| invites::joined(&app, &code))
            }));
            app.manage(playback::Shows::new()?);
            tauri::async_runtime::spawn(spoken_commands::keep_up(app.handle().clone()));
            app.manage(spotify::commands::Syncing::default());
            tauri::async_runtime::spawn(spotify::commands::keep_up(app.handle().clone()));
            app.manage(download_commands::Wake::default());
            tauri::async_runtime::spawn(download_commands::work(app.handle().clone()));
            app.manage(local_commands::Watching::default());
            tauri::async_runtime::spawn(local_commands::keep_up(app.handle().clone()));
            app.manage(recognize::Listening::default());
            app.manage(engine::ipc::Handle::default());
            app.manage(data_commands::Analysing::default());
            app.manage(fit_commands::Fitting::default());
            let remote =
                remote::commands::Remote::new(app.handle(), &app.state::<AppState>().data_dir);
            app.manage(remote);
            app.manage(cast::commands::Casting::default());
            let relayed = app.state::<AppState>().relay.is_some();
            app.manage(jam::commands::new(app.handle(), relayed));
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let remote = handle.state::<remote::commands::Remote>();
                if let Err(e) = remote.start_if_enabled(&handle).await {
                    tracing::warn!("phone remote not started: {e}");
                }
            });
            // Made here, not from the config, so it can be given the proxy.
            let config = app
                .config()
                .app
                .windows
                .first()
                .cloned()
                .ok_or("no window configured")?;
            let window_color =
                accent::parse_hex(&app.state::<AppState>().settings.get().window_color);
            let mut window = WebviewWindowBuilder::from_config(app.handle(), &config)?;
            if let Some(dir) = webview_dir {
                window = window.data_directory(dir);
            }
            if let Some([r, g, b]) = window_color {
                window = window.background_color(tauri::window::Color(r, g, b, 255));
            }
            // Setting these drops what wry would add for the proxy, so it is repeated here.
            let mut args = WEBVIEW_ARGS.to_string();
            if let Some(address) = webview_proxy {
                // `authority` is the host and port of Kumo's own relay.
                args.push_str(&format!(" --proxy-server=http://{}", address.authority()));
                window = window.proxy_url(address);
            }
            window.additional_browser_args(&args).build()?;
            #[cfg(windows)]
            {
                win::toast::register();
                win::taskbar::setup(app.handle());
                win::audio::watch(app.handle().clone());
            }
            let settings = app.state::<AppState>().settings.get();
            app.manage(desktop::Tint::default());
            desktop::tray(app.handle(), settings.language)?;
            #[cfg(windows)]
            win::theme::watch({
                let app = app.handle().clone();
                move || {
                    if app.state::<AppState>().settings.get().tray_mono {
                        let _ = desktop::dress_tray(&app, true);
                    }
                }
            });
            if let Err(e) = desktop::hotkeys(app.handle(), settings.global_hotkeys) {
                tracing::warn!("global hotkeys: {e}");
            }
            invites::register();
            invites::opened(app.handle(), &std::env::args().collect::<Vec<_>>());
            desktop::move_portable_entry(app.handle(), &settings);
            if settings.start_hidden && std::env::args().any(|a| a == desktop::AUTOSTART_ARG) {
                desktop::hide(app.handle());
            }
            Ok(())
        })
        // WebView2 keeps the page "visible" while its window is minimized. Hiding the webview
        // is what sets `document.hidden`, which stops progress updates and animations.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // The sign-in window just closes.
                if window.label() != "main" {
                    return;
                }
                // Left open it would keep Kumo running without its main window.
                sign_in::close_all(window.app_handle());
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
            if sign_in::is_page(ctx.webview_label()) {
                responder.respond(tauri::http::Response::new(Vec::new()));
                return;
            }
            tauri::async_runtime::spawn(async move {
                responder.respond(cover_response(app, uri).await);
            });
        })
        .register_asynchronous_uri_scheme_protocol(files::SCHEME, playback::respond)
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!())
        .expect("error while running Kumo");
}
