//! Finding podcasts, in Apple's open directory and its charts.

use serde_json::Value;

use super::{Found, Kind};
use crate::error::{AppError, Code, Result};

pub fn address(query: &str) -> String {
    let query = url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
    format!("https://itunes.apple.com/search?media=podcast&limit=50&term={query}")
}

fn podcast(r: &Value) -> Option<Found> {
    let text = |key: &str| r[key].as_str().map(String::from);
    Some(Found {
        kind: Kind::Podcast,
        // A few are only for Apple's own app.
        source: text("feedUrl")?,
        title: text("collectionName")?,
        author: text("artistName").unwrap_or_default(),
        cover_url: text("artworkUrl600").or_else(|| text("artworkUrl100")),
    })
}

fn results(json: &str) -> Vec<Value> {
    let mut value: Value = serde_json::from_str(json).unwrap_or_default();
    match value["results"].take() {
        Value::Array(results) => results,
        _ => Vec::new(),
    }
}

pub fn parse(json: &str) -> Vec<Found> {
    results(json).iter().filter_map(podcast).collect()
}

/// The podcasts most listened to in a country, by its two letters.
pub fn chart_address(country: &str) -> String {
    let country = country.to_lowercase();
    format!("https://itunes.apple.com/{country}/rss/toppodcasts/limit=30/json")
}

/// The numbers of the podcasts in a chart, best first. A chart of one is not in a list.
pub fn parse_chart(json: &str) -> Result<Vec<String>> {
    let value: Value =
        serde_json::from_str(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
    let entries = match &value["feed"]["entry"] {
        Value::Array(entries) => entries.clone(),
        Value::Null => Vec::new(),
        one => vec![one.clone()],
    };
    let number = |entry: &Value| {
        let id = entry["id"]["attributes"]["im:id"].as_str()?;
        id.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| id.to_string())
    };
    Ok(entries.iter().filter_map(number).collect())
}

/// One request for all of them: a chart does not say where the feeds are.
pub fn lookup_address(numbers: &[String]) -> String {
    format!(
        "https://itunes.apple.com/lookup?entity=podcast&id={}",
        numbers.join(",")
    )
}

/// The answer to `lookup_address` in the order of the chart, without podcasts that have no
/// feed.
pub fn in_order(numbers: &[String], json: &str) -> Vec<Found> {
    let results = results(json);
    let of = |number: &String| {
        results.iter().find(|r| {
            ["collectionId", "trackId"]
                .iter()
                .any(|key| r[*key].as_u64().is_some_and(|n| n.to_string() == *number))
        })
    };
    numbers.iter().filter_map(of).filter_map(podcast).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chart_keeps_its_order_and_loses_what_has_no_feed() {
        let entry = |id: &str| {
            format!(
                r#"{{"im:name":{{"label":"x"}},"id":{{"label":"u","attributes":{{"im:id":"{id}"}}}}}}"#
            )
        };
        let chart = format!(
            r#"{{"feed":{{"entry":[{},{},{}]}}}}"#,
            entry("3"),
            entry("1"),
            entry("2")
        );
        let numbers = parse_chart(&chart).unwrap();
        assert_eq!(numbers, ["3", "1", "2"]);
        assert!(lookup_address(&numbers).ends_with("id=3,1,2"));
        let found = in_order(
            &numbers,
            r#"{"results":[
                {"collectionId":1,"collectionName":"One","feedUrl":"https://example.com/1"},
                {"collectionId":2,"collectionName":"Two"},
                {"collectionId":3,"collectionName":"Three","feedUrl":"https://example.com/3"}]}"#,
        );
        let titles: Vec<_> = found.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["Three", "One"]);
        // A country with a chart of one, and one with none.
        assert_eq!(
            parse_chart(&format!(r#"{{"feed":{{"entry":{}}}}}"#, entry("9"))).unwrap(),
            ["9"]
        );
        assert!(parse_chart(r#"{"feed":{}}"#).unwrap().is_empty());
        assert!(parse_chart("<html>").is_err());
        assert!(chart_address("VN").contains("/vn/rss/toppodcasts/"));
    }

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
