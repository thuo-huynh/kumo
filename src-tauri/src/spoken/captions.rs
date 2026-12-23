//! What is said in an episode whose feed does not tell: many podcasts are on YouTube too,
//! as the same recording with captions (ADR-0030).

use std::collections::HashSet;

use innertube_rs::models::video::GetVideoInfoOptions;
use innertube_rs::{Innertube, SearchResultItem, SearchVideoItem};
use serde_json::Value;

use super::feed::clock;
use super::transcript::Said;
use super::web;
use crate::error::{AppError, Code, Result};
use crate::import::plain;
use crate::stream::map_error;

/// Another cut of the episode is longer or shorter, and every line would come at the wrong time.
const APART_SEC: f64 = 2.0;
/// Share of the shorter title found in the other. YouTube titles carry the name of the show or
/// some other words that are in all of them, so half is not enough.
const ALIKE: f64 = 0.8;
/// Below this many pairs of letters a title says too little by itself.
const TELLING: usize = 4;
/// Not each of YouTube's own apps is told of the captions of every video.
const CLIENTS: [&str; 4] = ["ANDROID_VR", "VISIONOS", "ANDROID", "IOS"];

/// The episode as looked for.
pub struct Wanted<'a> {
    pub title: &'a str,
    pub show: &'a str,
    pub duration_sec: f64,
}

#[derive(Debug, PartialEq)]
pub struct Captions {
    pub video_id: String,
    pub lines: Vec<Said>,
}

fn is_number(word: &&str) -> bool {
    word.chars().all(|c| c.is_ascii_digit())
}

/// Neighbouring letters: Japanese and Chinese have no spaces to tell words by.
fn pairs(text: &str) -> HashSet<(char, char)> {
    let letters: Vec<char> = plain(text)
        .split(' ')
        .filter(|w| !is_number(w))
        .flat_map(str::chars)
        .collect();
    letters.windows(2).map(|w| (w[0], w[1])).collect()
}

fn alike(a: &HashSet<(char, char)>, b: &HashSet<(char, char)>) -> f64 {
    let fewer = a.len().min(b.len());
    if fewer == 0 {
        return 0.0;
    }
    a.intersection(b).count() as f64 / fewer as f64
}

/// Those that stand alone, as the 12 of "Ep. 12" but not the 3 of "N3".
fn numbers(text: &str) -> HashSet<u64> {
    plain(text)
        .split(' ')
        .filter(is_number)
        .filter_map(|n| n.parse().ok())
        .collect()
}

/// How sure it is that the video is the episode; `None` when it is not.
fn fit(wanted: &Wanted, video: &SearchVideoItem) -> Option<f64> {
    let length = clock(video.duration.as_deref()?);
    if (length - wanted.duration_sec).abs() > APART_SEC {
        return None;
    }
    // Episodes of a daily show can be equally long and differ only in their number.
    let (ours, theirs) = (numbers(wanted.title), numbers(&video.title));
    if !ours.is_empty() && !theirs.is_empty() && ours.is_disjoint(&theirs) {
        return None;
    }
    let (title, theirs) = (pairs(wanted.title), pairs(&video.title));
    if title.len().min(theirs.len()) < TELLING {
        let by = pairs(&format!("{} {}", video.author, video.title));
        if alike(&pairs(wanted.show), &by) < ALIKE {
            return None;
        }
    }
    Some(alike(&title, &theirs)).filter(|score| *score >= ALIKE)
}

fn pick(wanted: &Wanted, videos: &[SearchVideoItem]) -> Option<String> {
    let mut best: Option<(f64, &SearchVideoItem)> = None;
    for video in videos {
        // Of equals, the one YouTube puts first.
        if let Some(score) = fit(wanted, video) {
            if best.is_none_or(|(most, _)| score > most) {
                best = Some((score, video));
            }
        }
    }
    best.map(|(_, video)| video.video_id.clone())
}

