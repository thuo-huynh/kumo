//! "About this song": what Genius writes about it and the songs it is made from, or that are
//! made from it. MusicBrainz is asked for those when Genius names none. Both learn the title
//! and the artist, so this only runs when the user opens it.
//!
//! Genius is read the way its own web page reads it, without an agreement: it may change any day.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, Code, Result};
use crate::import::{bare, plain};
use crate::lyrics::bare_title;
use crate::model::Track;
use crate::musicbrainz;

/// A famous song has hundreds of covers.
const MOST_OF_A_KIND: usize = 12;
/// Two recordings of a song are taken for one when they are this close, in milliseconds.
const SAME_LENGTH_MS: i64 = 10_000;

/// What the other song is to this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Samples,
    SampledIn,
    Interpolates,
    InterpolatedBy,
    CoverOf,
    CoveredBy,
    RemixOf,
    RemixedBy,
    LiveVersionOf,
    PerformedLiveAs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Related {
    pub kind: Kind,
    pub title: String,
    pub artists: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Genius,
    MusicBrainz,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    pub description: Option<String>,
    /// The page of the song on Genius.
    pub url: Option<String>,
    pub related: Vec<Related>,
    /// Who named the related songs.
    pub related_from: Option<Source>,
}

impl About {
    pub fn is_empty(&self) -> bool {
        self.description.is_none() && self.related.is_empty()
    }
}

/// The two services; faked in tests.
#[async_trait]
pub trait Web: Send + Sync {
    async fn genius(&self, url: &url::Url) -> Result<Vec<u8>>;
    async fn musicbrainz(&self, url: &url::Url) -> Result<Vec<u8>>;
}

pub struct Live(pub reqwest::Client);

#[async_trait]
impl Web for Live {
    async fn genius(&self, url: &url::Url) -> Result<Vec<u8>> {
        let network = |e: reqwest::Error| AppError::new(Code::Network, e.to_string());
        let response = self
            .0
            .get(url.as_str())
            .header("User-Agent", concat!("Kumo/", env!("CARGO_PKG_VERSION")))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(network)?;
        Ok(response.bytes().await.map_err(network)?.to_vec())
    }

    async fn musicbrainz(&self, url: &url::Url) -> Result<Vec<u8>> {
        let answer = musicbrainz::get(&self.0, url).await;
        // Several are asked in a row.
        tokio::time::sleep(musicbrainz::PAUSE).await;
        answer
    }
}

