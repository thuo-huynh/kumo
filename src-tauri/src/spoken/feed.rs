//! Podcast feeds: RSS 2.0 with Apple's and Podcasting 2.0's additions.

use chrono::DateTime;
use roxmltree::{Document, Node, ParsingOptions};

use super::{Chapter, Episode, Extras, Fetched};
use crate::error::{AppError, Code, Result};

/// A daily show for twenty years fits.
const MOST: usize = 8000;

fn part<'a>(node: Node<'a, 'a>, prefix: &str, name: &str) -> Option<Node<'a, 'a>> {
    children(node, prefix, name).next()
}

/// Children by name. Feeds write the addresses of these namespaces in several ways, so a
/// word out of the address tells them apart; an empty one is RSS itself.
fn children<'a, 'b>(
    node: Node<'a, 'a>,
    space: &'b str,
    name: &'b str,
) -> impl Iterator<Item = Node<'a, 'a>> + use<'a, 'b> {
    node.children().filter(move |c| {
        let tag = c.tag_name();
        let namespace = tag.namespace().unwrap_or_default().to_lowercase();
        tag.name() == name
            && if space.is_empty() {
                namespace.is_empty()
            } else {
                namespace.contains(space)
            }
    })
}

const ITUNES: &str = "itunes.com";
const CONTENT: &str = "content";
const PODCAST: &str = "podcast";
const SIMPLE_CHAPTERS: &str = "podlove";

/// CDATA and text come as separate nodes.
fn text(node: Option<Node>) -> String {
    node.map(|n| {
        n.descendants()
            .filter(|d| d.is_text())
            .filter_map(|d| d.text())
            .collect::<String>()
    })
    .unwrap_or_default()
    .trim()
    .to_string()
}

fn web(address: &str) -> Option<String> {
    let url = url::Url::parse(address.trim()).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.to_string())
}

/// `h:mm:ss`, `mm:ss`, `ss`, or with parts of a second.
pub(super) fn clock(value: &str) -> f64 {
    value
        .trim()
        .split(':')
        .try_fold(0.0, |total, part| {
            part.trim().parse::<f64>().ok().map(|n| total * 60.0 + n)
        })
        .filter(|n: &f64| n.is_finite() && *n >= 0.0)
        .unwrap_or(0.0)
}

fn date(value: &str) -> Option<i64> {
    let value = value.trim();
    DateTime::parse_from_rfc2822(value)
        .or_else(|_| DateTime::parse_from_rfc3339(value))
        .ok()
        .map(|at| at.timestamp_millis())
}

/// The type a player needs, whatever the feed calls it.
pub fn audio_type(said: &str, url: &str) -> Option<String> {
    let path = url::Url::parse(url)
        .map(|u| u.path().to_ascii_lowercase())
        .unwrap_or_default();
    let said = said.trim().to_ascii_lowercase();
    if said.starts_with("video/") && !path.ends_with(".mp3") {
        return None;
    }
    let mime = match said.as_str() {
        "audio/mpeg" | "audio/mp3" | "audio/x-mp3" => "audio/mpeg",
        "audio/mp4" | "audio/x-m4a" | "audio/m4a" | "audio/aac" => "audio/mp4",
        "audio/ogg" | "audio/opus" => "audio/ogg",
        _ if path.ends_with(".m4a") || path.ends_with(".mp4") => "audio/mp4",
        _ if path.ends_with(".ogg") || path.ends_with(".opus") => "audio/ogg",
        _ if said.starts_with("audio/") || path.ends_with(".mp3") => "audio/mpeg",
        _ => return None,
    };
    Some(mime.to_string())
}

fn transcripts(item: Node) -> Vec<(String, String)> {
    // The first kinds say who speaks.
    const READ: &[&str] = &["json", "vtt", "srt", "subrip"];
    let rank = |mime: &str| READ.iter().position(|kind| mime.contains(kind));
    let mut found: Vec<(String, String)> = children(item, PODCAST, "transcript")
        .filter_map(|t| {
            let mime = t.attribute("type")?.to_lowercase();
            rank(&mime)?;
            Some((web(t.attribute("url")?)?, mime))
        })
        .collect();
    found.sort_by_key(|(_, mime)| rank(mime));
    found
}

fn episode(item: Node) -> Option<Episode> {
    let (url, mime) = children(item, "", "enclosure").find_map(|e| {
        let url = web(e.attribute("url")?)?;
        let mime = audio_type(e.attribute("type").unwrap_or_default(), &url)?;
        Some((url, mime))
    })?;
    let guid = text(part(item, "", "guid"));
    let title = text(part(item, "", "title"));
    let notes = [
        text(part(item, CONTENT, "encoded")),
        text(part(item, "", "description")),
        text(part(item, ITUNES, "summary")),
    ]
    .into_iter()
    .find(|n| !n.is_empty())
    .unwrap_or_default();
    let chapters = part(item, SIMPLE_CHAPTERS, "chapters")
        .into_iter()
        .flat_map(|all| children(all, SIMPLE_CHAPTERS, "chapter"))
        .filter_map(|c| {
            Some(Chapter {
                start_sec: clock(c.attribute("start")?),
                title: c.attribute("title")?.trim().to_string(),
            })
        })
        .collect();
    Some(Episode {
        key: if guid.is_empty() { url.clone() } else { guid },
        title: if title.is_empty() {
            "—".into()
        } else {
            title
        },
        url,
        mime,
        duration_sec: clock(&text(part(item, ITUNES, "duration"))) as u32,
        published_at: date(&text(part(item, "", "pubDate"))),
        cover: part(item, ITUNES, "image")
            .and_then(|i| i.attribute("href"))
            .and_then(web),
        notes,
        extras: Extras {
            chapters,
            chapters_url: part(item, PODCAST, "chapters")
                .and_then(|c| c.attribute("url"))
                .and_then(web),
            transcripts: transcripts(item),
            people: children(item, PODCAST, "person")
                .map(|p| text(Some(p)))
                .filter(|p| !p.is_empty())
                .collect(),
        },
    })
}

