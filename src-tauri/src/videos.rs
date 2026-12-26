//! The picture that goes with a Track (ADR-0021): whether its video has one, a stream of it
//! without sound, and the official music video of a song that is only audio.

use async_trait::async_trait;
use innertube_rs::Innertube;
use serde::Serialize;

use crate::catalog::{CatalogService, CatalogSource};
use crate::error::{AppError, Code, Result};
use crate::import::plain;
use crate::model::Track;
use crate::stream::{map_error, StreamInfo, Youtube};

/// Enough for Now Playing, at about 1 Mb/s.
const TALLEST: u32 = 720;
/// "Art track": the song with its cover standing still.
const AUDIO_ONLY: &str = "MUSIC_VIDEO_TYPE_ATV";
const OFFICIAL: &str = "MUSIC_VIDEO_TYPE_OMV";
/// Candidates shown to the user, and at most this many looked at closely.
const SHOWN: usize = 6;

/// A video stream on offer: height, type and address.
struct Offer {
    height: u32,
    mime: String,
    bitrate: u64,
    url: String,
}

/// The tallest that fits; H.264 first, as nearly every computer decodes it in hardware.
fn choose(offers: Vec<Offer>) -> Option<Offer> {
    let codec = |o: &Offer| match () {
        () if o.mime.contains("avc1") => 2,
        () if o.mime.contains("vp9") || o.mime.contains("vp09") => 1,
        () => 0,
    };
    offers.into_iter().max_by_key(|o| {
        let fits = o.height <= TALLEST;
        // Of those that are too tall, the least so.
        let height = if fits {
            i64::from(o.height)
        } else {
            -i64::from(o.height)
        };
        (fits, height, codec(o), std::cmp::Reverse(o.bitrate))
    })
}

/// YouTube, asked for pictures instead of sound.
#[derive(Default)]
pub struct Pictures(crate::stream::Live);

#[async_trait]
impl Youtube for Pictures {
    type Session = Innertube;

    async fn connect(&self) -> Result<Innertube> {
        self.0.connect().await
    }

    async fn stream(&self, client: &Innertube, video_id: &str) -> Result<Option<StreamInfo>> {
        let info = client
            .get_basic_info(video_id, None)
            .await
            .map_err(map_error)?;
        let formats = info
            .player_response
            .streaming_data
            .map(|d| d.adaptive_formats);
        let offers = formats
            .into_iter()
            .flatten()
            .filter(|f| f.mime_type.starts_with("video/"))
            .filter_map(|f| {
                Some(Offer {
                    height: f.height?,
                    bitrate: f.bitrate,
                    url: f.url?,
                    mime: f.mime_type,
                })
            })
            .collect();
        let picture =
            choose(offers).ok_or_else(|| AppError::new(Code::NotFound, "This has no picture"))?;
        Ok(Some(StreamInfo {
            url: picture.url,
            mime_type: picture.mime,
            bitrate: Some(picture.bitrate),
            max: None,
        }))
    }

    async fn accepts(&self, url: &str) -> Result<bool> {
        self.0.accepts(url).await
    }
}

/// What finding a music video needs of the Catalog; faked in tests.
#[async_trait]
pub trait Videos: Send + Sync {
    async fn videos(&self, query: &str) -> Result<Vec<Track>>;
    /// YouTube Music's word for what a video is; `None` for any other video.
    async fn kind(&self, video_id: &str) -> Result<Option<String>>;
}

#[async_trait]
impl<S: CatalogSource> Videos for CatalogService<S> {
    async fn videos(&self, query: &str) -> Result<Vec<Track>> {
        CatalogService::videos(self, query).await
    }

    async fn kind(&self, video_id: &str) -> Result<Option<String>> {
        self.video_kind(video_id).await
    }
}

