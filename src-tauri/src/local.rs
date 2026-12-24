//! Music files in folders the user chose: found, read, and their tags edited (ADR-0024).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::picture::{Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::items::Timestamp;
use lofty::tag::{Accessor, ItemKey, Tag};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::error::{AppError, Code, Result};
use crate::files::OnDisk;
use crate::library::LibraryRepo;
use crate::model::{AlbumRef, Track};

pub const SCHEMA: &str = "
    CREATE TABLE local_folders (path TEXT PRIMARY KEY);
    CREATE TABLE local_files (
        id TEXT PRIMARY KEY, path TEXT NOT NULL UNIQUE, folder TEXT NOT NULL,
        size INTEGER NOT NULL, modified INTEGER NOT NULL, error TEXT,
        info_json TEXT NOT NULL);";

/// What Kumo plays; WMA is not among them.
const EXTENSIONS: [&str; 4] = ["mp3", "flac", "m4a", "wav"];
/// Pictures beside the music, for files that carry none.
const PICTURES: [&str; 6] = [
    "cover.jpg",
    "cover.png",
    "folder.jpg",
    "folder.png",
    "front.jpg",
    "front.png",
];
/// Starts the name of a copy being written.
const DRAFT: &str = ".kumo-edit-";

/// What a file says of itself.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Info {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub duration_sec: u32,
    pub mime: String,
    pub cover: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalFile {
    pub track: Track,
    pub path: String,
    /// The folder the user added, and where in it the file is.
    pub folder: String,
    pub dir: String,
    pub info: Info,
    /// Why it cannot be used.
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Scan {
    pub found: usize,
    pub changed: usize,
    pub failed: usize,
}

fn hash(text: &str) -> String {
    let digest = Sha1::digest(text.as_bytes());
    digest[..10].iter().map(|b| format!("{b:02x}")).collect()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Files of one album have one id, so gapless playback and the album page know them.
fn album_id(info: &Info, path: &Path) -> Option<String> {
    let title = info.album.as_ref()?;
    // Without an album Artist, the folder tells two albums of one name apart.
    let by = info
        .album_artist
        .clone()
        .unwrap_or_else(|| path.parent().map(text).unwrap_or_default());
    let key = format!("{}\n{}", by.to_lowercase(), title.to_lowercase());
    Some(format!("local:album-{}", hash(&key)))
}

fn track(id: &str, path: &Path, modified: i64, info: &Info) -> Track {
    Track {
        video_id: id.into(),
        title: info.title.clone(),
        artists: info.artists.clone(),
        artist_id: None,
        album: info.album.clone().map(|title| AlbumRef {
            browse_id: album_id(info, path),
            title,
        }),
        duration_sec: info.duration_sec,
        // The time makes a changed picture a new address.
        thumbnail_url: info.cover.then(|| format!("{id}?{modified}")),
        explicit: false,
    }
}

fn file_from(row: &Row) -> rusqlite::Result<LocalFile> {
    let (id, path): (String, String) = (row.get("id")?, row.get("path")?);
    let folder: String = row.get("folder")?;
    let json: String = row.get("info_json")?;
    let info: Info = serde_json::from_str(&json).unwrap_or_default();
    let at = PathBuf::from(&path);
    let dir = at
        .parent()
        .and_then(|dir| dir.strip_prefix(&folder).ok())
        .map(text)
        .unwrap_or_default();
    Ok(LocalFile {
        track: track(&id, &at, row.get("modified")?, &info),
        path,
        folder,
        dir,
        info,
        error: row.get("error")?,
    })
}

fn unreadable(error: impl std::fmt::Display) -> AppError {
    AppError::new(Code::Parse, error.to_string())
}

fn open(path: &Path) -> Result<TaggedFile> {
    // By what is in the file: the name may lie.
    Probe::open(path)
        .map_err(unreadable)?
        .guess_file_type()?
        .read()
        .map_err(unreadable)
}

fn mime(path: &Path, kind: FileType) -> Result<String> {
    Ok(match kind {
        FileType::Mpeg => "audio/mpeg".into(),
        FileType::Flac => "audio/flac".into(),
        FileType::Wav => "audio/wav".into(),
        FileType::Mp4 => {
            let mut file = std::fs::File::open(path)?;
            let mp4 = lofty::mp4::Mp4File::read_from(&mut file, Default::default())
                .map_err(unreadable)?;
            match mp4.properties().codec() {
                Some(lofty::mp4::Mp4Codec::ALAC) => "audio/mp4; codecs=\"alac\"".into(),
                _ => "audio/mp4; codecs=\"mp4a.40.2\"".into(),
            }
        }
        other => return Err(unreadable(format!("Not a format Kumo plays: {other:?}"))),
    })
}

fn filled(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn folder_picture(path: &Path) -> Option<PathBuf> {
    let dir = path.parent()?;
    PICTURES
        .iter()
        .map(|name| dir.join(name))
        .find(|p| p.is_file())
}

/// Reads a file's tags. What they leave out comes from the file's name.
pub fn read(path: &Path) -> Result<Info> {
    let file = open(path)?;
    let duration = file.properties().duration();
    if duration.is_zero() {
        return Err(unreadable("No audio in the file"));
    }
    let empty = Tag::new(file.primary_tag_type());
    let tag = file
        .primary_tag()
        .or_else(|| file.first_tag())
        .unwrap_or(&empty);
    let artists = tag
        .get_strings(ItemKey::TrackArtist)
        .flat_map(|value| value.split(';'))
        .filter_map(|name| filled(Some(name)))
        .collect();
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
    Ok(Info {
        title: filled(tag.title().as_deref()).or(stem).unwrap_or_default(),
        artists,
        album: filled(tag.album().as_deref()),
        album_artist: filled(tag.get_string(ItemKey::AlbumArtist)),
        year: tag.date().map(|d| d.year).filter(|y| *y > 0),
        genre: filled(tag.genre().as_deref()),
        track_no: tag.track(),
        disc_no: tag.disk(),
        duration_sec: duration.as_secs_f64().round() as u32,
        mime: mime(path, file.file_type())?,
        cover: !tag.pictures().is_empty() || folder_picture(path).is_some(),
    })
}

/// The picture in the file, else the one beside it.
pub fn picture(path: &Path) -> Result<Option<Vec<u8>>> {
    let file = open(path)?;
    let own = file.tags().iter().find_map(|tag| {
        tag.get_picture_type(PictureType::CoverFront)
            .or_else(|| tag.pictures().first())
    });
    if let Some(picture) = own {
        return Ok(Some(picture.data().to_vec()));
    }
    Ok(match folder_picture(path) {
        Some(path) => Some(std::fs::read(path)?),
        None => None,
    })
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    /// Another picture; absent keeps the one there is.
    pub cover: Option<Vec<u8>>,
    pub remove_cover: bool,
}

fn apply(tag: &mut Tag, edit: &Edit) {
    let text = |value: &Option<String>| filled(value.as_deref());
    tag.set_title(edit.title.trim().to_string());
    let artists: Vec<&str> = edit
        .artists
        .iter()
        .map(|a| a.trim())
        .filter(|a| !a.is_empty())
        .collect();
    tag.remove_key(ItemKey::TrackArtist);
    if !artists.is_empty() {
        tag.set_artist(artists.join("; "));
    }
    for (value, key) in [
        (text(&edit.album), ItemKey::AlbumTitle),
        (text(&edit.album_artist), ItemKey::AlbumArtist),
        (text(&edit.genre), ItemKey::Genre),
    ] {
        tag.remove_key(key);
        if let Some(value) = value {
            tag.insert_text(key, value);
        }
    }
    // A full date stays when its year was not changed.
    match edit.year {
        Some(year) if tag.date().map(|d| d.year) != Some(year) => tag.set_date(Timestamp {
            year,
            ..Default::default()
        }),
        Some(_) => {}
        None => tag.remove_date(),
    }
    match edit.track_no {
        Some(n) => tag.set_track(n),
        None => tag.remove_track(),
    }
    match edit.disc_no {
        Some(n) => tag.set_disk(n),
        None => tag.remove_disk(),
    }
}

/// Writes the tags into a copy, checks it, and only then puts it in the file's place.
pub fn write(path: &Path, edit: &Edit) -> Result<()> {
    if edit.title.trim().is_empty() {
        return Err(AppError::new(Code::InvalidInput, "The title is empty"));
    }
    let name = path
        .file_name()
        .ok_or_else(|| AppError::new(Code::InvalidInput, "Not a file"))?;
    let draft = path.with_file_name(format!("{DRAFT}{}", name.to_string_lossy()));
    let result = write_draft(path, &draft, edit).and_then(|()| replace(&draft, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    result
}

fn write_draft(path: &Path, draft: &Path, edit: &Edit) -> Result<()> {
    std::fs::copy(path, draft)?;
    let mut file = open(draft)?;
    let before = file.properties().duration();
    let kind = file.primary_tag_type();
    if file.primary_tag().is_none() {
        // What another kind of tag says is carried over.
        let mut tag = file.first_tag().cloned().unwrap_or_else(|| Tag::new(kind));
        tag.re_map(kind);
        file.insert_tag(tag);
    }
    let kinds: Vec<_> = file.tags().iter().map(Tag::tag_type).collect();
    for kind in kinds {
        if let Some(tag) = file.tag_mut(kind) {
            apply(tag, edit);
        }
    }
    if let Some(tag) = file.primary_tag_mut() {
        if edit.remove_cover || edit.cover.is_some() {
            while tag.picture_count() > 0 {
                tag.remove_picture(0);
            }
        }
        if let Some(bytes) = &edit.cover {
            let mut picture = Picture::from_reader(&mut bytes.as_slice())
                .map_err(|_| AppError::new(Code::InvalidInput, "Not a picture"))?;
            picture.set_pic_type(PictureType::CoverFront);
            tag.push_picture(picture);
        }
    }
    file.save_to_path(draft, WriteOptions::default())
        .map_err(unreadable)?;
    // The audio must have come through whole.
    let after = open(draft)?.properties().duration();
    if after.abs_diff(before) > Duration::from_millis(100)
        || read(draft)?.title != edit.title.trim()
    {
        return Err(AppError::new(Code::Internal, "The tags were not written"));
    }
    std::fs::OpenOptions::new()
        .write(true)
        .open(draft)?
        .sync_all()?;
    Ok(())
}

/// Windows refuses while another program, or Kumo itself, reads the file.
fn replace(draft: &Path, path: &Path) -> Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::rename(draft, path) {
            Ok(()) => return Ok(()),
            Err(e) if tries == 5 => return Err(e.into()),
            Err(_) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

/// The music files under `dir`. What cannot be listed is passed over.
fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return tracing::warn!("a music folder could not be listed");
    };
    for entry in entries.flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        // Not through links: they can lead out of the folder, or round in circles.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        if kind.is_dir() {
            walk(&path, found);
        } else if kind.is_file() && wanted(&path) {
            found.push(path);
        }
    }
}

fn wanted(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

fn stamp(path: &Path) -> Option<(u64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((meta.len(), modified.as_millis() as i64))
}

struct Known {
    id: String,
    size: u64,
    modified: i64,
}

impl LibraryRepo {
    pub fn local_folders(&self) -> Result<Vec<PathBuf>> {
        let db = self.db();
        let mut statement = db.prepare("SELECT path FROM local_folders ORDER BY path")?;
        let rows = statement
            .query_map([], |r| r.get::<_, String>(0).map(PathBuf::from))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn add_local_folder(&self, folder: &Path) -> Result<()> {
        if !folder.is_dir() {
            return Err(AppError::new(Code::InvalidInput, "Not a folder"));
        }
        let folders = self.local_folders()?;
        if folders.iter().any(|f| folder.starts_with(f)) {
            return Ok(());
        }
        let db = self.db();
        // The new one takes in those that are inside it.
        for inner in folders.iter().filter(|f| f.starts_with(folder)) {
            db.execute("DELETE FROM local_folders WHERE path = ?1", [text(inner)])?;
            db.execute(
                "UPDATE local_files SET folder = ?2 WHERE folder = ?1",
                [text(inner), text(folder)],
            )?;
        }
        db.execute("INSERT INTO local_folders VALUES (?1)", [text(folder)])?;
        Ok(())
    }

    pub fn remove_local_folder(&self, folder: &Path) -> Result<()> {
        let db = self.db();
        db.execute("DELETE FROM local_folders WHERE path = ?1", [text(folder)])?;
        db.execute("DELETE FROM local_files WHERE folder = ?1", [text(folder)])?;
        Ok(())
    }

    pub fn local_files(&self) -> Result<Vec<LocalFile>> {
        let db = self.db();
        let mut statement = db.prepare("SELECT * FROM local_files ORDER BY path")?;
        let rows = statement
            .query_map([], file_from)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn local_file(&self, id: &str) -> Result<Option<LocalFile>> {
        Ok(self
            .db()
            .query_row("SELECT * FROM local_files WHERE id = ?1", [id], file_from)
            .optional()?)
    }

    /// The file of a Track, only while it is in a folder the user added.
    pub fn local_path(&self, id: &str) -> Result<Option<OnDisk>> {
        let Some(file) = self.local_file(id)?.filter(|f| f.error.is_none()) else {
            return Ok(None);
        };
        let Ok(path) = std::fs::canonicalize(&file.path) else {
            return Ok(None);
        };
        let inside = self
            .local_folders()?
            .iter()
            .filter_map(|folder| std::fs::canonicalize(folder).ok())
            .any(|folder| path.starts_with(folder));
        Ok(inside.then_some(OnDisk {
            path,
            mime: file.info.mime,
        }))
    }

    fn known_files(&self, folder: &Path) -> Result<HashMap<String, Known>> {
        let db = self.db();
        let mut statement =
            db.prepare("SELECT path, id, size, modified FROM local_files WHERE folder = ?1")?;
        let rows = statement
            .query_map([text(folder)], |r| {
                Ok((
                    r.get(0)?,
                    Known {
                        id: r.get(1)?,
                        size: r.get(2)?,
                        modified: r.get(3)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Reads one file again and writes down what it says, also where playlists hold it.
    pub fn refresh_local(&self, folder: &Path, path: &Path, id: &str) -> Result<bool> {
        let Some((size, modified)) = stamp(path) else {
            return Ok(false);
        };
        let (info, error) = match read(path) {
            Ok(info) => (info, None),
            Err(e) => (Info::default(), Some(e.message)),
        };
        let json = serde_json::to_string(&info).map_err(unreadable)?;
        let db = self.db();
        // The file may have been found under another id before it was moved.
        db.execute(
            "DELETE FROM local_files WHERE path = ?1 AND id != ?2",
            params![text(path), id],
        )?;
        db.execute(
            "INSERT OR REPLACE INTO local_files VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, text(path), text(folder), size, modified, error, json],
        )?;
        if error.is_none() {
            let t = track(id, path, modified, &info);
            for table in ["tracks", "history_tracks"] {
                db.execute(
                    &format!(
                        "UPDATE {table} SET title = ?2, artists_json = ?3, album_title = ?4,
                            album_browse_id = ?5, duration_sec = ?6, thumbnail_url = ?7
                         WHERE video_id = ?1"
                    ),
                    params![
                        id,
                        t.title,
                        serde_json::to_string(&t.artists).unwrap_or_else(|_| "[]".into()),
                        t.album.as_ref().map(|a| &a.title),
                        t.album.as_ref().and_then(|a| a.browse_id.as_ref()),
                        t.duration_sec,
                        t.thumbnail_url,
                    ],
                )?;
            }
        }
        Ok(error.is_none())
    }

    /// Brings what is known of `folder` in line with what is there. A folder that is away,
    /// as on a drive that was pulled out, keeps what is known.
    pub fn scan_local(&self, folder: &Path) -> Result<Scan> {
        if std::fs::read_dir(folder).is_err() {
            return Ok(Scan::default());
        }
        let mut found = Vec::new();
        walk(folder, &mut found);
        let known = self.known_files(folder)?;
        let there: HashSet<String> = found.iter().map(|p| text(p)).collect();
        // A file gone from one place and new in another with its very size and time was
        // moved, and keeps its id, so playlists and history still know it.
        let mut gone: HashMap<(u64, i64), String> = known
            .iter()
            .filter(|(path, _)| !there.contains(*path))
            .map(|(_, k)| ((k.size, k.modified), k.id.clone()))
            .collect();
        let mut scan = Scan {
            found: found.len(),
            ..Default::default()
        };
        for path in &found {
            let Some(stamp) = stamp(path) else { continue };
            let old = known.get(&text(path));
            if old.is_some_and(|k| (k.size, k.modified) == stamp) {
                continue;
            }
            let id = old
                .map(|k| k.id.clone())
                .or_else(|| gone.remove(&stamp))
                .unwrap_or_else(|| format!("local:{}", hash(&text(path))));
            scan.changed += 1;
            if !self.refresh_local(folder, path, &id)? {
                scan.failed += 1;
            }
        }
        let db = self.db();
        for path in known.keys().filter(|path| !there.contains(*path)) {
            scan.changed += db.execute("DELETE FROM local_files WHERE path = ?1", [path])?;
        }
        Ok(scan)
    }

    /// Tracks in the Library, of any origin, and local files that `query` names.
    pub fn search_own(&self, query: &str) -> Result<Vec<Track>> {
        let words: Vec<String> = query.split_whitespace().map(plain).collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let mut tracks = {
            let db = self.db();
            let mut statement = db.prepare("SELECT * FROM tracks")?;
            let rows = statement
                .query_map([], crate::library::track_from)?
                .collect::<rusqlite::Result<Vec<Track>>>()?;
            rows
        };
        let kept: HashSet<String> = tracks.iter().map(|t| t.video_id.clone()).collect();
        tracks.extend(
            self.local_files()?
                .into_iter()
                .filter(|f| f.error.is_none() && !kept.contains(&f.track.video_id))
                .map(|f| f.track),
        );
        tracks.retain(|t| {
            let album = t.album.as_ref().map_or("", |a| a.title.as_str());
            let all = plain(&format!("{} {} {album}", t.title, t.artists.join(" ")));
            words.iter().all(|word| all.contains(word))
        });
        tracks.sort_by_key(|t| {
            let title = plain(&t.title);
            (!title.starts_with(&words[0]), title)
        });
        tracks.truncate(50);
        Ok(tracks)
    }
}

/// Lower case and without the marks of Vietnamese and other Latin letters, so "em cua
/// ngay hom qua" finds the song.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à'..='å' | 'ă' | 'ạ'..='ặ' => 'a',
            'è'..='ë' | 'ẹ'..='ệ' => 'e',
            'ì'..='ï' | 'ĩ' | 'ỉ'..='ị' => 'i',
            'ò'..='ö' | 'ơ' | 'ọ'..='ợ' => 'o',
            'ù'..='ü' | 'ũ' | 'ư' | 'ụ'..='ự' => 'u',
            'ý' | 'ÿ' | 'ỳ'..='ỹ' => 'y',
            'đ' => 'd',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MP3: &[u8] = include_bytes!("../tests/fixtures/audio/local.mp3");
    const FLAC: &[u8] = include_bytes!("../tests/fixtures/audio/local.flac");
    const AAC: &[u8] = include_bytes!("../tests/fixtures/audio/local.m4a");
    const ALAC: &[u8] = include_bytes!("../tests/fixtures/audio/local-alac.m4a");
    const WAV: &[u8] = include_bytes!("../tests/fixtures/audio/local.wav");
    const PNG: &[u8] = include_bytes!("../icons/32x32.png");

    struct Rig {
        dir: tempfile::TempDir,
        library: LibraryRepo,
    }

    impl Rig {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let library = LibraryRepo::open(&dir.path().join("kumo.db")).unwrap();
            let rig = Self { dir, library };
            std::fs::create_dir_all(rig.music().join("Album")).unwrap();
            rig.library.add_local_folder(&rig.music()).unwrap();
            rig
        }

        fn music(&self) -> PathBuf {
            self.dir.path().join("Music")
        }

        fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.music().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        }

        fn scan(&self) -> Scan {
            self.library.scan_local(&self.music()).unwrap()
        }

        fn file(&self, name: &str) -> LocalFile {
            // As paths: Windows takes both kinds of slash.
            let path = self.music().join(name);
            let files = self.library.local_files().unwrap();
            files
                .into_iter()
                .find(|f| Path::new(&f.path) == path)
                .unwrap()
        }
    }

    #[test]
    fn finds_every_format_and_passes_over_broken_files() {
        let rig = Rig::new();
        rig.put("Album/a.mp3", MP3);
        rig.put("b.FLAC", FLAC);
        rig.put("c.m4a", AAC);
        rig.put("d.m4a", ALAC);
        rig.put("e.wav", WAV);
        rig.put("f.wma", b"no");
        rig.put("g.mp3", b"not music at all");
        let scan = rig.scan();
        assert_eq!((scan.found, scan.changed, scan.failed), (6, 6, 1));
        let mp3 = rig.file("Album/a.mp3");
        assert_eq!(mp3.dir, "Album");
        assert_eq!(mp3.track.title, "Three steps");
        assert_eq!(mp3.track.artists, ["Kumo"]);
        assert_eq!(mp3.track.duration_sec, 3);
        assert_eq!((mp3.info.year, mp3.info.track_no), (Some(2024), Some(2)));
        assert!(mp3.track.thumbnail_url.is_some());
        assert!(picture(Path::new(&mp3.path)).unwrap().is_some());
        // Without tags, the file's name.
        assert_eq!(rig.file("e.wav").track.title, "e");
        let mimes: Vec<_> = ["b.FLAC", "c.m4a", "d.m4a", "e.wav"]
            .iter()
            .map(|name| rig.file(name).info.mime)
            .collect();
        assert_eq!(
            mimes,
            [
                "audio/flac",
                "audio/mp4; codecs=\"mp4a.40.2\"",
                "audio/mp4; codecs=\"alac\"",
                "audio/wav"
            ]
        );
        let broken = rig.file("g.mp3");
        assert!(broken.error.is_some());
        assert!(rig
            .library
            .local_path(&broken.track.video_id)
            .unwrap()
            .is_none());
        assert_eq!(rig.scan().changed, 0);
    }

    #[test]
    fn follows_changes_and_keeps_the_id_of_a_moved_file() {
        let rig = Rig::new();
        let old = rig.put("a.mp3", MP3);
        rig.put("b.flac", FLAC);
        rig.scan();
        let id = rig.file("a.mp3").track.video_id;
        std::fs::rename(&old, rig.music().join("Album/moved.mp3")).unwrap();
        std::fs::remove_file(rig.music().join("b.flac")).unwrap();
        rig.scan();
        assert_eq!(rig.file("Album/moved.mp3").track.video_id, id);
        assert_eq!(rig.library.local_files().unwrap().len(), 1);
        // The drive is pulled out: nothing is forgotten.
        std::fs::rename(rig.music(), rig.dir.path().join("Away")).unwrap();
        rig.scan();
        assert_eq!(rig.library.local_files().unwrap().len(), 1);
        assert!(rig.library.local_path(&id).unwrap().is_none());
    }

    #[test]
    fn only_files_in_an_added_folder_are_served() {
        let rig = Rig::new();
        rig.put("a.mp3", MP3);
        rig.scan();
        let id = rig.file("a.mp3").track.video_id;
        assert!(rig.library.local_path(&id).unwrap().is_some());
        // A row that points elsewhere, however it got there, is not followed.
        let outside = rig.dir.path().join("secret.mp3");
        std::fs::write(&outside, MP3).unwrap();
        let sly = rig.music().join("../secret.mp3");
        for path in [text(&outside), text(&sly)] {
            rig.library
                .db()
                .execute("UPDATE local_files SET path = ?1", [path])
                .unwrap();
            assert!(rig.library.local_path(&id).unwrap().is_none());
        }
        rig.library.remove_local_folder(&rig.music()).unwrap();
        assert!(rig.library.local_files().unwrap().is_empty());
    }

    #[test]
    fn a_folder_takes_in_the_ones_inside_it() {
        let rig = Rig::new();
        rig.library
            .add_local_folder(&rig.music().join("Album"))
            .unwrap();
        assert_eq!(rig.library.local_folders().unwrap(), [rig.music()]);
        rig.library.add_local_folder(rig.dir.path()).unwrap();
        assert_eq!(rig.library.local_folders().unwrap(), [rig.dir.path()]);
        assert!(rig.library.add_local_folder(Path::new("nowhere")).is_err());
    }

    fn edit() -> Edit {
        Edit {
            title: "Đi về nhà".into(),
            artists: vec!["Đen".into(), "JustaTee".into()],
            album: Some("Ai".into()),
            album_artist: Some("Đen".into()),
            year: Some(2020),
            genre: Some("Rap".into()),
            track_no: Some(7),
            disc_no: Some(1),
            cover: Some(PNG.to_vec()),
            remove_cover: false,
        }
    }

    #[test]
    fn edits_the_tags_of_every_format() {
        let rig = Rig::new();
        for (name, bytes) in [
            ("a.mp3", MP3),
            ("b.flac", FLAC),
            ("c.m4a", AAC),
            ("d.m4a", ALAC),
            ("e.wav", WAV),
        ] {
            let path = rig.put(name, bytes);
            write(&path, &edit()).unwrap();
            let info = read(&path).unwrap();
            assert_eq!(info.title, "Đi về nhà", "{name}");
            assert_eq!(info.artists, ["Đen", "JustaTee"], "{name}");
            assert_eq!(info.album_artist.as_deref(), Some("Đen"), "{name}");
            assert_eq!(
                (info.year, info.track_no, info.disc_no, info.duration_sec),
                (Some(2020), Some(7), Some(1), 3),
                "{name}"
            );
            assert_eq!(picture(&path).unwrap().unwrap(), PNG, "{name}");
            let bare = Edit {
                title: "x".into(),
                remove_cover: true,
                ..Default::default()
            };
            write(&path, &bare).unwrap();
            let info = read(&path).unwrap();
            assert_eq!((info.album, info.year, info.cover), (None, None, false));
        }
        assert_eq!(std::fs::read_dir(rig.music()).unwrap().count(), 6);
    }

    #[test]
    fn a_failed_edit_leaves_the_file_as_it_was() {
        let rig = Rig::new();
        let path = rig.put("a.mp3", MP3);
        for bad in [
            Edit {
                cover: Some(b"not a picture".to_vec()),
                ..edit()
            },
            Edit {
                title: " ".into(),
                ..edit()
            },
        ] {
            assert!(write(&path, &bad).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), MP3);
        }
        assert_eq!(std::fs::read_dir(rig.music()).unwrap().count(), 2);
    }

    #[test]
    fn an_edit_reaches_playlists_and_search() {
        let rig = Rig::new();
        let path = rig.put("a.mp3", MP3);
        rig.scan();
        let track = rig.file("a.mp3").track;
        rig.library.toggle_liked(&track).unwrap();
        write(&path, &edit()).unwrap();
        rig.library
            .refresh_local(&rig.music(), &path, &track.video_id)
            .unwrap();
        assert_eq!(rig.library.liked().unwrap()[0].title, "Đi về nhà");
        let found = rig.library.search_own("di ve justatee").unwrap();
        assert_eq!(found.len(), 1);
        assert!(rig.library.search_own("three steps").unwrap().is_empty());
        assert!(rig.library.search_own("  ").unwrap().is_empty());
    }
}
