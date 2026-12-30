/** The only door to the Rust side. Components never call `invoke` themselves. */
import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import type { HomeLayout } from "./home";
import type { InstallerLook } from "./installerLook";
import type { Corners, Glow, GlowMotion, OwnTheme } from "./theme";

export interface Track {
  videoId: string;
  title: string;
  artists: string[];
  artistId?: string;
  album?: { browseId?: string; title: string };
  durationSec: number;
  thumbnailUrl?: string;
  explicit?: boolean;
  /** Put there by Enhance, so it can be told apart and taken out again. */
  suggested?: boolean;
}

export type ExportFormat = "m3u8" | "csv" | "xspf" | "json";

export interface DiscordActivity {
  videoId: string;
  title: string;
  artists: string;
  album?: string;
  coverUrl?: string;
  startedAt: number;
  durationSec: number;
  /** The Jam this computer hosts, when whoever sees the status may join it. */
  jam?: { code: string; people: number };
}

export interface JamInvite {
  /** Missing when what was opened is no invite. */
  code: string | null;
  /** The user has already said yes, by pressing Join on Discord. */
  agreed: boolean;
}

/** Another song, and what it is to the one it is told about. */
export interface Related {
  kind:
    | "samples"
    | "sampled_in"
    | "interpolates"
    | "interpolated_by"
    | "cover_of"
    | "covered_by"
    | "remix_of"
    | "remixed_by"
    | "live_version_of"
    | "performed_live_as";
  title: string;
  artists: string[];
}

export interface About {
  description: string | null;
  /** The song's page on Genius. */
  url: string | null;
  related: Related[];
  relatedFrom: "genius" | "musicbrainz" | null;
}

export type ScrobbleService = "listenbrainz" | "lastfm";

export interface ScrobbleStatus {
  supported: boolean;
  userName: string | null;
  waiting: number;
  refused: boolean;
}

export interface ImportItem {
  title: string;
  artists: string[];
  status: "pending" | "sure" | "unsure" | "missing";
  /** Albums and Artists come in the shape of a Track too. */
  candidates: Track[];
  choice: number | null;
  /** Which of the job's lists have it. */
  places?: { list: number; at: number }[];
}

export interface ImportList {
  kind: "liked" | "playlist" | "albums" | "artists";
  name: string;
  on: boolean;
}

export interface ImportJob {
  id: string;
  name: string;
  /** Several only when a whole Spotify library comes in. */
  lists?: ImportList[];
  items: ImportItem[];
}

export interface AlbumSummary {
  browseId: string;
  title: string;
  artists: string[];
  year?: string;
  thumbnailUrl?: string;
  kind: "album" | "single" | "ep";
}

export interface ArtistSummary {
  channelId: string;
  name: string;
  thumbnailUrl?: string;
}

export interface CatalogPlaylistSummary {
  playlistId: string;
  title: string;
  author?: string;
  thumbnailUrl?: string;
  trackCount?: number;
}

export type CatalogItem =
  | ({ type: "track" } & Track)
  | ({ type: "album" } & AlbumSummary)
  | ({ type: "artist" } & ArtistSummary)
  | ({ type: "playlist" } & CatalogPlaylistSummary);

/** `library` is a playlist of the user's own. */
export type ShelfItem = CatalogItem | ({ type: "library" } & Playlist);

export interface HomeShelf {
  /** Spotify's address of the shelf. */
  id?: string | null;
  title: string;
  items: ShelfItem[];
  /** What Spotify shows to everybody in the country of the account. */
  regional?: boolean;
}

export interface SearchResults {
  top?: CatalogItem;
  songs: Track[];
  albums: AlbumSummary[];
  artists: ArtistSummary[];
  playlists: CatalogPlaylistSummary[];
}

export interface ArtistPage {
  artist: ArtistSummary;
  topSongs: Track[];
  albums: AlbumSummary[];
  singles: AlbumSummary[];
  /** What an ordinary channel has in place of songs. A saved copy may be from before these. */
  videos?: Track[];
  playlists?: CatalogPlaylistSummary[];
  moreAlbums?: More;
  moreSingles?: More;
}