fn read(json: &[u8]) -> Result<Value> {
    serde_json::from_slice(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().trim().to_string()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn same(a: &str, b: &str) -> bool {
    let (a, b) = (bare(&plain(a)), bare(&plain(b)));
    !a.is_empty() && a == b
}

/// Whether any of the Track's artists is among `names`, which may be one string for several.
fn by(track: &Track, names: &str) -> bool {
    let names = format!(" {} ", bare(&plain(&names.replace(['(', ')'], " "))));
    track.artists.iter().any(|artist| {
        let artist = bare(&plain(artist));
        !artist.is_empty() && names.contains(&format!(" {artist} "))
    })
}

/// The id of the song in Genius's answer to a search.
fn genius_hit(answer: &Value, track: &Track) -> Option<u64> {
    list(&answer["response"]["sections"])
        .iter()
        .flat_map(|section| list(&section["hits"]))
        .map(|hit| &hit["result"])
        .find(|song| {
            same(&text(&song["title"]), bare_title(&track.title))
                && by(track, &text(&song["artist_names"]))
        })
        .and_then(|song| song["id"].as_u64())
}

fn genius_song(answer: &Value) -> About {
    let song = &answer["response"]["song"];
    // Genius writes "?" where nobody has written anything.
    let description = Some(text(&song["description"]["plain"])).filter(|d| d.len() > 1);
    let mut related = Vec::new();
    for relation in list(&song["song_relationships"]) {
        let kind = ["relationship_type", "type"]
            .iter()
            .find_map(|key| serde_json::from_value::<Kind>(relation[key].clone()).ok());
        // Translations and whatever comes later are left out.
        let Some(kind) = kind else { continue };
        for other in list(&relation["songs"]).iter().take(MOST_OF_A_KIND) {
            let artist = Some(text(&other["primary_artist"]["name"]))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| text(&other["artist_names"]));
            add(&mut related, kind, text(&other["title"]), vec![artist]);
        }
    }
    let url = Some(text(&song["url"])).filter(|u| u.starts_with("https://genius.com/"));
    About {
        description,
        url,
        related_from: (!related.is_empty()).then_some(Source::Genius),
        related,
    }
}

/// Once each, however many recordings of it there are.
fn add(related: &mut Vec<Related>, kind: Kind, title: String, artists: Vec<String>) {
    let artists: Vec<String> = artists.into_iter().filter(|a| !a.is_empty()).collect();
    let known = |r: &Related| r.kind == kind && same(&r.title, &title) && r.artists == artists;
    if title.is_empty()
        || related.iter().any(known)
        || related.iter().filter(|r| r.kind == kind).count() >= MOST_OF_A_KIND
    {
        return;
    }
    related.push(Related {
        kind,
        title,
        artists,
    });
}

async fn from_genius(web: &dyn Web, track: &Track) -> Result<About> {
    let artist = track.artists.first().map(String::as_str).unwrap_or("");
    let mut search = url::Url::parse("https://genius.com/api/search/song").expect("constant");
    search
        .query_pairs_mut()
        .append_pair("q", &format!("{} {artist}", bare_title(&track.title)));
    let Some(id) = genius_hit(&read(&web.genius(&search).await?)?, track) else {
        return Ok(About::default());
    };
    let song = url::Url::parse(&format!(
        "https://genius.com/api/songs/{id}?text_format=plain"
    ))
    .expect("a number");
    Ok(genius_song(&read(&web.genius(&song).await?)?))
}

fn credited(entry: &Value) -> Vec<String> {
    let names = list(&entry["artist-credit"]).iter();
    names.map(|a| text(&a["name"])).collect()
}

/// The recording in MusicBrainz's answer to a search that is most likely this one.
fn recording(answer: &Value, track: &Track) -> Option<String> {
    let wanted = i64::from(track.duration_sec) * 1000;
    let off = |r: &Value| match r["length"].as_i64() {
        Some(length) if wanted > 0 => (length - wanted).abs(),
        _ => SAME_LENGTH_MS,
    };
    list(&answer["recordings"])
        .iter()
        .filter(|r| {
            same(&text(&r["title"]), bare_title(&track.title)) && by(track, &credited(r).join(" "))
        })
        .min_by_key(|r| (!text(&r["disambiguation"]).is_empty(), off(r)))
        .map(|r| text(&r["id"]))
}

/// The songs a recording is tied to, and the works it performs with whether as a cover.
fn ties(answer: &Value) -> (Vec<Related>, Option<(String, bool)>) {
    let mut related = Vec::new();
    let mut work = None;
    for relation in list(&answer["relations"]) {
        let forward = relation["direction"] == "forward";
        let kind = match (relation["type"].as_str().unwrap_or(""), forward) {
            ("samples material", true) => Kind::Samples,
            ("samples material", false) => Kind::SampledIn,
            ("remix", true) => Kind::RemixOf,
            ("remix", false) => Kind::RemixedBy,
            ("performance", _) if work.is_none() => {
                let cover = list(&relation["attributes"]).iter().any(|a| a == "cover");
                work = Some((text(&relation["work"]["id"]), cover));
                continue;
            }
            _ => continue,
        };
        let other = &relation["recording"];
        add(&mut related, kind, text(&other["title"]), credited(other));
    }
    (related, work.filter(|(id, _)| !id.is_empty()))
}

/// Who else recorded the work: its covers, or, for a cover, the original.
fn versions(related: &mut Vec<Related>, answer: &Value, track: &Track, cover: bool) {
    for relation in list(&answer["relations"]) {
        if relation["type"] != "performance" {
            continue;
        }
        let other = &relation["recording"];
        let (title, artists) = (text(&other["title"]), credited(other));
        if by(track, &artists.join(" ")) {
            continue;
        }
        let said = |what: &str| list(&relation["attributes"]).iter().any(|a| a == what);
        if said("cover") {
            add(related, Kind::CoveredBy, title, artists);
        } else if cover && !said("live") && !related.iter().any(|r| r.kind == Kind::CoverOf) {
            add(related, Kind::CoverOf, title, artists);
        }
    }
    // The other covers of what is a cover itself say nothing about it.
    if cover {
        related.retain(|r| r.kind != Kind::CoveredBy);
    }
}

async fn from_musicbrainz(web: &dyn Web, track: &Track) -> Result<Vec<Related>> {
    let artist = track.artists.first().map(String::as_str).unwrap_or("");
    let query = format!(
        "recording:{} AND artist:{}",
        musicbrainz::quoted(bare_title(&track.title)),
        musicbrainz::quoted(artist)
    );
    let search = musicbrainz::address("recording/", &[("query", &query), ("limit", "25")]);
    let Some(id) = recording(&read(&web.musicbrainz(&search).await?)?, track) else {
        return Ok(Vec::new());
    };
    let look_up = musicbrainz::address(
        &format!("recording/{id}"),
        &[("inc", "recording-rels+work-rels+artist-credits")],
    );
    let (mut related, work) = ties(&read(&web.musicbrainz(&look_up).await?)?);
    if let Some((id, cover)) = work {
        let look_up = musicbrainz::address(
            &format!("work/{id}"),
            &[("inc", "recording-rels+artist-credits")],
        );
        let answer = read(&web.musicbrainz(&look_up).await?)?;
        versions(&mut related, &answer, track, cover);
    }
    Ok(related)
}

/// The second value says whether everyone asked has answered, so that it is worth keeping.
pub async fn find(web: &dyn Web, track: &Track) -> Result<(About, bool)> {
    let genius = from_genius(web, track).await;
    if let Err(e) = &genius {
        tracing::warn!("Genius: {e}");
    }
    if let Ok(about) = &genius {
        if !about.related.is_empty() {
            return Ok((about.clone(), true));
        }
    }
    match (genius, from_musicbrainz(web, track).await) {
        (genius, Ok(related)) => {
            let whole = genius.is_ok();
            let failure = genius.as_ref().err().cloned();
            let mut about = genius.unwrap_or_default();
            about.related_from = (!related.is_empty()).then_some(Source::MusicBrainz);
            about.related = related;
            match failure {
                Some(e) if about.is_empty() => Err(e),
                _ => Ok((about, whole)),
            }
        }
        (Ok(about), Err(e)) if about.is_empty() => Err(e),
        (Ok(about), Err(_)) => Ok((about, false)),
        (Err(e), Err(_)) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn track() -> Track {
        Track {
            video_id: "a".into(),
            title: "Đêm Dài (Official Video)".into(),
            artists: vec!["Ann".into(), "Bo".into()],
            artist_id: None,
            album: None,
            duration_sec: 200,
            thumbnail_url: None,
            explicit: false,
        }
    }

    #[derive(Default)]
    struct Fake {
        search: Option<Value>,
        song: Value,
        recordings: Option<Value>,
        recording: Value,
        work: Value,
    }

    #[async_trait]
    impl Web for Fake {
        async fn genius(&self, url: &url::Url) -> Result<Vec<u8>> {
            let down = AppError::new(Code::Network, "down");
            let search = self.search.clone().ok_or(down)?;
            Ok(match url.path() {
                "/api/search/song" => search,
                "/api/songs/7" => self.song.clone(),
                other => panic!("{other}"),
            }
            .to_string()
            .into_bytes())
        }

        async fn musicbrainz(&self, url: &url::Url) -> Result<Vec<u8>> {
            let down = AppError::new(Code::Network, "busy");
            let recordings = self.recordings.clone().ok_or(down)?;
            Ok(match url.path() {
                "/ws/2/recording/" => recordings,
                "/ws/2/recording/r2" => self.recording.clone(),
                "/ws/2/work/w1" => self.work.clone(),
                other => panic!("{other}"),
            }
            .to_string()
            .into_bytes())
        }
    }

    fn searched() -> Option<Value> {
        Some(json!({ "response": { "sections": [{ "hits": [
            { "result": { "id": 5, "title": "Đêm Dài", "artist_names": "Annette" } },
            { "result": { "id": 7, "title": "Dem Dai", "artist_names": "Cy (Ft. Ann)" } },
        ] }] } }))
    }

    fn busy() -> Fake {
        let by = |name: &str| json!([{ "name": name }]);
        Fake {
            recordings: Some(json!({ "recordings": [
                { "id": "r1", "title": "Đêm dài", "length": 300_000, "artist-credit": by("Ann") },
                { "id": "r3", "title": "Đêm dài", "length": 200_000, "disambiguation": "live", "artist-credit": by("Ann") },
                { "id": "r2", "title": "Đêm dài", "length": 201_000, "artist-credit": by("Ann") },
            ] })),
            recording: json!({ "relations": [
                { "type": "samples material", "direction": "forward", "attributes": [], "recording": { "title": "Old", "artist-credit": by("Di") } },
                { "type": "samples material", "direction": "backward", "attributes": [], "recording": { "title": "New", "artist-credit": by("Ed") } },
                { "type": "mashes up", "direction": "backward", "attributes": [], "recording": { "title": "Mash", "artist-credit": by("Flo") } },
                { "type": "performance", "direction": "forward", "attributes": [], "work": { "id": "w1" } },
            ] }),
            work: json!({ "relations": [
                { "type": "performance", "attributes": ["live"], "recording": { "title": "Đêm dài", "artist-credit": by("Ann") } },
                { "type": "performance", "attributes": ["cover"], "recording": { "title": "Đêm dài", "artist-credit": by("Gus") } },
                { "type": "performance", "attributes": ["cover", "live"], "recording": { "title": "Đêm dài", "artist-credit": by("Gus") } },
                { "type": "performance", "attributes": [], "recording": { "title": "Đêm dài", "artist-credit": by("Hal") } },
            ] }),
            ..Fake::default()
        }
    }

    fn named(about: &About) -> Vec<(Kind, &str)> {
        let names = about.related.iter();
        names.map(|r| (r.kind, r.artists[0].as_str())).collect()
    }

    #[tokio::test]
    async fn genius_says_it_all_and_musicbrainz_is_not_asked() {
        let web = Fake {
            search: searched(),
            song: json!({ "response": { "song": {
                "url": "https://genius.com/x-lyrics",
                "description": { "plain": "A night." },
                "song_relationships": [
                    { "relationship_type": "sampled_in", "songs": [{ "title": "New", "primary_artist": { "name": "Ed" } }] },
                    { "type": "cover_of", "songs": [{ "title": "Old", "artist_names": "Di" }] },
                    { "relationship_type": "translations", "songs": [{ "title": "Lang", "artist_names": "Genius" }] },
                    { "relationship_type": "samples", "songs": [] },
                ],
            } } }),
            ..Fake::default()
        };
        let (about, whole) = find(&web, &track()).await.unwrap();
        assert!(whole);
        assert_eq!(about.description.as_deref(), Some("A night."));
        assert_eq!(about.related_from, Some(Source::Genius));
        assert_eq!(
            named(&about),
            [(Kind::SampledIn, "Ed"), (Kind::CoverOf, "Di")]
        );
    }

    #[tokio::test]
    async fn musicbrainz_names_the_songs_genius_does_not() {
        let web = Fake {
            search: searched(),
            song: json!({ "response": { "song": { "description": { "plain": "?" }, "song_relationships": [] } } }),
            ..busy()
        };
        let (about, whole) = find(&web, &track()).await.unwrap();
        assert!(whole);
        assert_eq!(about.description, None);
        assert_eq!(about.related_from, Some(Source::MusicBrainz));
        assert_eq!(
            named(&about),
            [
                (Kind::Samples, "Di"),
                (Kind::SampledIn, "Ed"),
                (Kind::CoveredBy, "Gus")
            ]
        );
    }

    #[tokio::test]
    async fn a_cover_leads_to_its_original_and_not_to_other_covers() {
        let mut web = busy();
        web.search = Some(json!({}));
        web.recording["relations"][3]["attributes"] = json!(["cover"]);
        let (about, _) = find(&web, &track()).await.unwrap();
        assert_eq!(named(&about).last(), Some(&(Kind::CoverOf, "Hal")));
        assert!(!about.related.iter().any(|r| r.kind == Kind::CoveredBy));
    }

    #[tokio::test]
    async fn tells_nothing_known_from_nobody_answering() {
        let nothing = Fake {
            search: Some(json!({})),
            recordings: Some(json!({})),
            ..Fake::default()
        };
        let (about, whole) = find(&nothing, &track()).await.unwrap();
        assert!(about.is_empty() && whole);
        let down = find(&Fake::default(), &track()).await.unwrap_err();
        assert_eq!(down.code, Code::Network);
        // Half an answer is shown, but not kept.
        let (about, whole) = find(&busy(), &track()).await.unwrap();
        assert!(!about.is_empty() && !whole);
    }
}