pub async fn has_picture(videos: &dyn Videos, video_id: &str) -> Result<bool> {
    Ok(videos.kind(video_id).await?.as_deref() != Some(AUDIO_ONLY))
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Found {
    /// The official music video, when there is no doubt about it.
    pub sure: Option<Track>,
    /// Others that may be it, for the user to choose from.
    pub others: Vec<Track>,
}

/// Said of the video and not of the song.
const NOISE: [&str; 9] = [
    "official music video",
    "official video",
    "official mv",
    "official m v",
    "music video",
    "official",
    "video",
    "mv",
    "m v",
];

/// "Artist - Song (Official Video)" and "ARTIST | SONG | OFFICIAL MV" both name just the song.
fn names_only(title: &str, song: &str, artists: &[String]) -> bool {
    let song = plain(song);
    if song.is_empty() {
        return false;
    }
    let mut named = false;
    for part in title.split(['|', '｜']).flat_map(|p| p.split(" - ")) {
        let mut part = plain(part);
        for noise in NOISE {
            if let Some(rest) = part.strip_suffix(noise) {
                if rest.is_empty() || rest.ends_with(' ') {
                    part = rest.trim_end().to_string();
                }
            }
        }
        if part == song {
            named = true;
        } else if !part.is_empty() && !artists.iter().any(|a| plain(a) == part) {
            return false;
        }
    }
    named
}

fn same_artist(song: &Track, video: &Track) -> bool {
    if song.artist_id.is_some() && song.artist_id == video.artist_id {
        return true;
    }
    let ours: Vec<_> = song.artists.iter().map(|a| plain(a)).collect();
    video
        .artists
        .iter()
        .map(|a| plain(a))
        .any(|a| !a.is_empty() && ours.contains(&a))
}

/// Brackets are passed over in names, but these in them make it another recording.
fn another_take(song: &str, video: &str) -> bool {
    let (song, video) = (song.to_lowercase(), video.to_lowercase());
    [
        "live",
        "remix",
        "cover",
        "acoustic",
        "lyric",
        "audio",
        "teaser",
        "karaoke",
        "visualizer",
    ]
    .iter()
    .any(|word| {
        let says = |t: &str| {
            t.split(|c: char| !c.is_alphanumeric())
                .any(|w| w.starts_with(word))
        };
        says(&video) && !says(&song)
    })
}

pub async fn find(videos: &dyn Videos, song: &Track) -> Result<Found> {
    let query = format!("{} {}", song.artists.join(" "), song.title);
    let mut others = videos.videos(query.trim()).await?;
    let name = plain(&song.title);
    others.retain(|v| v.video_id != song.video_id && plain(&v.title).contains(&name));
    // Stable, so the Catalog's own order stays within each half.
    others.sort_by_key(|v| !same_artist(song, v));
    others.truncate(SHOWN);
    let fits = |v: &Track| {
        same_artist(song, v)
            && names_only(&v.title, &song.title, &song.artists)
            && !another_take(&song.title, &v.title)
    };
    for at in 0..others.len() {
        let official = fits(&others[at])
            && videos.kind(&others[at].video_id).await?.as_deref() == Some(OFFICIAL);
        if official {
            return Ok(Found {
                sure: Some(others.remove(at)),
                others,
            });
        }
    }
    Ok(Found { sure: None, others })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(height: u32, mime: &str) -> Offer {
        Offer {
            height,
            mime: format!("video/mp4; codecs=\"{mime}\""),
            bitrate: 1,
            url: format!("{mime}{height}"),
        }
    }

    #[test]
    fn a_picture_that_fits_and_is_easy_to_decode() {
        let url = |offers| choose(offers).map(|o| o.url);
        let all = vec![
            offer(1080, "avc1"),
            offer(720, "av01"),
            offer(720, "avc1"),
            offer(720, "vp9"),
            offer(480, "avc1"),
        ];
        assert_eq!(url(all).as_deref(), Some("avc1720"));
        assert_eq!(
            url(vec![offer(2160, "vp9"), offer(1080, "vp9")]).as_deref(),
            Some("vp91080")
        );
        assert_eq!(url(Vec::new()), None);
    }

    #[test]
    fn a_title_that_names_the_song_and_nothing_else() {
        let artists = ["Sơn Tùng M-TP".to_string()];
        for title in [
            "Nơi Này Có Anh",
            "Sơn Tùng M-TP - Nơi Này Có Anh (Official Music Video)",
            "NƠI NÀY CÓ ANH | OFFICIAL MUSIC VIDEO | SƠN TÙNG M-TP",
            "Nơi Này Có Anh Official MV",
        ] {
            assert!(names_only(title, "Nơi Này Có Anh", &artists), "{title}");
        }
        for title in [
            "Nơi Này Có Anh - Ana Cover",
            "Có Anh",
            "Official Music Video",
        ] {
            assert!(!names_only(title, "Nơi Này Có Anh", &artists), "{title}");
        }
        assert!(another_take("Hello", "Hello (Live at the BBC)"));
        assert!(!another_take("Hello (Live)", "Hello (Live)"));
        assert!(!another_take("Hello", "Hello (Official Music Video)"));
    }

    struct Fake(Vec<(Track, Option<&'static str>)>);

    #[async_trait]
    impl Videos for Fake {
        async fn videos(&self, _: &str) -> Result<Vec<Track>> {
            Ok(self.0.iter().map(|(t, _)| t.clone()).collect())
        }
        async fn kind(&self, id: &str) -> Result<Option<String>> {
            let found = self.0.iter().find(|(t, _)| t.video_id == id);
            Ok(found.and_then(|(_, kind)| kind.map(str::to_string)))
        }
    }

    fn named(id: &str, title: &str, artist: &str) -> Track {
        Track {
            title: title.into(),
            ..crate::history::tests::track(id, artist)
        }
    }

    #[tokio::test]
    async fn is_sure_only_of_the_artists_own_official_video() {
        let song = named("song", "Hello", "Ana");
        let fan = (named("fan", "Hello", "Fan"), Some(OFFICIAL));
        let live = (named("live", "Hello (Live)", "Ana"), Some(OFFICIAL));
        let still = (named("still", "Hello", "Ana"), Some(AUDIO_ONLY));
        let own = (
            named("own", "Ana - Hello (Official Video)", "Ana"),
            Some(OFFICIAL),
        );

        let found = find(
            &Fake(vec![fan.clone(), live.clone(), still.clone(), own]),
            &song,
        )
        .await
        .unwrap();
        assert_eq!(found.sure.unwrap().video_id, "own");
        let fake = Fake(vec![fan, live, still]);
        let found = find(&fake, &song).await.unwrap();
        assert_eq!(found.sure, None);
        // The Artist's own come first.
        let ids: Vec<_> = found.others.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["live", "still", "fan"]);
        assert!(!has_picture(&fake, "still").await.unwrap());
        assert!(has_picture(&fake, "unknown").await.unwrap());
    }
}
