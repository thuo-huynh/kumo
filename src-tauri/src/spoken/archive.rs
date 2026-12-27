//! The books of LibriVox in the order of the Internet Archive, which keeps their audio and
//! counts who listens. LibriVox itself has neither list.

use serde::Deserialize;
use serde_json::Value;

use super::{books, Found, Kind};
use crate::error::{AppError, Code, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    Popular,
    Recent,
}

/// Asked for at once. A few are collections rather than books, and are left out.
const PAGE: u32 = 40;

/// How the Archive writes the languages LibriVox has numbers for (`Audiobooks.tsx`). It
/// has two codes for some.
const LANGUAGES: [(u32, &[&str]); 21] = [
    (1, &["eng"]),
    (2, &["fre", "fra"]),
    (3, &["ger", "deu"]),
    (4, &["ita"]),
    (5, &["spa"]),
    (14, &["chi", "zho"]),
    (19, &["dut", "nld"]),
    (22, &["fin"]),
    (26, &["gre", "ell"]),
    (27, &["heb"]),
    (28, &["hun"]),
    (35, &["jpn"]),
    (38, &["kor"]),
    (39, &["lat"]),
    (51, &["pol"]),
    (52, &["por"]),
    (54, &["rus"]),
    (58, &["swe"]),
    (62, &["ukr"]),
    (72, &["hin"]),
    (98, &["vie"]),
];

/// `None` for a language without a code here.
pub fn address(order: Order, language: u32, page: u32) -> Option<String> {
    let (_, codes) = LANGUAGES.iter().find(|(number, _)| *number == language)?;
    let mut query = format!(
        "collection:librivoxaudio AND language:({})",
        codes.join(" OR ")
    );
    let sort = match order {
        Order::Popular => "downloads desc",
        Order::Recent => {
            // The cover comes some days after the book.
            query.push_str(" AND format:JPEG");
            "publicdate desc"
        }
    };
    let mut pairs = url::form_urlencoded::Serializer::new(String::new());
    pairs.append_pair("q", &query);
    for field in ["identifier", "title", "creator", "call_number"] {
        pairs.append_pair("fl[]", field);
    }
    pairs
        .append_pair("sort[]", sort)
        .append_pair("rows", &PAGE.to_string())
        .append_pair("page", &page.to_string())
        .append_pair("output", "json");
    Some(format!(
        "https://archive.org/advancedsearch.php?{}",
        pairs.finish()
    ))
}

/// `call_number` is the number LibriVox has for the book.
pub fn parse(json: &str) -> Result<Vec<Found>> {
    let value: Value =
        serde_json::from_str(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
    let docs = value["response"]["docs"]
        .as_array()
        .ok_or_else(|| AppError::new(Code::Parse, "Not an answer of the Archive"))?;
    // One creator is a text, several are a list.
    let names = |value: &Value| match value {
        Value::Array(all) => {
            let names: Vec<_> = all.iter().filter_map(Value::as_str).collect();
            names.join(", ")
        }
        one => one.as_str().unwrap_or_default().to_string(),
    };
    let mut found: Vec<Found> = Vec::new();
    for doc in docs {
        let number = match &doc["call_number"] {
            Value::Number(number) => number.as_u64().and_then(|n| u32::try_from(n).ok()),
            text => text.as_str().and_then(|text| text.trim().parse().ok()),
        };
        let (Some(number), Some(title)) = (number, doc["title"].as_str()) else {
            continue;
        };
        let source = books::book_address(number);
        if found.iter().any(|f| f.source == source) {
            continue;
        }
        let identifier = doc["identifier"].as_str().filter(|id| {
            let fits = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
            !id.is_empty() && id.bytes().all(fits)
        });
        found.push(Found {
            kind: Kind::Book,
            source,
            title: title.trim().to_string(),
            author: names(&doc["creator"]),
            cover_url: identifier.map(|id| format!("https://archive.org/services/img/{id}")),
        });
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_books_and_leaves_out_what_has_no_number() {
        let popular = parse(include_str!("../../tests/fixtures/archive/popular.json")).unwrap();
        assert_eq!(popular[0].title, "The Art of War");
        assert_eq!(popular[0].author, "Sun Tzu");
        assert_eq!(books::number_in(&popular[0].source), Some(119));
        assert_eq!(
            popular[0].cover_url.as_deref(),
            Some("https://archive.org/services/img/art_of_war_librivox")
        );
        // A collection of recordings, not a book.
        assert!(popular.iter().all(|f| !f.title.contains("Collection")));
        let recent = parse(include_str!("../../tests/fixtures/archive/recent.json")).unwrap();
        assert_eq!(books::number_in(&recent[0].source), Some(23038));
        assert!(parse("{}").is_err());
    }

    #[test]
    fn asks_by_language_and_for_new_books_with_a_cover() {
        let query = |order, language| {
            let address = address(order, language, 2)?;
            let url = url::Url::parse(&address).unwrap();
            let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
            let of = |name: &str| pairs.iter().find(|(k, _)| k == name).unwrap().1.clone();
            Some((of("q"), of("sort[]"), of("page")))
        };
        assert_eq!(
            query(Order::Popular, 3).unwrap(),
            (
                "collection:librivoxaudio AND language:(ger OR deu)".into(),
                "downloads desc".into(),
                "2".into()
            )
        );
        let (recent, sort, _) = query(Order::Recent, 1).unwrap();
        assert!(recent.ends_with("AND format:JPEG"));
        assert_eq!(sort, "publicdate desc");
        assert!(query(Order::Popular, 0).is_none());
    }
}
