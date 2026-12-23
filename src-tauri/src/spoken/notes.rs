//! Show notes: the HTML of strangers, taken down to lines of text and links. What the
//! WebView gets is never HTML.

use serde::Serialize;

use super::Chapter;

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Piece {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
}

pub type Line = Vec<Piece>;

/// Notes longer than this are cut: a feed can say anything.
const MOST: usize = 200_000;

fn entity(name: &str) -> Option<String> {
    let known = match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" | "ldquo" | "rdquo" => "\"",
        "apos" | "rsquo" | "lsquo" => "'",
        "nbsp" => " ",
        "ndash" => "–",
        "mdash" => "—",
        "hellip" => "…",
        "bull" => "•",
        "copy" => "©",
        "eacute" => "é",
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            return char::from_u32(code)
                .filter(|c| !c.is_control())
                .map(String::from);
        }
    };
    Some(known.to_string())
}

pub fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let found = rest
            .find(';')
            .filter(|end| *end <= 10)
            .and_then(|end| Some((entity(&rest[1..end])?, end)));
        match found {
            Some((text, end)) => {
                out.push_str(&text);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The value of an attribute inside a tag.
pub fn attribute(tag: &str, name: &str) -> Option<String> {
    // Lowercasing ASCII only keeps every byte where it was.
    let at = tag.to_ascii_lowercase().find(&format!("{name}="))? + name.len() + 1;
    let rest = &tag[at..];
    let value = match rest.chars().next()? {
        quote @ ('"' | '\'') => rest[1..].split(quote).next()?,
        _ => rest.split([' ', '>']).next()?,
    };
    Some(unescape(value.trim()))
}

fn web_address(href: &str) -> Option<String> {
    let url = url::Url::parse(href).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.to_string())
}

#[derive(Default)]
struct Writer {
    lines: Vec<Line>,
    line: Line,
    href: Option<String>,
}

impl Writer {
    fn text(&mut self, text: &str) {
        let ends_open = self
            .line
            .last()
            .is_none_or(|p| p.text.ends_with(char::is_whitespace));
        // As HTML has it: any run of white space is one space.
        let mut clean = String::new();
        for c in text.chars() {
            if !c.is_whitespace() {
                clean.push(c);
            } else if !clean.ends_with(' ') && !(clean.is_empty() && ends_open) {
                clean.push(' ');
            }
        }
        if clean.is_empty() {
            return;
        }
        match self.line.last_mut() {
            Some(last) if last.href == self.href => last.text.push_str(&clean),
            _ => self.line.push(Piece {
                text: clean,
                href: self.href.clone(),
            }),
        }
    }

    fn end_line(&mut self) {
        let line = std::mem::take(&mut self.line);
        if line.iter().any(|p| !p.text.trim().is_empty()) {
            self.lines.push(line);
        }
    }
}

pub fn lines(html: &str) -> Vec<Line> {
    let mut end = html.len().min(MOST);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    let html = &html[..end];
    let marked = ["</", "<br", "<p", "<a ", "<li"]
        .iter()
        .any(|tag| html.contains(tag));
    let mut out = Writer::default();
    let mut rest = html;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            plain(&mut out, rest, marked);
            break;
        };
        plain(&mut out, &rest[..at], marked);
        rest = &rest[at..];
        // "a < b" is not a tag.
        let is_tag =
            rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!');
        if !is_tag {
            out.text("<");
            rest = &rest[1..];
            continue;
        }
        let Some(close) = rest.find('>') else { break };
        let tag = &rest[1..close];
        rest = &rest[close + 1..];
        let name: String = tag
            .chars()
            .take_while(|c| *c == '/' || c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        match name.as_str() {
            "script" | "style" => {
                let end = format!("</{name}");
                rest = rest
                    .to_ascii_lowercase()
                    .find(&end)
                    .map_or("", |at| &rest[at..]);
            }
            "a" => out.href = attribute(tag, "href").and_then(|h| web_address(&h)),
            "/a" => out.href = None,
            "li" => {
                out.end_line();
                out.text("• ");
            }
            "br" | "p" | "/p" | "div" | "/div" | "/li" | "ul" | "/ul" | "ol" | "/ol" | "tr"
            | "h1" | "/h1" | "h2" | "/h2" | "h3" | "/h3" | "h4" | "/h4" | "h5" | "/h5" | "h6"
            | "/h6" | "blockquote" | "/blockquote" | "hr" => out.end_line(),
            _ => {}
        }
    }
    out.end_line();
    out.lines
}

