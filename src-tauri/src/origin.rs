//! Where a Track comes from, told by its id (ADR-0019).
//!
//! Every table and command keys a Track by `video_id`. Audio that is not a YouTube video
//! keeps that key and says what it is with a prefix; a YouTube id never holds a colon.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Youtube,
    Local,
    Podcast,
    Audiobook,
    Radio,
    /// A song an imported history names; which video plays it is found when it is played.
    Heard,
    /// Something in a Spotify library whose copy in the Catalog is not known yet.
    Spotify,
}

impl Origin {
    pub fn of(id: &str) -> Self {
        match id.split_once(':') {
            Some(("local", _)) => Self::Local,
            Some(("pod", _)) => Self::Podcast,
            Some(("book", _)) => Self::Audiobook,
            Some(("radio", _)) => Self::Radio,
            Some(("heard", _)) => Self::Heard,
            Some(("spotify", _)) => Self::Spotify,
            _ => Self::Youtube,
        }
    }
}

/// Only these ids may be sent to YouTube, or to a service that speaks in YouTube ids.
pub fn is_youtube(id: &str) -> bool {
    Origin::of(id) == Origin::Youtube
}

/// Songs, as against spoken words and radio stations.
pub fn is_music(id: &str) -> bool {
    matches!(
        Origin::of(id),
        Origin::Youtube | Origin::Local | Origin::Heard | Origin::Spotify
    )
}

/// An episode of a podcast or a chapter of an audiobook.
pub fn is_spoken(id: &str) -> bool {
    matches!(Origin::of(id), Origin::Podcast | Origin::Audiobook)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefix_says_where_a_track_comes_from() {
        assert_eq!(Origin::of("dQw4w9WgXcQ"), Origin::Youtube);
        assert_eq!(Origin::of("local:3f2a"), Origin::Local);
        assert_eq!(Origin::of("pod:1:ep"), Origin::Podcast);
        assert_eq!(Origin::of("book:47:1"), Origin::Audiobook);
        assert_eq!(Origin::of("radio:0cef"), Origin::Radio);
        assert_eq!(Origin::of("spotify:track:4u"), Origin::Spotify);
        assert!(!is_youtube("local:x"));
    }
}
