// SPDX-License-Identifier: AGPL-3.0-or-later

//! Word lists for text statistics, one word per line; `#` starts a comment and
//! `[name]` starts a category section.
//!
//! Stop words and category words go through [`text::tokens`] when they are loaded, so
//! they are compared in the same form message words are counted under.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{text, StatsOptions};

const KO_KEEP: &str = include_str!("ko_keep.txt");
const STOP_EN: &str = include_str!("stop_en.txt");
const STOP_KO: &str = include_str!("stop_ko.txt");
const CATEGORIES_EN: &str = include_str!("categories_en.txt");
const CATEGORIES_KO: &str = include_str!("categories_ko.txt");

/// Kinds of words counted by the Words tab, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Laughter,
    Agreement,
    Surprise,
    Affection,
    Intensifiers,
    Abbreviations,
    Slang,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Self::Laughter,
        Self::Agreement,
        Self::Surprise,
        Self::Affection,
        Self::Intensifiers,
        Self::Abbreviations,
        Self::Slang,
    ];

    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "laughter" => Self::Laughter,
            "agreement" => Self::Agreement,
            "surprise" => Self::Surprise,
            "affection" => Self::Affection,
            "intensifiers" => Self::Intensifiers,
            "abbreviations" => Self::Abbreviations,
            "slang" => Self::Slang,
            _ => return None,
        })
    }
}

/// How someone laughs, by the written form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Laugh {
    Kieuk,
    Hieut,
    Keu,
    Ha,
    Haha,
    Hehe,
    Lol,
    Lmao,
    /// Another laugh from the laughter list, such as 히히 or rofl.
    Other,
}

impl Laugh {
    pub const ALL: [Laugh; 9] = [
        Self::Kieuk,
        Self::Hieut,
        Self::Keu,
        Self::Ha,
        Self::Haha,
        Self::Hehe,
        Self::Lol,
        Self::Lmao,
        Self::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Kieuk => "ㅋㅋ",
            Self::Hieut => "ㅎㅎ",
            Self::Keu => "크크",
            Self::Ha => "하하",
            Self::Haha => "haha",
            Self::Hehe => "hehe",
            Self::Lol => "lol",
            Self::Lmao => "lmao",
            Self::Other => "other",
        }
    }
}

/// Non-empty lines of a list, without comments.
fn lines(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
}

/// The counted forms of `entry`'s words.
fn counted(entry: &str) -> impl Iterator<Item = String> {
    text::tokens(entry).into_iter().map(|t| t.word)
}

/// Korean words the tokenizer must not strip a particle from.
pub(crate) fn ko_keep() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| lines(KO_KEEP).collect())
}

fn default_stop_words() -> &'static HashSet<String> {
    static SET: OnceLock<HashSet<String>> = OnceLock::new();
    SET.get_or_init(|| {
        lines(STOP_EN)
            .chain(lines(STOP_KO))
            .flat_map(counted)
            .collect()
    })
}

/// Listed words with their categories.
fn category_words() -> &'static HashMap<String, Vec<Category>> {
    static MAP: OnceLock<HashMap<String, Vec<Category>>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map: HashMap<String, Vec<Category>> = HashMap::new();
        for list in [CATEGORIES_EN, CATEGORIES_KO] {
            let mut section = None;
            for line in lines(list) {
                if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                    section = Category::parse(name);
                    continue;
                }
                let (Some(category), [word]) = (section, &counted(line).collect::<Vec<_>>()[..])
                else {
                    continue;
                };
                let entry = map.entry(word.clone()).or_default();
                if !entry.contains(&category) {
                    entry.push(category);
                }
            }
        }
        map
    })
}

/// The categories of a counted word, laughter first.
pub(crate) fn categories(word: &str) -> impl Iterator<Item = Category> {
    let listed = category_words().get(word).map(Vec::as_slice).unwrap_or(&[]);
    let laughs = laugh_kind(word).is_some() && !listed.contains(&Category::Laughter);
    laughs
        .then_some(Category::Laughter)
        .into_iter()
        .chain(listed.iter().copied())
}

/// The kind of laugh a counted word is, if it is one. Repeated units are matched by
/// pattern, so "hahahah", "ㅋㅋㅋㅋ" and "ㅋㅎㅋ" need no list entry.
pub(crate) fn laugh_kind(word: &str) -> Option<Laugh> {
    laugh_pattern(word).or_else(|| {
        category_words()
            .get(word)
            .is_some_and(|c| c.contains(&Category::Laughter))
            .then_some(Laugh::Other)
    })
}

