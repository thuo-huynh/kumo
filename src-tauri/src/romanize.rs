//! Lyrics in Latin letters, worked out on this computer: Japanese (with the IPADIC
//! dictionary for how kanji are read), Korean (Revised Romanization) and Cyrillic.

use std::borrow::Cow;
use std::sync::OnceLock;

use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;

fn is_kana(c: char) -> bool {
    ('\u{3041}'..='\u{30ff}').contains(&c)
}

fn is_japanese(c: char) -> bool {
    is_kana(c) || ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々'
}

fn is_hangul(c: char) -> bool {
    ('\u{ac00}'..='\u{d7a3}').contains(&c)
}

fn is_cyrillic(c: char) -> bool {
    ('\u{0400}'..='\u{04ff}').contains(&c)
}

/// Katakana and, shifted onto it, hiragana.
fn katakana(c: char) -> char {
    match c {
        '\u{3041}'..='\u{3096}' => char::from_u32(c as u32 + 0x60).unwrap_or(c),
        c => c,
    }
}

fn syllable(c: char) -> Option<&'static str> {
    Some(match c {
        'ア' => "a",
        'イ' => "i",
        'ウ' => "u",
        'エ' => "e",
        'オ' => "o",
        'ァ' => "a",
        'ィ' => "i",
        'ゥ' => "u",
        'ェ' => "e",
        'ォ' => "o",
        'カ' => "ka",
        'キ' => "ki",
        'ク' => "ku",
        'ケ' => "ke",
        'コ' => "ko",
        'ガ' => "ga",
        'ギ' => "gi",
        'グ' => "gu",
        'ゲ' => "ge",
        'ゴ' => "go",
        'サ' => "sa",
        'シ' => "shi",
        'ス' => "su",
        'セ' => "se",
        'ソ' => "so",
        'ザ' => "za",
        'ジ' => "ji",
        'ズ' => "zu",
        'ゼ' => "ze",
        'ゾ' => "zo",
        'タ' => "ta",
        'チ' => "chi",
        'ツ' => "tsu",
        'テ' => "te",
        'ト' => "to",
        'ダ' => "da",
        'ヂ' => "ji",
        'ヅ' => "zu",
        'デ' => "de",
        'ド' => "do",
        'ナ' => "na",
        'ニ' => "ni",
        'ヌ' => "nu",
        'ネ' => "ne",
        'ノ' => "no",
        'ハ' => "ha",
        'ヒ' => "hi",
        'フ' => "fu",
        'ヘ' => "he",
        'ホ' => "ho",
        'バ' => "ba",
        'ビ' => "bi",
        'ブ' => "bu",
        'ベ' => "be",
        'ボ' => "bo",
        'パ' => "pa",
        'ピ' => "pi",
        'プ' => "pu",
        'ペ' => "pe",
        'ポ' => "po",
        'マ' => "ma",
        'ミ' => "mi",
        'ム' => "mu",
        'メ' => "me",
        'モ' => "mo",
        'ヤ' => "ya",
        'ユ' => "yu",
        'ヨ' => "yo",
        'ャ' => "ya",
        'ュ' => "yu",
        'ョ' => "yo",
        'ラ' => "ra",
        'リ' => "ri",
        'ル' => "ru",
        'レ' => "re",
        'ロ' => "ro",
        'ワ' => "wa",
        'ヮ' => "wa",
        'ヰ' => "i",
        'ヱ' => "e",
        'ヲ' => "o",
        'ン' => "n",
        'ヴ' => "vu",
        _ => return None,
    })
}

fn kana_to_latin(kana: &str) -> String {
    let mut out = String::new();
    // A small tsu doubles the consonant that comes next.
    let mut double = false;
    for c in kana.chars().map(katakana) {
        match c {
            'ッ' => double = true,
            'ー' => {
                if let Some(vowel) = out.chars().last().filter(|c| "aiueo".contains(*c)) {
                    out.push(vowel);
                }
            }
            'ャ' | 'ュ' | 'ョ' if out.ends_with('i') => {
                out.pop();
                let vowel = &syllable(c).unwrap_or_default()[1..];
                // shi, chi and ji take the vowel alone: sha, not shya.
                if !(out.ends_with("sh") || out.ends_with("ch") || out.ends_with('j')) {
                    out.push('y');
                }
                out.push_str(vowel);
            }
            'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ'
                if ["fu", "vu", "shi", "chi", "ji", "te", "de"]
                    .iter()
                    .any(|s| out.ends_with(s)) =>
            {
                out.pop();
                out.push_str(syllable(c).unwrap_or_default());
            }
            c => match syllable(c) {
                Some(s) => {
                    if double {
                        out.push(if s.starts_with("ch") {
                            't'
                        } else {
                            s.chars().next().unwrap_or_default()
                        });
                    }
                    double = false;
                    out.push_str(s);
                }
                None => out.push(c),
            },
        }
    }
    out
}