/// Captions in the language that is spoken, those written by a person first.
fn track(captions: &Value) -> Option<&str> {
    let list = &captions["playerCaptionsTracklistRenderer"];
    let tracks = list["captionTracks"].as_array()?;
    let language = |t: &Value| -> String {
        let code = t["languageCode"].as_str().unwrap_or_default();
        code.split('-').next().unwrap_or_default().to_string()
    };
    let machine = |t: &&Value| t["kind"] == "asr";
    let chosen = match tracks.iter().find(machine) {
        // What a machine has heard tells the language.
        Some(heard) => tracks
            .iter()
            .find(|t| !machine(t) && language(t) == language(heard))
            .unwrap_or(heard),
        None => list["audioTracks"][0]["defaultCaptionTrackIndex"]
            .as_u64()
            .and_then(|i| tracks.get(i as usize))
            .or(tracks.first())?,
    };
    chosen["baseUrl"].as_str()
}

fn as_json(address: &str) -> Option<String> {
    let mut url = url::Url::parse(address).ok()?;
    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(name, _)| name != "fmt")
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();
    url.query_pairs_mut()
        .clear()
        .extend_pairs(kept)
        .append_pair("fmt", "json3");
    Some(url.into())
}

fn lines(json: &str) -> Vec<Said> {
    let value: Value = serde_json::from_str(json).unwrap_or_default();
    value["events"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|event| {
            let text: String = event["segs"]
                .as_array()?
                .iter()
                .filter_map(|s| s["utf8"].as_str())
                .collect();
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            (!text.is_empty()).then(|| Said {
                start_sec: event["tStartMs"].as_f64().unwrap_or_default() / 1000.0,
                speaker: None,
                text,
            })
        })
        .collect()
}

async fn of_video(youtube: &Innertube, video_id: &str) -> Result<Vec<Said>> {
    let client = web::client()?;
    let mut refused = None;
    let mut answered = false;
    for name in CLIENTS {
        let options = GetVideoInfoOptions {
            client: Some(name.into()),
            ..Default::default()
        };
        let info = match youtube.get_basic_info(video_id, Some(&options)).await {
            Ok(info) => info.player_response,
            Err(e) => {
                tracing::info!("{name} is not told of the captions: {e}");
                refused = Some(map_error(e));
                continue;
            }
        };
        let captions = info.captions.unwrap_or_default();
        let Some(address) = track(&captions).and_then(as_json) else {
            answered = true;
            continue;
        };
        match web::text(&client, &address).await {
            Ok(text) => {
                let found = lines(&text);
                if !found.is_empty() {
                    return Ok(found);
                }
                refused = Some(AppError::new(Code::Parse, "YouTube sent empty captions"));
            }
            Err(e) => refused = Some(e),
        }
    }
    match refused {
        Some(e) if !answered => Err(e),
        _ => Ok(Vec::new()),
    }
}