/// In notes without tags, line breaks are what the writer had.
fn plain(out: &mut Writer, text: &str, marked: bool) {
    let text = unescape(text);
    if marked {
        return out.text(&text);
    }
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.end_line();
        }
        out.text(line);
    }
}

/// `1:02:03`, `12:34`, with or without brackets, at the start of a word.
fn time(word: &str) -> Option<f64> {
    let word = word.trim_matches(|c: char| !c.is_ascii_digit());
    let parts: Vec<&str> = word.split(':').collect();
    if !(2..=3).contains(&parts.len()) || parts.iter().any(|p| p.is_empty() || p.len() > 3) {
        return None;
    }
    parts
        .iter()
        .try_fold(0u32, |total, p| Some(total * 60 + p.parse::<u32>().ok()?))
        .map(f64::from)
}

/// Chapters a host only wrote into the notes: lines that begin with a time, in order.
pub fn chapters(lines: &[Line]) -> Vec<Chapter> {
    let mut found: Vec<Chapter> = Vec::new();
    for line in lines {
        let text: String = line.iter().map(|p| p.text.as_str()).collect();
        let text = text.trim_start_matches(['•', ' ', '-', '*']);
        let Some((word, title)) = text.split_once(char::is_whitespace) else {
            continue;
        };
        let title = title
            .trim_start_matches(['-', '–', '—', ':', ' ', ')', ']'])
            .trim();
        if let (Some(start_sec), false) = (time(word), title.is_empty()) {
            if found.last().is_some_and(|c| c.start_sec >= start_sec) {
                return Vec::new();
            }
            found.push(Chapter {
                start_sec,
                title: title.to_string(),
            });
        }
    }
    // One time mentioned in passing makes no table of contents.
    if found.len() < 3 {
        found.clear();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(html: &str) -> Vec<String> {
        lines(html)
            .iter()
            .map(|l| l.iter().map(|p| p.text.as_str()).collect())
            .collect()
    }

    #[test]
    fn html_becomes_lines_and_links_only() {
        let html = "<p onclick=\"x()\">Hi &amp; <b>welcome</b>&nbsp;all</p>\
            <script>alert('<p>no</p>')</script><ul><li>One</li><li>Two</li></ul>\
            <a href=\"https://a.example/?q=1&amp;r=2\">Site</a> <a href='javascript:x()'>Bad</a><img src=x onerror=y>";
        let lines = lines(html);
        assert_eq!(
            text(html),
            ["Hi & welcome all", "• One", "• Two", "Site Bad"]
        );
        assert_eq!(
            lines[3][0].href.as_deref(),
            Some("https://a.example/?q=1&r=2")
        );
        assert!(lines[3][1..].iter().all(|p| p.href.is_none()));
        // What was escaped once is text, not a tag.
        assert_eq!(text("&lt;script&gt;x"), ["<script>x"]);
        assert_eq!(text("1 < 2\nnext & last"), ["1 < 2", "next & last"]);
        assert_eq!(text("open <b"), ["open "]);
        assert!(text("").is_empty());
    }

    #[test]
    fn finds_chapters_in_the_notes() {
        let html = "<p>Today:</p>00:00 Start<br>(12:30) - The middle<br>[1:02:03] End";
        let chapters = chapters(&lines(html));
        assert_eq!(chapters.len(), 3);
        assert_eq!(chapters[1].start_sec, 750.0);
        assert_eq!(chapters[1].title, "The middle");
        assert_eq!(chapters[2].start_sec, 3723.0);
        assert!(super::chapters(&lines("At 10:30 we talk<br>10:30 is late")).is_empty());
    }
}