fn segmenter() -> Option<&'static Segmenter> {
    static SEGMENTER: OnceLock<Option<Segmenter>> = OnceLock::new();
    SEGMENTER
        .get_or_init(|| {
            load_dictionary("embedded://ipadic")
                .map(|d| Segmenter::new(Mode::Normal, d, None))
                .map_err(|e| tracing::error!("Japanese dictionary: {e}"))
                .ok()
        })
        .as_ref()
}

/// The line with each Japanese word read out, or `None` without a dictionary.
fn japanese(line: &str) -> Option<String> {
    let mut tokens = segmenter()?.segment(Cow::Borrowed(line)).ok()?;
    let mut out = String::new();
    for token in &mut tokens {
        let surface = token.surface.to_string();
        let details = token.details();
        let at = |i: usize| details.get(i).copied().filter(|d| *d != "*");
        let (class, kind) = (at(0).unwrap_or_default(), at(1).unwrap_or_default());
        // A particle is read as it is said: は is "wa", へ is "e".
        let reading = if class == "助詞" { at(8) } else { at(7) };
        let word = match reading {
            Some(reading) => kana_to_latin(reading),
            None => kana_to_latin(&surface),
        };
        // Endings belong to the word before them: "tabeta", not "tabe ta".
        let joins = class == "助動詞"
            || kind == "接尾"
            || kind == "接続助詞"
            || (class == "動詞" && kind == "非自立");
        let latin = |c: char| c.is_ascii_alphanumeric();
        if !joins && out.chars().last().is_some_and(latin) && word.chars().next().is_some_and(latin)
        {
            out.push(' ');
        }
        out.push_str(&word);
    }
    Some(out)
}

const INITIALS: [&str; 19] = [
    "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p",
    "h",
];
const VOWELS: [&str; 21] = [
    "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we",
    "wi", "yu", "eu", "ui", "i",
];
const FINALS: [&str; 28] = [
    "", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p", "p",
    "t", "t", "ng", "t", "t", "k", "t", "p", "t",
];
/// What stays and what moves over when a vowel follows the final consonant.
const LINKED: [(&str, &str); 28] = [
    ("", ""),
    ("", "g"),
    ("", "kk"),
    ("k", "s"),
    ("", "n"),
    ("n", "j"),
    ("", "n"),
    ("", "d"),
    ("", "r"),
    ("l", "g"),
    ("l", "m"),
    ("l", "b"),
    ("l", "s"),
    ("l", "t"),
    ("l", "p"),
    ("", "r"),
    ("", "m"),
    ("", "b"),
    ("p", "s"),
    ("", "s"),
    ("", "ss"),
    ("ng", ""),
    ("", "j"),
    ("", "ch"),
    ("", "k"),
    ("", "t"),
    ("", "p"),
    ("", ""),
];

/// `(initial, vowel, final)` of a composed Hangul syllable.
fn jamo(c: char) -> Option<(usize, usize, usize)> {
    is_hangul(c).then(|| {
        let at = c as usize - 0xac00;
        (at / 588, at % 588 / 28, at % 28)
    })
}

fn korean(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    // The consonant the syllable before handed to this one.
    let mut carried: Option<&str> = None;
    for (i, c) in chars.iter().enumerate() {
        let Some((initial, vowel, last)) = jamo(*c) else {
            out.push(*c);
            carried = None;
            continue;
        };
        out.push_str(carried.take().unwrap_or(INITIALS[initial]));
        out.push_str(VOWELS[vowel]);
        match chars.get(i + 1).and_then(|next| jamo(*next)) {
            // ㅇ as an initial is silent, so the final moves over to it.
            Some((11, ..)) if last != 0 => {
                let (stays, moves) = LINKED[last];
                out.push_str(stays);
                carried = Some(moves);
            }
            // Before ㄴ or ㅁ a stop is said through the nose.
            Some((2 | 6, ..)) => out.push_str(match FINALS[last] {
                "k" => "ng",
                "t" => "n",
                "p" => "m",
                other => other,
            }),
            Some((5, ..)) if FINALS[last] == "l" => {
                out.push('l');
                carried = Some("l");
            }
            _ => out.push_str(FINALS[last]),
        }
    }
    out
}

