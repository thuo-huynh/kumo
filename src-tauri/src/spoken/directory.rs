//! Finding podcasts, in Apple's open directory.

use serde_json::Value;

use super::{Found, Kind};

pub fn address(query: &str) -> String {
    let query = url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
    format!("https://itunes.apple.com/search?media=podcast&limit=50&term={query}")
}

pub fn parse(json: &str) -> Vec<Found> {
    let value: Value = serde_json::from_str(json).unwrap_or_default();
    value["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let text = |key: &str| r[key].as_str().map(String::from);
            Some(Found {
                kind: Kind::Podcast,
                // A few are only for Apple's own app.
                source: text("feedUrl")?,
                title: text("collectionName")?,
                author: text("artistName").unwrap_or_default(),
                cover_url: text("artworkUrl600").or_else(|| text("artworkUrl100")),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_has_a_feed() {
        let json = r#"{"resultCount":2,"results":[
            {"collectionName":"Talk","artistName":"Ana","feedUrl":"https://example.com/rss","artworkUrl600":"https://is1-ssl.mzstatic.com/a.jpg"},
            {"collectionName":"Paid","artistName":"Bo"}]}"#;
        let found = parse(json);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].source, "https://example.com/rss");
        assert!(address("trà & đá").ends_with("term=tr%C3%A0+%26+%C4%91%C3%A1"));
    }
}
