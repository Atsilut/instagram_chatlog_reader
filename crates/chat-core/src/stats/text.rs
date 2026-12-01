// SPDX-License-Identifier: AGPL-3.0-or-later

//! Basic text measures (URLs, characters, words) and the tokenizer word statistics
//! count with.

use std::borrow::Cow;
use std::ops::Range;

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use super::lexicon::{self, Laugh};

const URL_PREFIXES: [&str; 3] = ["http://", "https://", "www."];
const URL_LEAD: &[char] = &['(', '<', '[', '"', '\''];
const URL_TRAIL: &[char] = &['.', ',', ';', ':', '!', '?', ')', '>', ']', '"', '\''];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TextMeasure {
    /// Grapheme clusters, spaces included.
    pub chars: u32,
    pub words: u32,
}

/// Instagram adds this after the text of an edited message.
const EDITED_MARKER: &str = "(edited)";

/// What a person wrote, without text Instagram generates: `None` for "You sent an
/// attachment." and "{name} sent an attachment.", and edited messages lose their
/// "(edited)" marker.
pub(crate) fn written(text: String) -> Option<String> {
    if crate::parse::is_attachment_placeholder(&text) {
        return None;
    }
    match text.trim_end().strip_suffix(EDITED_MARKER) {
        Some(rest) => {
            let rest = rest.trim_end();
            (!rest.is_empty()).then(|| rest.to_owned())
        }
        None => Some(text),
    }
}

/// Byte ranges of the URLs in `text`, without surrounding brackets or punctuation.
fn url_ranges(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    text.split_whitespace().filter_map(move |token| {
        let offset = token.as_ptr() as usize - text.as_ptr() as usize;
        let body = token.trim_start_matches(URL_LEAD);
        let start = offset + (token.len() - body.len());
        let prefix = URL_PREFIXES.iter().find(|p| {
            body.get(..p.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(p))
        })?;
        let body = body.trim_end_matches(URL_TRAIL);
        (body.len() > prefix.len()).then(|| start..start + body.len())
    })
}

pub(crate) fn urls(text: &str) -> impl Iterator<Item = &str> {
    url_ranges(text).map(move |r| &text[r])
}

/// `text` with its URLs cut out; other characters, spacing included, are kept.
pub(crate) fn strip_urls(text: &str) -> Cow<'_, str> {
    let mut ranges = url_ranges(text).peekable();
    if ranges.peek().is_none() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for r in ranges {
        out.push_str(&text[last..r.start]);
        last = r.end;
    }
    out.push_str(&text[last..]);
    Cow::Owned(out)
}

/// Characters and words of text that already had its URLs stripped.
pub(crate) fn measure(text: &str) -> TextMeasure {
    let text = text.trim();
    TextMeasure {
        chars: text.graphemes(true).count() as u32,
        words: text.unicode_words().count() as u32,
    }
}

/// A message counts as all caps with at least this many cased letters.
const MIN_CAPS_LETTERS: usize = 3;

/// How a message uses capital letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Case {
    Lower,
    /// The first cased letter is a capital and some later ones are not.
    Capitalized,
    /// Every cased letter is a capital.
    Upper,
    Mixed,
}

/// The case pattern of `text`, or `None` when it has no cased letters (Korean, emoji).
/// Short all-capital text such as "OK" counts as capitalized, not shouting.
pub(crate) fn letter_case(text: &str) -> Option<Case> {
    let mut cased = text
        .chars()
        .filter(|c| c.is_uppercase() || c.is_lowercase());
    let first_upper = cased.next()?.is_uppercase();
    let (mut letters, mut upper) = (1, usize::from(first_upper));
    for c in cased {
        letters += 1;
        upper += usize::from(c.is_uppercase());
    }
    Some(match (first_upper, upper) {
        (_, 0) => Case::Lower,
        _ if upper == letters && letters >= MIN_CAPS_LETTERS => Case::Upper,
        (true, _) => Case::Capitalized,
        (false, _) => Case::Mixed,
    })
}

/// Korean particles and endings, longest first so "에서도" wins over "도".
const KO_PARTICLES: [&str; 47] = [
    "에서는",
    "에서도",
    "에게는",
    "에게도",
    "한테는",
    "한테도",
    "으로는",
    "으로도",
    "이에요",
    "까지도",
    "부터는",
    "이라서",
    "이랑은",
    "에서",
    "에게",
    "한테",
    "께서",
    "까지",
    "부터",
    "으로",
    "이랑",
    "처럼",
    "이나",
    "이야",
    "이요",
    "예요",
    "이고",
    "마다",
    "라도",
    "이라",
    "은요",
    "는요",
    "은",
    "는",
    "이",
    "가",
    "을",
    "를",
    "에",
    "도",
    "만",
    "의",
    "로",
    "와",
    "과",
    "요",
    "야",
];