fn cyrillic_letter(c: char) -> Option<&'static str> {
    Some(match c {
        'а' => "a",
        'б' => "b",
        'в' => "v",
        'г' => "g",
        'д' => "d",
        'е' => "e",
        'ё' => "yo",
        'ж' => "zh",
        'з' => "z",
        'и' => "i",
        'й' => "y",
        'к' => "k",
        'л' => "l",
        'м' => "m",
        'н' => "n",
        'о' => "o",
        'п' => "p",
        'р' => "r",
        'с' => "s",
        'т' => "t",
        'у' => "u",
        'ф' => "f",
        'х' => "kh",
        'ц' => "ts",
        'ч' => "ch",
        'ш' => "sh",
        'щ' => "shch",
        'ъ' | 'ь' => "",
        'ы' => "y",
        'э' => "e",
        'ю' => "yu",
        'я' => "ya",
        'і' => "i",
        'ї' => "yi",
        'є' => "ye",
        'ґ' => "g",
        'ў' => "w",
        'ђ' => "dj",
        'ј' => "j",
        'љ' => "lj",
        'њ' => "nj",
        'ћ' => "c",
        'џ' => "dz",
        _ => return None,
    })
}

fn cyrillic(line: &str) -> String {
    let mut out = String::new();
    for c in line.chars() {
        let lower = c.to_lowercase().next().unwrap_or(c);
        match cyrillic_letter(lower) {
            Some(latin) if lower != c => {
                let mut letters = latin.chars();
                out.extend(letters.next().map(|l| l.to_ascii_uppercase()));
                out.extend(letters);
            }
            Some(latin) => out.push_str(latin),
            None => out.push(c),
        }
    }
    out
}

/// Each line in Latin letters, or `None` where there is nothing to turn. Kanji are only
/// read as Japanese when the song holds kana; alone they may well be Chinese.
pub fn romanize(lines: &[String]) -> Vec<Option<String>> {
    let is_japanese_song = lines.iter().any(|l| l.chars().any(is_kana));
    lines
        .iter()
        .map(|line| {
            let mut text = line.clone();
            if is_japanese_song && text.chars().any(is_japanese) {
                text = japanese(&text)?;
            }
            if text.chars().any(is_hangul) {
                text = korean(&text);
            }
            if text.chars().any(is_cyrillic) {
                text = cyrillic(&text);
            }
            (text != *line).then_some(text)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(line: &str) -> Option<String> {
        romanize(&[line.to_string()]).remove(0)
    }

    #[test]
    fn kana_become_syllables() {
        assert_eq!(kana_to_latin("きょうはがっこう"), "kyouhagakkou");
        assert_eq!(
            kana_to_latin("シャツ ファン まっちゃ コーヒー"),
            "shatsu fan matcha koohii"
        );
    }

    #[test]
    fn japanese_words_are_read_apart_with_their_endings() {
        assert_eq!(
            one("私は寿司を食べた").unwrap(),
            "watashi wa sushi o tabeta"
        );
        assert_eq!(one("夜空"), None, "kanji alone may be Chinese");
        let song = ["夜空".to_string(), "きれい".to_string()];
        assert_eq!(romanize(&song)[0].as_deref(), Some("yozora"));
    }

    #[test]
    fn korean_links_and_assimilates() {
        assert_eq!(one("사랑해").unwrap(), "saranghae");
        assert_eq!(one("음악을 들어").unwrap(), "eumageul deureo");
        assert_eq!(one("합니다 좋아").unwrap(), "hamnida joa");
        assert_eq!(one("별로").unwrap(), "byeollo");
    }

    #[test]
    fn cyrillic_keeps_capitals_and_latin_is_left_alone() {
        assert_eq!(one("Щука и я, ok").unwrap(), "Shchuka i ya, ok");
        assert_eq!(one("Hello, thế giới"), None);
    }
}