/// A laugh written as repeated units. Unlike [`laugh_kind`] this reads no word list,
/// so the tokenizer can use it while the lists are being loaded.
pub(crate) fn laugh_pattern(word: &str) -> Option<Laugh> {
    let only = |set: &[char]| word.chars().all(|c| set.contains(&c));
    let has = |c: char| word.contains(c);
    let len = word.chars().count();
    if only(&['ㅋ', 'ㅎ']) && !word.is_empty() {
        return Some(if has('ㅋ') {
            Laugh::Kieuk
        } else {
            Laugh::Hieut
        });
    }
    if len >= 2 && only(&['크', '킄']) {
        return Some(Laugh::Keu);
    }
    if len >= 2 && only(&['하', '핳']) {
        return Some(Laugh::Ha);
    }
    if len >= 4 && only(&['h', 'a']) && has('h') && has('a') {
        return Some(Laugh::Haha);
    }
    if len >= 4 && only(&['h', 'e']) && has('h') && has('e') {
        return Some(Laugh::Hehe);
    }
    if len >= 3 && only(&['l', 'o']) && word.starts_with('l') && word.ends_with('l') && has('o') {
        return Some(Laugh::Lol);
    }
    if word.starts_with("lmao") || word.starts_with("lmfao") {
        return Some(Laugh::Lmao);
    }
    None
}

/// The words left out of word rankings: the built-in English and Korean lists with the
/// user's additions, minus the ones the user wants counted.
pub(crate) struct StopWords(HashSet<String>);

impl StopWords {
    pub(crate) fn new(options: &StatsOptions) -> Self {
        let mut set = default_stop_words().clone();
        set.extend(options.extra_stop_words.iter().flat_map(|w| counted(w)));
        for word in options.removed_stop_words.iter().flat_map(|w| counted(w)) {
            set.remove(&word);
        }
        Self(set)
    }

    pub(crate) fn contains(&self, word: &str) -> bool {
        self.0.contains(word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(extra: &[&str], removed: &[&str]) -> StatsOptions {
        StatsOptions {
            extra_stop_words: extra.iter().map(|w| w.to_string()).collect(),
            removed_stop_words: removed.iter().map(|w| w.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn lists_skip_comments_and_blank_lines() {
        let list: Vec<&str> = lines("# head\n\na  # note\n b\n").collect();
        assert_eq!(list, vec!["a", "b"]);
        assert!(ko_keep().contains("고양이"));
    }

    #[test]
    fn stop_words_are_compared_in_counted_form() {
        let stop = StopWords::new(&StatsOptions::default());
        assert!(stop.contains("the") && stop.contains("그냥") && stop.contains("ㅠㅠ"));
        assert!(stop.contains("can't") && stop.contains("didn't"));
        assert!(!stop.contains("pizza") && !stop.contains("진짜"));
    }

    #[test]
    fn user_stop_words_are_added_and_removed() {
        let stop = StopWords::new(&options(&["Pizza", "Sooooo"], &["THE", "그냥요"]));
        assert!(stop.contains("pizza"));
        // Squeezed like message words, so "Sooooo" hides "so" (already a stop word).
        assert!(stop.contains("so"));
        assert!(!stop.contains("the"));
        // "그냥요" is counted as "그냥", so removing it brings 그냥 back.
        assert!(!stop.contains("그냥"));
    }

    #[test]
    fn laughs_are_found_by_pattern_and_list() {
        assert_eq!(laugh_kind("ㅋㅋ"), Some(Laugh::Kieuk));
        assert_eq!(laugh_kind("ㅋㅎㅋ"), Some(Laugh::Kieuk));
        assert_eq!(laugh_kind("ㅎㅎ"), Some(Laugh::Hieut));
        assert_eq!(laugh_kind("크크"), Some(Laugh::Keu));
        assert_eq!(laugh_kind("하하"), Some(Laugh::Ha));
        assert_eq!(laugh_kind("hahah"), Some(Laugh::Haha));
        assert_eq!(laugh_kind("hehe"), Some(Laugh::Hehe));
        assert_eq!(laugh_kind("lolol"), Some(Laugh::Lol));
        assert_eq!(laugh_kind("lmao"), Some(Laugh::Lmao));
        assert_eq!(laugh_kind("히히"), Some(Laugh::Other));
        for word in ["aha", "hah", "lo", "하", "hello", "loo"] {
            assert_eq!(laugh_kind(word), None, "{word}");
        }
    }

    #[test]
    fn words_can_be_in_several_categories() {
        let of = |w: &str| categories(w).collect::<Vec<_>>();
        assert_eq!(of("lol"), vec![Category::Laughter, Category::Abbreviations]);
        assert_eq!(of("대박"), vec![Category::Surprise]);
        assert_eq!(of("진짜"), vec![Category::Intensifiers]);
        assert_eq!(of("ㅋㅋ"), vec![Category::Laughter]);
        // "자기야" is listed, and counted as "자기".
        assert_eq!(of("자기"), vec![Category::Affection]);
        assert!(of("pizza").is_empty());
    }
}
