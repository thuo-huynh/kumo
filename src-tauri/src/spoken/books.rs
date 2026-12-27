//! LibriVox: audiobooks in the public domain, read by volunteers. Its catalogue interface
//! cannot look by language, so books are found the way its own search page does, and each
//! one is then read from the interface.

use serde_json::Value;

use super::notes::{attribute, unescape};
use super::{Episode, Extras, Fetched, Found, Kind};
use crate::error::{AppError, Code, Result};

const SITE: &str = "https://librivox.org/";

/// `genre` and `language` are the site's own numbers; 0 is any.
fn search_address(query: &str, genre: u32, language: u32, page: u32) -> String {
    let query = url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
    format!(
        "{SITE}advanced_search?title={query}&author=&reader=&keywords=&genre_id={genre}\
         &status=complete&project_type=either&recorded_language={language}\
         &sort_order=catalog_date&search_page={page}&search_form=advanced"
    )
}

pub async fn search(
    client: &reqwest::Client,
    query: &str,
    genre: u32,
    language: u32,
    page: u32,
) -> Result<Vec<Found>> {
    let request = client.get(search_address(query, genre, language, page));
    // Without this the site sends an empty page.
    let answer = super::web::body(request.header("X-Requested-With", "XMLHttpRequest")).await?;
    parse_search(&answer)
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let rest = &text[text.find(open)? + open.len()..];
    rest.split(close).next()
}