export interface More {
  browseId: string;
  params: string;
}

export interface Segment {
  start: number;
  end: number;
}

export interface AlbumPage {
  album: AlbumSummary;
  tracks: Track[];
}

export interface CatalogPlaylistPage {
  playlist: CatalogPlaylistSummary;
  tracks: Track[];
}

/** A playlist by Spotify's address. `libraryId` is set where the Library has a copy. */
export interface SpotifyPlaylistPage extends CatalogPlaylistPage {
  libraryId?: string | null;
}

export type SearchFilter = "songs" | "albums" | "artists" | "playlists";

export interface Playlist {
  id: string;
  name: string;
  isLiked: boolean;
  trackCount: number;
  thumbnailUrl?: string | null;
  /** Without a picture of its own: up to four different covers of its first Tracks. */
  covers?: string[];
}

export interface PlaylistPage {
  playlist: Playlist;
  tracks: Track[];
}

export interface Block {
  kind: "track" | "artist";
  id: string;
  name: string;
  /** When a Snooze ends, in milliseconds. */
  until: number | null;
}

export interface Credits {
  label: string | null;
  released: string | null;
  copyright: string | null;
  people: { role: string; name: string }[];
}

export interface Upcoming {
  artist: string;
  title: string;
  date: string;
}

export interface Settings {
  language: "vi" | "en";
  theme: "dark" | "light" | "system";
  /** "fixed" is the Theme's own, "custom" is `accentColor`. */
  accentMode: "fixed" | "album" | "custom";
  accentColor: string;
  /** Ids; empty is the default dark or light Theme. */
  darkTheme: string;
  lightTheme: string;
  /** The Themes the user made. */
  themes: OwnTheme[];
  glow: Glow;
  glowMotion: GlowMotion;
  /** Seconds the glows take around the window; 0 means 90. */
  glowLapSec: number;
  corners: Corners;
  /** Empty is Kumo's own. */
  font: string;
  seekStyle: "wave" | "still" | "line";
  volumeStyle: "knob" | "bar";
  edgeLightOff: boolean;
  /** What the window is filled with before the page is drawn. */
  windowColor: string;
  sidebarMore: boolean;
  closeToTray: boolean;
  /** The tray icon in one colour, after the taskbar. */
  trayMono: boolean;
  autostart: boolean;
  startHidden: boolean;
  notifyTrackChange: boolean;
  discordPresence: boolean;
  /** Who sees the Discord status may join the Jam hosted here. */
  discordJam: boolean;
  /** Listens also go to the history of the YouTube account signed in to. */
  youtubeHistory: boolean;
  romanizeLyrics: boolean;
  lyricsOrder: "lrclib" | "youtubelrclib" | "lrclibonly" | "lrclibnetease" | "neteaselrclib";
  /** Ctrl+Alt+Space, → and ← while another app has focus. */
  globalHotkeys: boolean;
  /** Only the shortcuts changed from their defaults. */
  shortcuts: Partial<Record<string, string>>;
  /** Both from before M5; `migrateSettings` moves them. */
  themePreset: string;
  customTheme: unknown;
  uiScale: number;
  compact: boolean;
  sidebarCollapsed: boolean;
  sidebarWidth: number;
  home: HomeLayout | null;
  libraryView: string;
  librarySort: string;
  sponsorBlock: boolean;
  welcomed: boolean;
  /** Empty follows Windows, "direct" ignores it, else http:// or socks5://. */
  proxy: string;
  skipExplicit: boolean;
  /** "native" is the Rust engine (ADR-0006). */
  audioEngine: "webview" | "native";
  /** The equalizer is only heard through the native engine. */
  eqEnabled: boolean;
  /** dB per band, lowest first; empty is flat. */
  eqGains: number[];
  eqPresets: EqPreset[];
  /** Every Track at about the same loudness (native engine). */
  normalize: boolean;
  loudness: Loudness;
  /** Seconds of crossfade between Tracks (native engine); 0 is gapless. */
  crossfadeSec: number;
  /** Beat-matched transitions where both tempos are sure (native engine). */
  autoMix: boolean;
  /** Percent of normal speed; 0 means 100. */
  playbackSpeed: number;
  /** The same for podcasts and audiobooks. */
  spokenSpeed: number;
  /** Both only for spoken words, in the native engine. */
  trimSilence: boolean;
  voiceBoost: boolean;
  /** The native engine's output device; empty follows Windows. */
  outputDevice: string;
  wasapiExclusive: boolean;
  crossfeed: boolean;
  /** Stop at the end of the Queue instead of playing similar Tracks. */
  autoplayOff: boolean;
  /** Hearing a piece of a song: by holding the mouse button too, only from its menu, or not at all. */
  songPreview: "hold" | "menu" | "off";
  /** Leave the lyrics of a music video without times where only its song has them. */
  lyricsFitOff: boolean;
  /** Premium's 256 kbps audio when signed in to YouTube. */
  maxQuality: boolean;
  /** Where new downloads go; empty is Kumo's own folder. */
  downloadDir: string;
  downloadsPaused: boolean;
  /** Megabytes of played songs to keep; 0 keeps none. */
  songCacheMb: number;
  /** Where the suggestions of Home come from; "auto" is Spotify while signed in to it. */
  homeSource: "auto" | "youtube" | "spotify";
  /** Whose charts of music, podcasts and Stations are shown; empty follows Windows. */
  country: string;
  /** The country of the Spotify account, as its Home last told; empty while not known. */
  spotifyCountry: string;
}

