//! What a feed links to beside the audio: chapters, and what is said by whom.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::feed::clock;
use super::notes::unescape;
use super::Chapter;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub start_sec: f64,
    pub speaker: Option<String>,
    pub text: String,
}

/// Short captions by one speaker are joined up to about this many letters.
const PARAGRAPH: usize = 240;

/// The JSON chapters of Podcasting 2.0.
pub fn chapters(json: &str) -> Vec<Chapter> {
    let value: Value = serde_json::from_str(json).unwrap_or_default();
    let mut all: Vec<Chapter> = value["chapters"]
        .as_array()
        .into_iter()
        .flatten()
        // Some are only there to change the picture.
        .filter(|c| c["toc"] != false)
        .filter_map(|c| {
            Some(Chapter {
                start_sec: c["startTime"].as_f64()?,
                title: c["title"].as_str()?.trim().to_string(),
            })
        })
        .collect();
    all.sort_by(|a, b| a.start_sec.total_cmp(&b.start_sec));
    all
}

fn speaker(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

fn from_json(json: &str) -> Vec<Said> {
    let value: Value = serde_json::from_str(json).unwrap_or_default();
    value["segments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(Said {
                start_sec: s["startTime"].as_f64()?,
                speaker: s["speaker"].as_str().and_then(speaker),
                text: s["body"].as_str()?.trim().to_string(),
            })
        })
        .collect()
}

/// A caption without its tags; `<v Ana>` names who speaks.
fn caption(text: &str) -> (Option<String>, String) {
    let mut who = None;
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('>') else {
            rest = "";
            break;
        };
        let tag = &rest[at + 1..at + end];
        if let Some((_, name)) = tag.split_once(' ').filter(|(t, _)| t.starts_with('v')) {
            who = speaker(name);
        }
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    let text = unescape(out.trim());
    // SRT has no tag for it; feeds write "Ana: Hello".
    if who.is_none() {
        if let Some((name, said)) = text.split_once(": ") {
            let words = name.split_whitespace().count();
            let is_name = (1..=4).contains(&words)
                && name.len() <= 40
                && name.starts_with(char::is_uppercase)
                && !name.contains(['.', ',', '?', '!']);
            if is_name {
                return (speaker(name), said.trim().to_string());
            }
        }
    }
    (who, text)
}

/// SRT and WebVTT: blocks with a line of times and the words under it.
fn from_captions(text: &str) -> Vec<Said> {
    let text = text.replace("\r\n", "\n");
    text.split("\n\n")
        .filter_map(|block| {
            let mut lines = block.lines();
            let (start, _) = lines.find_map(|l| l.split_once("-->"))?;
            let words = lines.collect::<Vec<_>>().join(" ");
            let (speaker, text) = caption(&words);
            (!text.is_empty()).then(|| Said {
                start_sec: clock(&start.replace(',', ".")),
                speaker,
                text,
            })
        })
        .collect()
}

/// Captions are cut to fit under a picture; here they are put back into paragraphs.
fn joined(all: Vec<Said>) -> Vec<Said> {
    let mut out: Vec<Said> = Vec::new();
    for said in all {
        match out.last_mut() {
            Some(last)
                if (said.speaker.is_none() || said.speaker == last.speaker)
                    && last.text.len() + said.text.len() < PARAGRAPH =>
            {
                last.text.push(' ');
                last.text.push_str(&said.text);
            }
            _ => {
                // A name is only written where it changes.
                out.push(said);
            }
        }
    }
    out
}

pub fn parse(mime: &str, text: &str) -> Vec<Said> {
    let text = text.trim_start_matches('\u{feff}');
    joined(if mime.contains("json") {
        from_json(text)
    } else {
        from_captions(text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(start_sec: f64, who: Option<&str>, text: &str) -> Said {
        Said {
            start_sec,
            speaker: who.map(String::from),
            text: text.into(),
        }
    }

    #[test]
    fn reads_all_three_kinds_with_who_speaks() {
        let json = r#"{"version":"1.0.0","segments":[
            {"speaker":"Ana","startTime":0.5,"endTime":1,"body":"Hello"},
            {"speaker":"Ana","startTime":1.5,"endTime":2,"body":"there."},
            {"speaker":"Bo","startTime":3,"endTime":4,"body":"Hi."}]}"#;
        let expected = [
            said(0.5, Some("Ana"), "Hello there."),
            said(3.0, Some("Bo"), "Hi."),
        ];
        assert_eq!(parse("application/json", json), expected);
        let vtt = "WEBVTT\n\n1\n00:00.500 --> 00:01.000\n<v Ana>Hello</v>\n\n00:01.500 --> 00:02.000\nthere.\n\n00:00:03.000 --> 00:00:04.000 align:left\n<v.loud Bo>Hi.\n";
        assert_eq!(parse("text/vtt", vtt), expected);
        let srt = "1\r\n00:00:00,500 --> 00:00:01,000\r\nAna: Hello\r\n\r\n2\r\n00:00:01,500 --> 00:00:02,000\r\nthere.\r\n\r\n3\r\n00:00:03,000 --> 00:00:04,000\r\nBo: Hi.\r\n";
        assert_eq!(parse("application/srt", srt), expected);
        assert!(parse("application/json", "<html>").is_empty());
    }

    #[test]
    fn a_colon_in_a_sentence_is_no_speaker() {
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nHere is what I said, twice: no.\n";
        assert_eq!(parse("application/srt", srt)[0].speaker, None);
    }

    #[test]
    fn reads_chapters_that_are_in_the_table_of_contents() {
        let json = r#"{"chapters":[{"startTime":60,"title":"Two"},{"startTime":0,"title":"One"},
            {"startTime":30,"title":"Ad","toc":false},{"startTime":40,"img":"x"}]}"#;
        let titles: Vec<_> = chapters(json).into_iter().map(|c| c.title).collect();
        assert_eq!(titles, ["One", "Two"]);
        assert!(chapters("nope").is_empty());
    }
}