/// `None` when YouTube does not have this episode, or has it without captions.
pub async fn find(wanted: &Wanted<'_>) -> Result<Option<Captions>> {
    // Without its length there is no telling whether it is the same recording.
    if wanted.duration_sec <= 0.0 {
        return Ok(None);
    }
    let youtube = Innertube::new().await.map_err(map_error)?;
    let query = format!("{} {}", wanted.show, wanted.title);
    let found = youtube.search(&query, None).await.map_err(map_error)?;
    let videos: Vec<SearchVideoItem> = found
        .items
        .into_iter()
        .filter_map(|item| match item {
            SearchResultItem::Video(video) => Some(video),
            _ => None,
        })
        .collect();
    let Some(video_id) = pick(wanted, &videos) else {
        return Ok(None);
    };
    let lines = of_video(&youtube, &video_id).await?;
    Ok((!lines.is_empty()).then_some(Captions { video_id, lines }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn video(id: &str, title: &str, author: &str, duration: &str) -> SearchVideoItem {
        serde_json::from_value(json!({
            "videoId": id, "title": title, "author": author, "channelId": "",
            "duration": duration, "viewCount": null, "publishedTime": null, "thumbnails": []
        }))
        .unwrap()
    }

    fn wanted<'a>(title: &'a str, duration_sec: f64) -> Wanted<'a> {
        Wanted {
            title,
            show: "The Bite size Japanese Podcast",
            duration_sec,
        }
    }

    #[test]
    fn finds_the_same_recording_among_others() {
        let videos = [
            video("clip", "日本のクリスマスの話", "Bite Size Japanese", "4:10"),
            video(
                "other",
                "日本のお正月の話 N3・N2レベル Ep.752",
                "Bite Size Japanese",
                "25:54",
            ),
            video(
                "same",
                "日本のクリスマスの話 N3・N2レベル Ep.753",
                "Bite Size Japanese",
                "25:54",
            ),
            video("live", "日本のクリスマスの話", "Bite Size Japanese", ""),
        ];
        let look = |title: &str, sec| pick(&wanted(title, sec), &videos);
        assert_eq!(
            look("753 日本のクリスマスの話", 1553.0).as_deref(),
            Some("same")
        );
        // Another cut, another number, another subject.
        assert_eq!(look("753 日本のクリスマスの話", 1500.0), None);
        assert_eq!(look("751 日本のクリスマスの話", 1553.0), None);
        assert_eq!(look("753 Coffee in Italy", 1553.0), None);
        assert_eq!(look("751 クリスマス N3・N2レベル", 1553.0), None);
    }

    #[test]
    fn a_title_that_says_little_needs_the_show_too() {
        let pilot = |author| [video("v", "Pilot", author, "10:00")];
        let episode = Wanted {
            title: "Pilot",
            show: "Night Talk",
            duration_sec: 600.0,
        };
        // Four pairs of letters: just enough.
        assert!(pick(&episode, &pilot("Flying School")).is_some());
        let first = |author| [video("v", "One", author, "10:00")];
        let episode = Wanted {
            title: "One",
            ..episode
        };
        assert_eq!(pick(&episode, &first("Metallica")), None);
        assert!(pick(&episode, &first("Night Talk Official")).is_some());
    }

    #[test]
    fn chooses_captions_in_the_language_spoken_and_by_a_person() {
        let of = |tracks: Value| {
            let list = json!({"playerCaptionsTracklistRenderer": {"captionTracks": tracks}});
            track(&list).map(String::from)
        };
        let made = |code: &str| json!({"baseUrl": format!("by hand {code}"), "languageCode": code});
        let heard = |code: &str| json!({"baseUrl": format!("heard {code}"), "languageCode": code, "kind": "asr"});
        assert_eq!(
            of(json!([made("en"), heard("ja"), made("ja-JP")])).as_deref(),
            Some("by hand ja-JP")
        );
        assert_eq!(
            of(json!([made("en"), heard("ja")])).as_deref(),
            Some("heard ja")
        );
        assert_eq!(of(json!([made("fr")])).as_deref(), Some("by hand fr"));
        assert_eq!(track(&Value::Null), None);
    }

    #[test]
    fn asks_for_json_and_reads_its_lines() {
        assert_eq!(
            as_json("https://www.youtube.com/api/timedtext?v=a&fmt=srv3&lang=ja").as_deref(),
            Some("https://www.youtube.com/api/timedtext?v=a&lang=ja&fmt=json3")
        );
        let json = r#"{"events":[
            {"tStartMs":0,"dDurationMs":9},
            {"tStartMs":1500,"segs":[{"utf8":"Good\n"},{"utf8":"evening"}]},
            {"tStartMs":1600,"aAppend":1,"segs":[{"utf8":"\n"}]},
            {"tStartMs":4000,"segs":[{"utf8":"もう一度"}]}]}"#;
        let said = lines(json);
        assert_eq!(said.len(), 2);
        assert_eq!((said[0].start_sec, &*said[0].text), (1.5, "Good evening"));
        assert_eq!((said[1].start_sec, &*said[1].text), (4.0, "もう一度"));
        assert!(lines("").is_empty());
    }
}