export type Loudness = "quiet" | "normal" | "loud" | "veryLoud";

export interface EqPreset {
  name: string;
  gains: number[];
}

/** How the prepared Track is to follow the one playing. */
export interface Transition {
  /** Seconds; 0 is gapless. */
  crossfade: number;
  autoMix: boolean;
}

/** What the native engine is told about the sound. */
export interface EngineSound {
  eq: number[];
  normalize: boolean;
  loudness: Loudness;
  trimSilence: boolean;
  voiceBoost: boolean;
}

export const DEFAULT_SETTINGS: Settings = {
  language: "vi",
  theme: "dark",
  accentMode: "fixed",
  accentColor: "",
  darkTheme: "",
  lightTheme: "",
  themes: [],
  glow: "medium",
  glowMotion: "clouds",
  glowLapSec: 90,
  corners: "slight",
  font: "",
  seekStyle: "wave",
  volumeStyle: "knob",
  edgeLightOff: false,
  windowColor: "",
  sidebarMore: false,
  closeToTray: false,
  trayMono: false,
  autostart: false,
  startHidden: false,
  notifyTrackChange: false,
  discordPresence: false,
  discordJam: false,
  youtubeHistory: false,
  romanizeLyrics: false,
  lyricsOrder: "lrclib",
  globalHotkeys: false,
  shortcuts: {},
  themePreset: "",
  customTheme: null,
  uiScale: 100,
  compact: false,
  sidebarCollapsed: false,
  sidebarWidth: 240,
  home: null,
  libraryView: "list",
  librarySort: "added",
  sponsorBlock: false,
  welcomed: false,
  proxy: "",
  skipExplicit: false,
  audioEngine: "native",
  eqEnabled: false,
  eqGains: [],
  eqPresets: [],
  normalize: false,
  loudness: "normal",
  crossfadeSec: 0,
  autoMix: false,
  playbackSpeed: 100,
  spokenSpeed: 100,
  trimSilence: false,
  voiceBoost: false,
  outputDevice: "",
  wasapiExclusive: false,
  crossfeed: false,
  autoplayOff: false,
  songPreview: "hold",
  lyricsFitOff: false,
  maxQuality: false,
  downloadDir: "",
  downloadsPaused: false,
  songCacheMb: 0,
  homeSource: "auto",
  country: "",
  spotifyCountry: "",
};