pub fn parse(xml: &str) -> Result<Fetched> {
    let not_a_feed = || AppError::new(Code::Parse, "This address is not a podcast feed");
    let options = ParsingOptions {
        // Harmless declarations are common; the parser limits what entities may grow to.
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let xml = xml.trim_start_matches('\u{feff}').trim_start();
    let document = Document::parse_with_options(xml, options).map_err(|_| not_a_feed())?;
    let channel = document
        .root_element()
        .children()
        .find(|c| c.tag_name().name() == "channel")
        .ok_or_else(not_a_feed)?;
    let title = text(part(channel, "", "title"));
    let cover = part(channel, ITUNES, "image")
        .and_then(|i| i.attribute("href"))
        .and_then(web)
        .or_else(|| {
            web(&text(
                part(channel, "", "image").and_then(|i| part(i, "", "url")),
            ))
        });
    let mut episodes: Vec<Episode> = children(channel, "", "item")
        .filter_map(episode)
        .take(MOST)
        .collect();
    if episodes.is_empty() {
        return Err(AppError::new(Code::NotFound, "This feed has no episodes"));
    }
    // Most are in this order already; one without a date stays where it was.
    if episodes.iter().all(|e| e.published_at.is_some()) {
        episodes.sort_by_key(|e| std::cmp::Reverse(e.published_at));
    }
    Ok(Fetched {
        title: if title.is_empty() {
            "Podcast".into()
        } else {
            title
        },
        author: text(part(channel, ITUNES, "author")),
        cover,
        about: text(part(channel, "", "description")),
        episodes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
     xmlns:content="http://purl.org/rss/1.0/modules/content/"
     xmlns:podcast="https://podcastindex.org/namespace/1.0" xmlns:psc="http://podlove.org/simple-chapters">
<channel><title>Talk &amp; Tea</title><itunes:author>Ana</itunes:author>
<itunes:image href="https://example.com/show.jpg"/><description>About</description>
<item><title>Old</title><guid>g1</guid><pubDate>Mon, 01 Jan 2024 08:00:00 GMT</pubDate>
  <enclosure url="https://example.com/1.mp3?a=1&amp;b=2" type="audio/mpeg" length="1"/>
  <itunes:duration>1:02:03</itunes:duration><description>short</description>
  <content:encoded><![CDATA[<p>Long <b>notes</b></p>]]></content:encoded>
  <itunes:image href="https://example.com/1.jpg"/>
  <podcast:chapters url="https://example.com/1.json" type="application/json+chapters"/>
  <podcast:transcript url="https://example.com/1.srt" type="application/srt"/>
  <podcast:transcript url="https://example.com/1.html" type="text/html"/>
  <podcast:transcript url="https://example.com/1.tjson" type="application/json"/>
  <podcast:person role="host">Ana</podcast:person></item>
<item><title>New</title><pubDate>Tue, 02 Jan 2024 08:00:00 +0700</pubDate>
  <enclosure url="https://example.com/2.m4a" type="audio/x-m4a"/><itunes:duration>125</itunes:duration>
  <psc:chapters><psc:chapter start="00:00:00.000" title="Hello"/><psc:chapter start="00:01:30.500" title="Bye"/></psc:chapters></item>
<item><title>A page, no audio</title></item>
<item><title>Film</title><enclosure url="https://example.com/3.mp4" type="video/mp4"/></item>
</channel></rss>"#;

    #[test]
    fn reads_a_feed_newest_first() {
        let feed = parse(FEED).unwrap();
        assert_eq!(
            (feed.title.as_str(), feed.author.as_str()),
            ("Talk & Tea", "Ana")
        );
        assert_eq!(feed.cover.as_deref(), Some("https://example.com/show.jpg"));
        assert_eq!(feed.episodes.len(), 2);
        let (new, old) = (&feed.episodes[0], &feed.episodes[1]);
        assert_eq!((new.title.as_str(), new.duration_sec), ("New", 125));
        // Without a guid the address of the audio stands in.
        assert_eq!(new.key, "https://example.com/2.m4a");
        assert_eq!(new.mime, "audio/mp4");
        assert_eq!(new.extras.chapters[1].start_sec, 90.5);
        assert_eq!((old.key.as_str(), old.duration_sec), ("g1", 3723));
        assert_eq!(old.url, "https://example.com/1.mp3?a=1&b=2");
        assert_eq!(old.notes, "<p>Long <b>notes</b></p>");
        assert_eq!(old.published_at, Some(1_704_096_000_000));
        let kinds: Vec<_> = old.extras.transcripts.iter().map(|t| &*t.1).collect();
        assert_eq!(kinds, ["application/json", "application/srt"]);
        assert_eq!(old.extras.people, ["Ana"]);
    }

    #[test]
    fn says_what_is_not_a_feed() {
        assert_eq!(parse("<html><body/></html>").unwrap_err().code, Code::Parse);
        assert_eq!(parse("not xml").unwrap_err().code, Code::Parse);
        let empty = "<rss><channel><title>x</title></channel></rss>";
        assert_eq!(parse(empty).unwrap_err().code, Code::NotFound);
    }
}