/// A Korean word keeps at least this many syllables after a particle is stripped.
const MIN_STEM_SYLLABLES: usize = 2;

/// One counted word of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    /// Lowercased, with runs of one repeated letter squeezed and a Korean particle
    /// stripped: the form words are counted under.
    pub word: String,
    /// The spelling as written.
    pub raw: String,
    /// Whether squeezing shortened the word, as in "soooo" for "so".
    pub stretched: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    Latin,
    Hangul,
    /// Hangul letters written on their own, as in ㅋㅋ or ㅠㅠ.
    Jamo,
    Other,
}

fn script(c: char) -> Script {
    match c {
        '\u{AC00}'..='\u{D7A3}' => Script::Hangul,
        '\u{1100}'..='\u{11FF}'
        | '\u{3130}'..='\u{318F}'
        | '\u{A960}'..='\u{A97F}'
        | '\u{D7B0}'..='\u{D7FF}' => Script::Jamo,
        'a'..='z' | 'A'..='Z' | '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}' => Script::Latin,
        _ => Script::Other,
    }
}

/// Words of text that already had its URLs stripped, in order. Words are cut again
/// where the script changes, so "진짜ㅋㅋㅋ" is "진짜" and "ㅋㅋ"; words without a
/// letter, such as numbers, are left out. Curly apostrophes become straight ones, so
/// "don’t" and "don't" are one word.
pub(crate) fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    for word in text.unicode_words() {
        let word: String = word
            .nfc()
            .map(|c| match c {
                '\u{2018}' | '\u{2019}' | '\u{02BC}' => '\'',
                c => c,
            })
            .collect();
        for part in split_scripts(&word) {
            if let Some(t) = token(part) {
                out.push(t);
            }
        }
    }
    out
}

/// Pieces of `word` with letters of one script each; other characters stay with the
/// letters before them.
fn split_scripts(word: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut current = None;
    for (i, c) in word.char_indices().filter(|(_, c)| c.is_alphabetic()) {
        let s = script(c);
        match current {
            Some(cur) if cur != s => {
                parts.push(&word[start..i]);
                start = i;
                current = Some(s);
            }
            None => current = Some(s),
            _ => {}
        }
    }
    parts.push(&word[start..]);
    parts
}

fn token(raw: &str) -> Option<Token> {
    if !raw.chars().any(char::is_alphabetic) {
        return None;
    }
    let lower = raw.to_lowercase();
    let squeezed = squeeze(&lower);
    let stretched = squeezed.len() != lower.len();
    // Every length of haha, hehe, lol and lmao is one word, as ㅋㅋ already is.
    let word = match lexicon::laugh_pattern(&squeezed) {
        Some(laugh @ (Laugh::Haha | Laugh::Hehe | Laugh::Lol | Laugh::Lmao)) => {
            laugh.label().to_owned()
        }
        _ => strip_particle(&squeezed).to_owned(),
    };
    Some(Token {
        word,
        raw: raw.to_owned(),
        stretched,
    })
}

/// Runs of 3 or more of the same letter shortened to one Latin letter ("soooo" is
/// "so") or two of any other script, so every length of ㅋㅋㅋ or 하하하 is one word.
fn squeeze(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut chars = word.chars().peekable();
    while let Some(c) = chars.next() {
        let mut run = 1;
        while chars.peek() == Some(&c) {
            chars.next();
            run += 1;
        }
        let n = match (run >= 3 && c.is_alphabetic(), script(c)) {
            (false, _) => run,
            (true, Script::Latin) => 1,
            (true, _) => 2,
        };
        out.extend(std::iter::repeat_n(c, n));
    }
    out
}