export interface Accent {
  base: string;
  onAccent: string;
  hover: string;
  pressed: string;
  muted: string;
  subtle: string;
  glow: string;
  tint06: string;
  tint12: string;
  tint25: string;
  buffered: string;
  headerWash: string;
}

export interface LyricLine {
  timeMs: number;
  text: string;
  /** Missing or empty when only the line is timed. */
  words?: { timeMs: number; text: string }[];
  voice?: "lead" | "second" | "background";
}

export interface Lyrics {
  status: "synced" | "plain" | "instrumental" | "none" | "disabled";
  lines: LyricLine[];
  plain?: string;
  /** Added to every line's time; positive shows the words later. */
  offsetMs: number;
  /** Who has to be named beside the words. */
  credit?: string | null;
  /** Length of the recording the words were taken from, when it is another one than this. */
  otherSec?: number | null;
  /** They have times of that recording, which can still be fitted to this one. */
  fits?: boolean;
}

/** `unheard`: only the WebView has the sound of this Track, and Kumo cannot compare it. */
export type LyricsFit = "fitted" | "unsure" | "unheard";

export interface LyricsCandidate {
  id: number;
  title: string;
  artist: string;
  album?: string;
  durationSec: number;
  synced: boolean;
  /** Timed word by word. */
  words?: boolean;
  credit?: string | null;
}

/** What the media flyout shows. */
export interface NowPlayingInfo {
  title: string;
  artists: string;
  album: string;
  coverUrl?: string;
  playing: boolean;
  position: number;
  duration: number;
  speed: number;
}

export interface RemoteStatus {
  enabled: boolean;
  /** Absent while the server is not running. */
  url?: string | null;
  devices: { id: string; name: string; lastSeen: number; connected: boolean }[];
  /** The phone the sound is on. */
  output?: string | null;
}

/** What Jam guests may do. */
export type JamPermission = "listen" | "add" | "playNext";

export interface OutputDevice {
  id: string;
  name: string;
}

export interface Headphones {
  profiles: { id: number; name: string }[];
  /** Device id to profile id. */
  devices: Record<string, number>;
}

export interface StreamInfo {
  url: string;
  mimeType: string;
  bitrate?: number;
  /** Set only when 256 kbps was asked for: whether this is it, or why not. */
  max?: "max" | "refused" | "unavailable" | "failed";
}

export interface PremiumStatus {
  supported: boolean;
  signedIn: boolean;
  /** YouTube no longer takes the session, so listens do not reach its history. */
  historyRefused?: boolean;
}

export interface SpotifyStatus {
  supported: boolean;
  signedIn: boolean;
  name: string;
  /** Syncing runs by itself. */
  sync: {
    running: boolean;
    /** When the last one since Kumo started ended well, in ms. */
    syncedAt: number | null;
    error: ErrorCode | null;
    /** Playlists Spotify would not give. */
    skipped: string[];
  };
}

export type ErrorCode = "network" | "not_found" | "parse" | "db" | "stream" | "invalid_input" | "hotkey_taken" | "signed_out" | "internal";

export class ApiError extends Error {
  code: ErrorCode;
  constructor(code: ErrorCode, message: string) {
    super(message);
    this.name = "ApiError";
    this.code = code;
  }
}

export function toApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error;
  if (typeof error === "object" && error !== null && "code" in error && "message" in error) {
    const { code, message } = error as { code: ErrorCode; message: string };
    return new ApiError(code, message);
  }
  return new ApiError("internal", String(error));
}

export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toApiError(error);
  }
}

