//! The song a video's title names, among what else is written there: "JACK - J97 | TAM THÁI
//! TỬ | Album TAM THÁI TỬ - Track No.11" is "tam thái tử".

use crate::import::{is_version, plain};

/// Said of the video and not of the song. Longer ones first.
const NOISE: [&str; 18] = [
    "official music video",
    "official lyric video",
    "official lyrics video",
    "official visualizer",
    "official video",
    "official audio",
    "official mv",
    "official m v",
    "music video",
    "lyric video",
    "lyrics video",
    "visualizer",
    "official",
    "video",
    "audio",
    "4k",
    "mv",
    "m v",
];
/// What a title can start with; "Video" alone may be the song's own first word.
const LEADING: [&str; 6] = [
    "official music video",
    "official video",
    "official mv",
    "official m v",
    "mv",
    "m v",
];
const GUESTS: [&str; 3] = [" ft ", " feat ", " featuring "];

/// `whole` without `noise` at its end or start, when that is a word of its own.
fn without(whole: &str, noise: &str, leading: bool) -> Option<String> {
    let rest = if leading {
        whole
            .strip_prefix(noise)
            .filter(|r| r.is_empty() || r.starts_with(' '))
    } else {
        whole
            .strip_suffix(noise)
            .filter(|r| r.is_empty() || r.ends_with(' '))
    };
    rest.map(|r| r.trim().to_string())
}

fn quiet(mut part: String) -> String {
    loop {
        let shorter = NOISE
            .iter()
            .find_map(|n| without(&part, n, false))
            .or_else(|| LEADING.iter().find_map(|n| without(&part, n, true)));
        match shorter {
            Some(rest) => part = rest,
            None => return part,
        }
    }
}

/// "Album X", "Track No.3": where the song is found, not what it is called.
fn is_place(part: &str) -> bool {
    let mut words = part.split(' ');
    match words.next() {
        Some("album" | "ep") => words.next().is_some(),
        Some("track") => words.all(|w| w == "no" || w == "số" || w.parse::<u32>().is_ok()),
        _ => false,
    }
}

/// The single names in "Jack - J97, K-ICM & An", as compared.
fn single(artist: &str) -> Vec<String> {
    let lower = artist.to_lowercase();
    let mut rest = vec![lower.as_str()];
    for mark in [
        " - ", ",", "&", ";", "/", " x ", " feat. ", " feat ", " ft. ", " ft ",
    ] {
        rest = rest.into_iter().flat_map(|r| r.split(mark)).collect();
    }
    let mut found: Vec<String> = rest.into_iter().map(plain).collect();
    found.retain(|n| !n.is_empty());
    found
}

/// Those, and all of it.
fn names(artist: &str) -> Vec<String> {
    let mut found = single(artist);
    let whole = plain(artist);
    if !whole.is_empty() && !found.contains(&whole) {
        found.push(whole);
    }
    found
}

pub(crate) fn same_artist(ours: &[String], theirs: &str) -> bool {
    let theirs = names(theirs);
    ours.iter()
        .flat_map(|a| names(a))
        .any(|a| theirs.contains(&a))
}

/// The one song that `title` names, as compared with `plain`. `None` when more than one part
/// of the title could be it.
pub(crate) fn song_name(title: &str, artists: &[String]) -> Option<String> {
    let artists: Vec<String> = artists.iter().flat_map(|a| names(a)).collect();
    let is_artist = |part: &str| artists.iter().any(|a| a == part);
    let mut found: Vec<String> = Vec::new();
    for whole in title.split(['|', '｜']) {
        // The Artists of a duet stand together: "Karik x Only C".
        if single(whole).iter().all(|n| is_artist(n)) {
            continue;
        }
        for part in whole.split(" - ") {
            let part = quiet(plain(part));
            let part = GUESTS
                .iter()
                .find_map(|g| part.split_once(g).map(|(song, _)| song.to_string()))
                .unwrap_or(part);
            let version = part.split(' ').all(is_version);
            if part.is_empty() || version || is_artist(&part) || is_place(&part) {
                continue;
            }
            if !found.contains(&part) {
                found.push(part);
            }
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

/// Words in `title` that make it another recording, which `than` does not say.
pub(crate) fn another_version(title: &str, than: &str) -> bool {
    let words = |t: &str| -> Vec<String> {
        t.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| is_version(w))
            .map(str::to_string)
            .collect()
    };
    let known = words(than);
    words(title).iter().any(|w| !known.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(title: &str, artist: &str) -> Option<String> {
        song_name(title, &[artist.to_string()])
    }

    #[test]
    fn finds_the_song_in_a_videos_title() {
        let jack = "Jack - J97";
        for (title, artist, song) in [
            ("TAM THÁI TỬ", jack, "tam thái tử"),
            (
                "JACK - J97 | TAM THÁI TỬ | Album TAM THÁI TỬ - Track No.11",
                jack,
                "tam thái tử",
            ),
            (
                "JACK - J97 | ANH YÊU EM (我爱你) | Album TAM THÁI TỬ - Track No.3",
                jack,
                "anh yêu em",
            ),
            (
                "Nơi Này Có Anh | Official Music Video | Sơn Tùng M-TP",
                "Sơn Tùng M-TP",
                "nơi này có anh",
            ),
            (
                "[MV] Karik x Only C | Có Chắc Yêu Là Đây",
                "Karik, Only C",
                "có chắc yêu là đây",
            ),
            ("Ana - Hello ft. Bob (Official Video) [4K]", "Ana", "hello"),
            ("Ana - Hello - Live", "Ana", "hello"),
            ("Video Games", "Lana Del Rey", "video games"),
        ] {
            assert_eq!(name(title, artist).as_deref(), Some(song), "{title}");
        }
    }

    #[test]
    fn does_not_guess_between_two_names() {
        assert_eq!(name("ANH YÊU EM | TAM THÁI TỬ", "Jack - J97"), None);
        assert_eq!(name("Official Music Video", "Ana"), None);
        assert_eq!(name("Ana", "Ana"), None);
    }

    #[test]
    fn artists_are_the_same_by_any_of_their_names() {
        let ours = ["Jack - J97".to_string()];
        assert!(same_artist(&ours, "Jack - J97"));
        assert!(same_artist(&ours, "J97, K-ICM"));
        assert!(!same_artist(&ours, "Jack Johnson"));
        assert!(!same_artist(&[], "Jack"));
    }

    #[test]
    fn a_version_the_track_does_not_name_is_another() {
        assert!(another_version("Hello (Live)", "Hello"));
        assert!(!another_version("Hello (Live)", "Ana | Hello | LIVE 2024"));
        assert!(!another_version("Hello", "Hello (Remix)"));
    }
}