fn bare(html: &str) -> String {
    let mut out = String::new();
    for (i, piece) in html.split('<').enumerate() {
        out.push_str(if i == 0 {
            piece
        } else {
            piece.split_once('>').map_or("", |(_, text)| text)
        });
    }
    unescape(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The answer to `search_address`. A part of a collection leads to the collection.
fn parse_search(json: &str) -> Result<Vec<Found>> {
    let value: Value =
        serde_json::from_str(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
    let html = value["results"].as_str().unwrap_or_default();
    let mut found: Vec<Found> = Vec::new();
    for entry in html.split("<li class=\"catalog-result\">").skip(1) {
        let Some(heading) = between(entry, "<h3>", "</h3>") else {
            continue;
        };
        let Some(link) = heading.find("<a ").map(|at| &heading[at..]) else {
            continue;
        };
        let source = attribute(link, "href").unwrap_or_default();
        if !source.starts_with(SITE) || found.iter().any(|f| f.source == source) {
            continue;
        }
        let author = between(entry, "class=\"book-author\">", "</p>").map(bare);
        found.push(Found {
            kind: Kind::Book,
            title: bare(link.split("</a>").next().unwrap_or_default()),
            author: author.unwrap_or_default(),
            cover_url: entry
                .find("<img ")
                .and_then(|at| attribute(&entry[at..], "src"))
                .filter(|src| src.starts_with("https://")),
            source,
        });
    }
    Ok(found)
}

pub fn is_page(source: &str) -> bool {
    url::Url::parse(source)
        .is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("librivox.org"))
}

/// The number of a book, out of its page.
pub fn number(page: &str) -> Option<u32> {
    let rest = &page[page.find("librivox.org/rss/")? + "librivox.org/rss/".len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The number of a book, out of the address `book_address` makes.
pub fn number_in(source: &str) -> Option<u32> {
    let number = source
        .strip_prefix(SITE)?
        .strip_prefix("api/feed/audiobooks/?id=")?;
    number.split('&').next()?.parse().ok()
}

/// The page of a book, out of what the interface says of it.
pub fn page_of(json: &str) -> Option<String> {
    let value: Value = serde_json::from_str(json).ok()?;
    let page = secure(first(&value["books"])?["url_librivox"].as_str()?.trim());
    is_page(&page).then_some(page)
}

/// An object with numbers for names when it feels like it.
fn first(books: &Value) -> Option<&Value> {
    books.get(0).or_else(|| books.as_object()?.values().next())
}

pub fn book_address(number: u32) -> String {
    format!("{SITE}api/feed/audiobooks/?id={number}&format=json&extended=1&coverart=1")
}

/// Numbers come as text, sometimes padded.
fn seconds(value: &Value) -> u32 {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .or_else(|| value.as_str()?.trim().parse().ok())
        .unwrap_or(0)
}

/// The Internet Archive's plain address redirects to its secure one.
fn secure(address: &str) -> String {
    match address.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => address.to_string(),
    }
}

pub fn parse_book(json: &str) -> Result<Fetched> {
    let value: Value =
        serde_json::from_str(json).map_err(|e| AppError::new(Code::Parse, e.to_string()))?;
    let book = first(&value["books"])
        .ok_or_else(|| AppError::new(Code::NotFound, "LibriVox does not have this book"))?;
    let name = |p: &Value| {
        [&p["first_name"], &p["last_name"]]
            .iter()
            .filter_map(|n| n.as_str())
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let authors: Vec<String> = book["authors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(name)
        .filter(|n| !n.is_empty())
        .collect();
    let episodes: Vec<Episode> = book["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let url = secure(s["listen_url"].as_str().filter(|u| !u.is_empty())?);
            let title = bare(s["title"].as_str().unwrap_or_default());
            Some(Episode {
                key: s["id"].as_str().unwrap_or(&url).to_string(),
                title: if title.is_empty() {
                    "—".into()
                } else {
                    title
                },
                mime: "audio/mpeg".into(),
                duration_sec: seconds(&s["playtime"]),
                extras: Extras {
                    people: s["readers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|r| Some(r["display_name"].as_str()?.trim().to_string()))
                        .collect(),
                    ..Extras::default()
                },
                url,
                ..Episode::default()
            })
        })
        .collect();
    if episodes.is_empty() {
        return Err(AppError::new(Code::NotFound, "This book has no audio yet"));
    }
    Ok(Fetched {
        title: bare(book["title"].as_str().unwrap_or("LibriVox")),
        author: authors.join(", "),
        cover: ["coverart_jpg", "coverart_thumbnail"]
            .iter()
            .find_map(|key| book[key].as_str().filter(|u| !u.is_empty()))
            .map(secure),
        about: book["description"].as_str().unwrap_or_default().to_string(),
        episodes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_found_by_its_number_is_the_one_on_its_page() {
        assert_eq!(number_in(&book_address(253)), Some(253));
        assert_eq!(number_in("https://librivox.org/alice/"), None);
        let book = |page: &str| format!(r#"{{"books":[{{"id":"253","url_librivox":"{page}"}}]}}"#);
        assert_eq!(
            page_of(&book("http://librivox.org/pride/")).as_deref(),
            Some("https://librivox.org/pride/")
        );
        assert_eq!(page_of(&book("https://elsewhere.example/pride/")), None);
    }

    #[test]
    fn reads_the_search_page() {
        let entry = |heading: &str| {
            format!("<li class=\"catalog-result\">\n<a href=\"x\" class=\"book-cover\"><img src=\"https://archive.org/a.jpg\" alt=\"c\" /></a><h3>{heading}</h3><p class=\"book-author\"> <a href=\"y\">Lewis Carroll <span>(1832 - 1898)</span></a> </p></li>")
        };
        let html = [
            entry("<a href=\"https://librivox.org/alice/\">Alice&#039;s Tea &amp; Cake</a>"),
            entry("A Tea Party (in <a href=\"https://librivox.org/tales/\"> Tales </a>)"),
            entry("More (in <a href=\"https://librivox.org/tales/\"> Tales </a>)"),
            entry("<a href=\"https://elsewhere.example/\">No</a>"),
        ]
        .concat();
        let json = serde_json::json!({ "status": "SUCCESS", "results": html }).to_string();
        let found = parse_search(&json).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].title, "Alice's Tea & Cake");
        assert_eq!(found[0].author, "Lewis Carroll (1832 - 1898)");
        assert_eq!(
            found[0].cover_url.as_deref(),
            Some("https://archive.org/a.jpg")
        );
        assert_eq!(
            (found[1].title.as_str(), found[1].source.as_str()),
            ("Tales", "https://librivox.org/tales/")
        );
        assert!(is_page(&found[1].source) && !is_page("https://librivox.org.evil.example/"));
        assert_eq!(
            number("<a href=\"https://librivox.org/rss/200\">"),
            Some(200)
        );
    }

    #[test]
    fn reads_a_book_with_its_chapters_and_readers() {
        let json = r#"{"books":[{"id":"47","title":"Monte Cristo","description":"<i>A</i> novel",
            "authors":[{"first_name":"Alexandre","last_name":"Dumas"}],
            "coverart_jpg":"http://www.archive.org/c.jpg","sections":[
            {"id":"1","title":"The Arrival ","listen_url":"https://www.archive.org/1.mp3","playtime":"1179","readers":[{"display_name":"Kristin"}]},
            {"id":"2","title":"Not yet","listen_url":"","playtime":"0"}]}]}"#;
        let book = parse_book(json).unwrap();
        assert_eq!(book.author, "Alexandre Dumas");
        assert_eq!(book.cover.as_deref(), Some("https://www.archive.org/c.jpg"));
        assert_eq!(book.episodes.len(), 1);
        assert_eq!(
            (
                book.episodes[0].title.as_str(),
                book.episodes[0].duration_sec
            ),
            ("The Arrival", 1179)
        );
        assert_eq!(book.episodes[0].extras.people, ["Kristin"]);
        assert_eq!(
            parse_book(r#"{"error":"none"}"#).unwrap_err().code,
            Code::NotFound
        );
    }
}