/// A Korean word without its trailing particle, when a long enough stem is left.
fn strip_particle(word: &str) -> &str {
    if !word.chars().all(|c| script(c) == Script::Hangul) || lexicon::ko_keep().contains(word) {
        return word;
    }
    KO_PARTICLES
        .iter()
        .filter_map(|p| word.strip_suffix(p))
        .find(|stem| stem.chars().count() >= MIN_STEM_SYLLABLES)
        .unwrap_or(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(text: &str) -> TextMeasure {
        measure(&strip_urls(text))
    }

    #[test]
    fn finds_urls_without_surrounding_punctuation() {
        let text = "see (https://example.com/x), WWW.Test.org! and http:// alone";
        assert_eq!(
            urls(text).collect::<Vec<_>>(),
            vec!["https://example.com/x", "WWW.Test.org"]
        );
    }

    #[test]
    fn stripping_keeps_other_text_and_spacing() {
        assert_eq!(strip_urls("a  https://x.io  b"), "a    b");
        assert!(matches!(strip_urls("no links"), Cow::Borrowed(_)));
    }

    #[test]
    fn counts_graphemes_not_code_points() {
        assert_eq!(measured("👍🏽").chars, 1);
        assert_eq!(measured("❤️ ok"), TextMeasure { chars: 4, words: 1 });
        assert_eq!(
            measured("안녕하세요 친구"),
            TextMeasure { chars: 8, words: 2 }
        );
    }

    #[test]
    fn url_only_message_has_no_text() {
        assert_eq!(
            measured("  https://example.com/a?b=c  "),
            TextMeasure::default()
        );
        assert_eq!(
            measured("see https://example.com/x"),
            TextMeasure { chars: 3, words: 1 }
        );
    }

    #[test]
    fn generated_text_is_not_written_text() {
        let w = |t: &str| written(t.to_owned());
        assert_eq!(w("You sent an attachment."), None);
        assert_eq!(w("Joy Kim sent an attachment."), None);
        assert_eq!(w("see you then (edited)"), Some("see you then".to_owned()));
        assert_eq!(w("(edited)"), None);
        assert_eq!(
            w("I sent an attachment, see?"),
            Some("I sent an attachment, see?".to_owned())
        );
        assert_eq!(w("edited it"), Some("edited it".to_owned()));
    }

    #[test]
    fn classifies_letter_case() {
        assert_eq!(letter_case("hello there"), Some(Case::Lower));
        assert_eq!(letter_case("Hello there"), Some(Case::Capitalized));
        assert_eq!(letter_case("OK"), Some(Case::Capitalized));
        assert_eq!(letter_case("STOP IT 😡"), Some(Case::Upper));
        assert_eq!(letter_case("iPhone"), Some(Case::Mixed));
        assert_eq!(letter_case("안녕 ㅋㅋ 123"), None);
    }

    fn words(text: &str) -> Vec<String> {
        tokens(text).into_iter().map(|t| t.word).collect()
    }

    #[test]
    fn vocabulary_is_case_insensitive_and_skips_numbers() {
        assert_eq!(
            words("Hello hello 2 apples"),
            vec!["hello", "hello", "apples"]
        );
        assert_eq!(measured("Hello hello 2 apples").words, 4);
    }

    #[test]
    fn laughs_of_any_length_are_one_word() {
        assert_eq!(
            words("haha hahahahaha HAHHAHAHA ahaha hehehe lolol lmaooo lmfao"),
            vec!["haha", "haha", "haha", "haha", "hehe", "lol", "lmao", "lmao"]
        );
        // The written spelling is kept for the laughter breakdown.
        assert_eq!(tokens("hahahaha")[0].raw, "hahahaha");
        assert_eq!(words("aha hah hello"), vec!["aha", "hah", "hello"]);
    }

    #[test]
    fn latin_words_keep_accents_and_apostrophes() {
        assert_eq!(words("Café CAFÉ don't"), vec!["café", "café", "don't"]);
        assert_eq!(words("I’m DON’T"), vec!["i'm", "don't"]);
        // A decomposed é is composed first, so both spellings are one word.
        assert_eq!(words("cafe\u{301}"), vec!["café"]);
    }

    #[test]
    fn korean_particles_are_stripped_from_long_enough_stems() {
        assert_eq!(
            words("친구가 친구한테는 학교에서도"),
            vec!["친구", "친구", "학교"]
        );
        assert_eq!(words("진짜야 뭐해요"), vec!["진짜", "뭐해"]);
        // One syllable would be left, or the word is on the keep list.
        assert_eq!(words("사이 누가 고양이"), vec!["사이", "누가", "고양이"]);
        // The longest particle leaves too little, so a shorter one is tried.
        assert_eq!(words("사이야"), vec!["사이"]);
    }

    #[test]
    fn words_are_cut_where_the_script_changes() {
        assert_eq!(words("진짜ㅋㅋㅋ"), vec!["진짜", "ㅋㅋ"]);
        assert_eq!(words("ok이야"), vec!["ok", "이야"]);
        assert_eq!(words("ㅠㅠ 2개"), vec!["ㅠㅠ", "2개"]);
    }

    #[test]
    fn repeated_letters_are_squeezed_but_spelling_is_kept() {
        let t = &tokens("Soooo")[0];
        assert_eq!(
            (t.word.as_str(), t.raw.as_str(), t.stretched),
            ("so", "Soooo", true)
        );
        let t = &tokens("good")[0];
        assert_eq!((t.word.as_str(), t.stretched), ("good", false));
        assert_eq!(
            words("ㅋㅋ ㅋㅋㅋㅋㅋ ㅎㅎㅎ"),
            vec!["ㅋㅋ", "ㅋㅋ", "ㅎㅎ"]
        );
        assert_eq!(words("하하 하하하하"), vec!["하하", "하하"]);
        assert!(!tokens("ㅋㅋ")[0].stretched);
        // Digits are not letters, so 1000 is not squeezed (and is not a word).
        assert_eq!(words("a1000b"), vec!["a1000b"]);
    }
}