export const api = {
  catalogCached: <T>(key: string) => call<T | null>("catalog_cached", { key }),
  home: (language: Settings["language"], country: string) => call<HomeShelf[]>("catalog_home", { language, country }),
  /** Empty where YouTube Music has no charts for the country. */
  countryCharts: (language: Settings["language"], country: string) =>
    call<CatalogItem[]>("catalog_country", { language, country }).then((items) => items ?? []),
  /** Artists the listeners of this one also like. */
  similar: (channelId: string) => call<ArtistSummary[]>("catalog_similar", { channelId }).then((found) => found ?? []),
  region: () => call<string>("region").then((code) => code ?? "US"),
  search: (query: string, filter?: SearchFilter) => call<SearchResults>("catalog_search", { query, filter }),
  videos: (query: string) => call<Track[]>("catalog_videos", { query }).then((found) => found ?? []),
  category: (params: string) => call<HomeShelf[]>("catalog_category", { params }).then((shelves) => shelves ?? []),
  artist: (channelId: string) => call<ArtistPage>("catalog_artist", { channelId }),
  album: (browseId: string) => call<AlbumPage>("catalog_album", { browseId }),
  catalogPlaylist: (playlistId: string) => call<CatalogPlaylistPage>("catalog_playlist", { playlistId }),
  resolveStream: (videoId: string, fresh = false) => call<StreamInfo>("stream_resolve", { videoId, fresh }),
  premiumStatus: () => call<PremiumStatus>("premium_status"),
  premiumSignIn: () => call<PremiumStatus>("premium_sign_in"),
  premiumSignOut: () => call<PremiumStatus>("premium_sign_out"),
  /** Only writes a log line, so a failure to do that is ignored. */
  playbackFailed: (videoId: string, message: string) =>
    void call<void>("playback_failed", { videoId, message }).catch(() => {}),
  likedList: () => call<Track[]>("library_liked_list"),
  toggleLiked: (track: Track) => call<{ liked: boolean }>("library_liked_toggle", { track }),
  playlists: () => call<Playlist[]>("library_playlists_list"),
  playlist: (id: string) => call<PlaylistPage>("library_playlist_get", { id }),
  createPlaylist: (name: string) => call<Playlist>("library_playlist_create", { name }),
  renamePlaylist: (id: string, name: string) => call<void>("library_playlist_rename", { id, name }),
  deletePlaylist: (id: string) => call<void>("library_playlist_delete", { id }),
  addToPlaylist: (id: string, track: Track) => call<boolean>("library_playlist_add_track", { id, track }),
  removeFromPlaylist: (id: string, videoId: string) =>
    call<void>("library_playlist_remove_track", { id, videoId }),
  reorderPlaylist: (id: string, videoIds: string[]) => call<void>("library_playlist_reorder", { id, videoIds }),
  savedAlbums: () => call<AlbumSummary[]>("library_saved_albums_list"),
  toggleSavedAlbum: (album: AlbumSummary) => call<boolean>("library_saved_album_toggle", { album }),
  followedArtists: () => call<ArtistSummary[]>("library_followed_artists_list"),
  toggleFollowedArtist: (artist: ArtistSummary) => call<boolean>("library_followed_artist_toggle", { artist }),
  settings: () => call<Settings>("settings_get"),
  saveSettings: (settings: Settings) => call<void>("settings_set", { settings }),
  saveInstallerLook: (look: InstallerLook) => call<void>("installer_look_set", { look }),
  hotkeysTaken: () => call<string[]>("hotkeys_taken"),
  lyrics: (track: Track) => call<Lyrics>("lyrics_get", { track }),
  lyricsCandidates: (track: Track) => call<LyricsCandidate[]>("lyrics_candidates", { track }),
  publishLyrics: (track: Track) => call<void>("lyrics_publish", { track }),
  /** Records until the song is known or `stopRecognizing`; null when it is not known. */
  recognize: (source: "microphone" | "computer") =>
    call<{ title: string; artist: string } | null>("recognize_start", { source }),
  stopRecognizing: () => call<void>("recognize_stop"),
  romanize: (lines: string[]) => call<(string | null)[]>("lyrics_romanize", { lines }),
  chooseLyrics: (videoId: string, id: number) => call<void>("lyrics_choose", { videoId, id }),
  /** Answers when it is done, up to a minute later. */
  fitLyrics: (track: Track) => call<LyricsFit>("lyrics_fit", { track }),
  stopFittingLyrics: (videoId: string) => call<void>("lyrics_fit_stop", { videoId }),
  importLyrics: (videoId: string, text: string) => call<void>("lyrics_import", { videoId, text }),
  setLyricsOffset: (videoId: string, offsetMs: number) => call<void>("lyrics_set_offset", { videoId, offsetMs }),
  setLyricsDisabled: (videoId: string, disabled: boolean) => call<void>("lyrics_set_disabled", { videoId, disabled }),
  saveShareCard: (png: Uint8Array) => call<string>("lyrics_save_card", { png: Array.from(png) }),
  notifyTrack: (title: string, artists: string, coverUrl?: string) =>
    call<void>("notify_track", { title, artists, coverUrl }),
  playbackState: (playing: boolean, hasTrack: boolean) => call<void>("playback_state", { playing, hasTrack }),
  iconAccent: (color: string) => call<void>("icon_accent", { color }),
  credits: (videoId: string) => call<Credits | null>("song_credits", { videoId }),
  upcoming: (artist: string) => call<Upcoming[]>("upcoming_releases", { artist }),
  checkUpdate: () => call<{ version: string } | null>("update_check"),
  installUpdate: () => call<void>("update_install"),
  testProxy: (proxy: string) => call<void>("proxy_test", { proxy }),
  source: (videoId: string) => call<string>("source_get", { videoId }),
  setSource: (videoId: string, sourceId: string | null) => call<void>("source_set", { videoId, sourceId }),
  blocks: () => call<Block[]>("blocks_list"),
  block: (kind: Block["kind"], id: string, name: string, days?: number) =>
    call<void>("block_add", { kind, id, name, days }),
  unblock: (kind: Block["kind"], id: string) => call<void>("block_remove", { kind, id }),
  appInfo: () => call<{ name: string; version: string }>("app_info"),
  releases: (more: More) => call<AlbumSummary[]>("catalog_releases", { ...more }),
  track: (videoId: string) => call<Track>("catalog_track", { videoId }),
  sponsorSegments: (videoId: string) => call<Segment[]>("sponsor_segments", { videoId }),
  exportBackup: () => call<string>("backup_export"),
  importFile: (name: string, text: string) => call<ImportJob>("import_file", { name, text }),
  importLink: (playlistId: string) => call<ImportJob>("import_link", { playlistId }),
  currentImport: () => call<ImportJob | null>("import_current"),
  importStep: (id: string) => call<{ index: number; item: ImportItem } | null>("import_step", { id }),
  chooseImport: (id: string, index: number, choice: number | null) => call<void>("import_choose", { id, index, choice }),
  saveImport: (id: string, name: string) => call<Playlist>("import_save", { id, name }),
  spotifyStatus: () => call<SpotifyStatus>("spotify_status"),
  spotifySignIn: () => call<SpotifyStatus>("spotify_sign_in"),
  spotifyUseCookie: (cookie: string) => call<SpotifyStatus>("spotify_use_cookie", { cookie }),
  spotifySignOut: () => call<SpotifyStatus>("spotify_sign_out"),
  /** The Catalog's copy; an Album or an Artist comes in the shape of a Track. */
  spotifyFind: (id: string) => call<Track>("spotify_find", { id }),
  spotifyFound: (ids: string[]) => call<Record<string, Track> | null>("spotify_found", { ids }),
  spotifyHome: (language: Settings["language"], timeZone: string) => call<HomeShelf[]>("spotify_home", { language, timeZone }),
  spotifyPlaylist: (id: string) => call<SpotifyPlaylistPage>("spotify_playlist", { id }),
  spotifySync: () => call<SpotifyStatus>("spotify_sync"),
  importSpotify: () => call<ImportJob | null>("import_spotify"),
  chooseImportLists: (id: string, on: boolean[]) => call<void>("import_lists", { id, on }),
  saveImportLists: (id: string) =>
    call<{ tracks: number; playlists: number; albums: number; artists: number }>("import_save_lists", { id }),
  discardImport: () => call<void>("import_discard"),
  scrobbleStatus: (service: ScrobbleService) => call<ScrobbleStatus>("scrobble_status", { service }),
  scrobbleSignIn: (token: string) => call<ScrobbleStatus>("scrobble_sign_in", { token }),
  scrobbleSignOut: (service: ScrobbleService) => call<ScrobbleStatus>("scrobble_sign_out", { service }),
  /** Opens the page of Last.fm that asks the user. */
  lastfmStart: (key: string, secret: string) => call<void>("lastfm_start", { key, secret }),
  lastfmFinish: () => call<ScrobbleStatus>("lastfm_finish"),
  nowPlaying: (track: Track) => call<void>("scrobble_now_playing", { track }),
  jamTakeInvite: () => call<JamInvite | null>("jam_take_invite"),
  songAbout: (track: Track) => call<About>("song_about", { track }),
  /** The Catalog's copy of a song known by name, when it is surely there. */
  songNamed: (title: string, artists: string[]) => call<Track | null>("song_named", { title, artists }),
  discordUpdate: (activity: DiscordActivity | null) => call<void>("discord_update", { activity }),
  exportTracks: (name: string, format: ExportFormat, tracks: Track[]) =>
    call<string>("export_tracks", { name, format, tracks }),
  restoreBackup: (data: Uint8Array) => call<void>("backup_restore", { data: Array.from(data) }),
  engineLoad: (url: string, session: number) => call<void>("engine_load", { url, session }),
  enginePrepare: (url: string | null, session: number, transition: Transition) =>
    call<void>("engine_prepare", { url, session, transition }),
  enginePlay: () => call<void>("engine_play"),
  enginePause: () => call<void>("engine_pause"),
  engineSeek: (seconds: number, session: number) => call<void>("engine_seek", { seconds, session }),
  engineSpeed: (speed: number) => call<void>("engine_speed", { speed }),
  engineVolume: (volume: number) => call<void>("engine_volume", { volume }),
  engineSound: (sound: EngineSound) => call<void>("engine_sound", { sound }),
  engineVisualize: (on: boolean) => call<void>("engine_visualize", { on }),
  outputDevices: () => call<OutputDevice[]>("output_devices"),
  headphones: () => call<Headphones>("headphones_list"),
  importHeadphones: (name: string, source: string) => call<number>("headphones_import", { name, source }),
  deleteHeadphones: (id: number) => call<void>("headphones_delete", { id }),
  assignHeadphones: (deviceId: string, profileId: number | null) =>
    call<void>("headphones_assign", { deviceId, profileId }),
  mediaControls: (now: NowPlayingInfo | null) => call<void>("media_controls", { now }),
  remoteStatus: () => call<RemoteStatus>("remote_status"),
  setRemoteEnabled: (enabled: boolean) => call<RemoteStatus>("remote_set_enabled", { enabled }),
  pairRemote: () => call<{ url: string; qr: string }>("remote_pair"),
  revokeRemote: (id: string) => call<RemoteStatus>("remote_revoke", { id }),
  releaseRemote: () => call<void>("remote_release"),
  jamHost: (name: string, permission: JamPermission) =>
    call<{ code: string; link: string }>("jam_host", { name, permission }),
  jamJoin: (code: string, name: string) => call<void>("jam_join", { code, name }),
  jamLeave: () => call<void>("jam_leave"),
  jamBlend: () => call<void>("jam_blend"),
  jamPermission: (permission: JamPermission) => call<void>("jam_permission", { permission }),
  accentFromCover: (coverUrl: string, mode: "dark" | "light") =>
    call<Accent>("accent_from_cover", { coverUrl, mode }),
};

const SIZES = [60, 120, 226, 544, 1080];

/** A cover URL served by the disk cache, at the size this placement needs. */
export function coverUrl(url: string, displayPx: number): string {
  const wanted = displayPx * (window.devicePixelRatio || 1);
  const size = SIZES.find((s) => s >= wanted) ?? SIZES[SIZES.length - 1];
  const base = isTauri() ? convertFileSrc("", "kumo-cover") : "kumo-cover://localhost/";
  return `${base}?url=${encodeURIComponent(url)}&size=${size}`;
}
