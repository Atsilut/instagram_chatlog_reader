// SPDX-License-Identifier: AGPL-3.0-or-later

//! Basic text measures: URLs, characters, words and vocabulary.

use std::borrow::Cow;
use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

const URL_PREFIXES: [&str; 3] = ["http://", "https://", "www."];
const URL_LEAD: &[char] = &['(', '<', '[', '"', '\''];
const URL_TRAIL: &[char] = &['.', ',', ';', ':', '!', '?', ')', '>', ']', '"', '\''];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TextMeasure {
    /// Grapheme clusters, spaces included.
    pub chars: u32,
    pub words: u32,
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

/// Lowercased words that contain at least one letter.
pub(crate) fn vocab_words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.unicode_words()
        .filter(|w| w.chars().any(char::is_alphabetic))
        .map(str::to_lowercase)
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
    fn vocabulary_is_case_insensitive_and_skips_numbers() {
        let words: Vec<String> = vocab_words("Hello hello 2 apples").collect();
        assert_eq!(words, vec!["hello", "hello", "apples"]);
        assert_eq!(measured("Hello hello 2 apples").words, 4);
    }
}
