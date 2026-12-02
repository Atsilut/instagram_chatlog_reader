// SPDX-License-Identifier: AGPL-3.0-or-later

//! Emoji and other ways of expressing tone: emoticons, punctuation, stretched words,
//! all-caps messages and kinds of laughter.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use regex::Regex;
use rusqlite::Connection;
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use super::calendar::{apply_zone, day_of, month_index_of_day};
use super::lexicon::{self, Laugh};
use super::overview::{dense_months, MonthCount};
use super::scan;
use super::text::{self, Case};
use super::words::distinctive;
use super::{people, ratio, StatsFilter};
use crate::Result;

const TOP_EMOJI: usize = 50;
const SEQUENCES: usize = 20;
/// Longest run of adjacent emoji kept as one sequence.
const MAX_SEQUENCE: usize = 10;
const DISTINCTIVE: usize = 10;
const MIN_DISTINCTIVE_COUNT: i64 = 2;
const STRETCHED: usize = 20;
const VARIATION_SELECTOR: char = '\u{FE0F}';
const LAUGH_EMOJI: [&str; 2] = ["😂", "🤣"];

/// Emoticons and the label each spelling is counted under.
const EMOTICONS: &[(&str, &str)] = &[
    (":-)", ":)"),
    (":)", ":)"),
    ("=)", ":)"),
    (":-(", ":("),
    (":(", ":("),
    (":-D", ":D"),
    (":D", ":D"),
    (":-P", ":P"),
    (":-p", ":P"),
    (":P", ":P"),
    (":p", ":P"),
    (";-)", ";)"),
    (";)", ";)"),
    (":'-(", ":'("),
    (":'(", ":'("),
    (":-/", ":/"),
    (":/", ":/"),
    (":-|", ":|"),
    (":|", ":|"),
    (":-O", ":O"),
    (":-o", ":O"),
    (":O", ":O"),
    (":o", ":O"),
    (":3", ":3"),
    ("xD", "xD"),
    ("XD", "xD"),
    ("</3", "</3"),
    ("<3", "<3"),
    ("^_^", "^_^"),
    ("^-^", "^_^"),
    ("T_T", "T_T"),
    ("T.T", "T_T"),
    ("-_-", "-_-"),
    ("o_O", "o_O"),
    ("O_o", "o_O"),
    (">_<", ">_<"),
];

/// Emoticons written as a run of one character, any length: ^^^, ;;;, ㅠㅠㅠ.
const RUN_EMOTICONS: &[(&str, &str)] = &[
    (r"\^{2,}", "^^"),
    (r";{2,}", ";;"),
    ("[ㅠㅜ]{2,}", "ㅠㅠ"),
    ("ㅡ{2,}", "ㅡㅡ"),
];

/// A label (an emoji, emoticon or punctuation mark) counted for everyone and each person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelCount {
    pub label: String,
    pub total: i64,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistinctiveEmoji {
    pub emoji: String,
    pub count: i64,
    /// z-score of the log-odds ratio against everyone else; higher is more typical.
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonEmoji {
    pub participant_id: i64,
    pub messages: i64,
    pub emoji: i64,
    pub unique_emoji: i64,
    /// Different emoji per emoji used, 0..1.
    pub diversity: f64,
    pub messages_with_emoji: i64,
    /// Part of this person's messages with at least one emoji, 0..1.
    pub emoji_share: f64,
    pub distinctive: Vec<DistinctiveEmoji>,
}

/// A word written with a letter held down, under its counted form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StretchedWord {
    pub word: String,
    /// The longest spelling seen, lowercased.
    pub longest: String,
    pub total: i64,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Expressions {
    pub emoticons: Vec<LabelCount>,
    /// `!`, `!!`, `?`, `??`, `?!` and `...`; a run of marks counts once.
    pub punctuation: Vec<LabelCount>,
    pub stretched: Vec<StretchedWord>,
    /// Stretched words per person, laughs aside.
    pub stretched_by_person: Vec<i64>,
    /// Messages with at least three cased letters, all capitals.
    pub all_caps_by_person: Vec<i64>,
    /// Laughs by kind (ㅋㅋ, haha, lol, ...) and the 😂 and 🤣 emoji, most used first.
    pub laughter: Vec<LabelCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiStats {
    pub messages: i64,
    pub emoji: i64,
    pub unique_emoji: i64,
    pub diversity: f64,
    pub messages_with_emoji: i64,
    pub emoji_share: f64,
    /// One entry per person, in the same order as every `by_person` list.
    pub people: Vec<PersonEmoji>,
    pub top_emoji: Vec<LabelCount>,
    /// Runs of two or more emoji written together.
    pub sequences: Vec<LabelCount>,
    /// Emoji per month, every month from the first to the last message.
    pub months: Vec<MonthCount>,
    pub expressions: Expressions,
}

/// The emoji a grapheme cluster is, in the emoji list's spelling, so "❤" and "❤️" are
/// one emoji. Digits, `#` and `*` are emoji only as keycaps.
fn emoji_of(grapheme: &str) -> Option<&'static str> {
    if grapheme.is_ascii() {
        return None;
    }
    if let Some(e) = emojis::get(grapheme) {
        return Some(e.as_str());
    }
    let bare: String = grapheme
        .chars()
        .filter(|&c| c != VARIATION_SELECTOR)
        .collect();
    emojis::get(&bare)
        .or_else(|| emojis::get(&format!("{bare}{VARIATION_SELECTOR}")))
        .map(|e| e.as_str())
}

/// Emoji of `text` in order, with whether each one directly follows the previous emoji.
pub(crate) fn emoji_in(text: &str) -> Vec<(&'static str, bool)> {
    let mut out = Vec::new();
    let mut after_emoji = false;
    for g in text.graphemes(true) {
        match emoji_of(g) {
            Some(e) => {
                out.push((e, after_emoji));
                after_emoji = true;
            }
            None => after_emoji = false,
        }
    }
    out
}

/// Runs of 2 or more adjacent emoji, each cut to [`MAX_SEQUENCE`].
fn sequences(found: &[(&'static str, bool)]) -> Vec<String> {
    let mut out = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    for &(e, joined) in found.iter().chain([("", false)].iter()) {
        if !joined {
            if run.len() >= 2 {
                out.push(run.iter().take(MAX_SEQUENCE).copied().collect());
            }
            run.clear();
        }
        run.push(e);
    }
    out
}

struct EmoticonMatcher {
    fixed: Regex,
    labels: HashMap<&'static str, &'static str>,
    runs: Vec<(Regex, &'static str)>,
}

fn matcher() -> &'static EmoticonMatcher {
    static M: OnceLock<EmoticonMatcher> = OnceLock::new();
    M.get_or_init(|| {
        let mut spellings: Vec<&str> = EMOTICONS.iter().map(|(s, _)| *s).collect();
        spellings.sort_by_key(|s| std::cmp::Reverse(s.len()));
        let pattern = spellings
            .iter()
            .map(|s| regex::escape(s))
            .collect::<Vec<_>>()
            .join("|");
        EmoticonMatcher {
            fixed: Regex::new(&pattern).expect("emoticon pattern"),
            labels: EMOTICONS.iter().copied().collect(),
            runs: RUN_EMOTICONS
                .iter()
                .map(|&(p, label)| (Regex::new(p).expect("emoticon run pattern"), label))
                .collect(),
        }
    })
}

/// Labels of the emoticons in `text`. An emoticon that starts or ends with a letter or
/// digit must not touch another one, so "xDrive" and "10:30" have none.
fn emoticons(text: &str) -> Vec<&'static str> {
    let m = matcher();
    let alnum_at = |s: &str, last: bool| {
        let c = if last {
            s.chars().next_back()
        } else {
            s.chars().next()
        };
        c.is_some_and(char::is_alphanumeric)
    };
    let mut out: Vec<&str> = m
        .fixed
        .find_iter(text)
        .filter(|f| {
            let s = f.as_str();
            let before = alnum_at(s, false) && alnum_at(&text[..f.start()], true);
            let after = alnum_at(s, true) && alnum_at(&text[f.end()..], false);
            !before && !after
        })
        .map(|f| m.labels[f.as_str()])
        .collect();
    for (re, label) in &m.runs {
        out.extend(re.find_iter(text).map(|_| *label));
    }
    out
}

/// Punctuation labels of `text`: each run of `!` and `?` counts once, as does each
/// run of three or more dots or an ellipsis character.
fn punctuation(text: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    let is_mark = |c: char| matches!(c, '!' | '?' | '！' | '？');
    while let Some(c) = chars.next() {
        match c {
            c if is_mark(c) => {
                let (mut bangs, mut questions) = (0, 0);
                let mut next = Some(c);
                while let Some(m) = next {
                    if matches!(m, '!' | '！') {
                        bangs += 1;
                    } else {
                        questions += 1;
                    }
                    next = chars.next_if(|&n| is_mark(n));
                }
                out.push(match (bangs, questions) {
                    (_, 0) if bangs >= 2 => "!!",
                    (_, 0) => "!",
                    (0, _) if questions >= 2 => "??",
                    (0, _) => "?",
                    _ => "?!",
                });
            }
            '…' => out.push("..."),
            '.' => {
                let mut dots = 1;
                while chars.peek() == Some(&'.') {
                    chars.next();
                    dots += 1;
                }
                if dots >= 3 {
                    out.push("...");
                }
            }
            _ => {}
        }
    }
    out
}

/// Counts by label for each person.
#[derive(Default)]
struct Labels(BTreeMap<String, Vec<i64>>);

impl Labels {
    fn add(&mut self, label: &str, p: usize, people: usize) {
        if let Some(slot) = self.0.get_mut(label) {
            slot[p] += 1;
        } else {
            let mut slot = vec![0; people];
            slot[p] = 1;
            self.0.insert(label.to_owned(), slot);
        }
    }

    /// Most used first, ties by label.
    fn ranked(self, limit: usize) -> Vec<LabelCount> {
        let mut v: Vec<LabelCount> = self
            .0
            .into_iter()
            .map(|(label, by_person)| LabelCount {
                label,
                total: by_person.iter().sum(),
                by_person,
            })
            .collect();
        v.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.label.cmp(&b.label)));
        v.truncate(limit);
        v
    }
}

#[derive(Default)]
struct PersonAcc {
    messages: i64,
    emoji: i64,
    messages_with_emoji: i64,
    stretched: i64,
    all_caps: i64,
}

pub fn emoji(conn: &Connection, filter: &StatsFilter) -> Result<EmojiStats> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    let people = people(conn, filter)?;
    let n = people.len();
    let index: HashMap<i64, usize> = people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut each: Vec<PersonAcc> = (0..n).map(|_| PersonAcc::default()).collect();
    // Everyone's emoji, selected or not, for distinctive emoji.
    let mut everyone: HashMap<i64, HashMap<&'static str, i64>> = HashMap::new();
    let mut top = Labels::default();
    let mut runs = Labels::default();
    let mut emoticon_counts = Labels::default();
    let mut marks = Labels::default();
    let mut laughs = Labels::default();
    let mut stretched: HashMap<String, (String, Vec<i64>)> = HashMap::new();
    let mut months: BTreeMap<i32, Vec<i64>> = BTreeMap::new();

    scan::for_each(conn, filter, scan::Detail::Text, |row, selected| {
        let p = index.get(&row.participant_id).copied().filter(|_| selected);
        let month = month_index_of_day(day_of(row.ts_minute));
        if let Some(p) = p {
            each[p].messages += 1;
            months.entry(month).or_insert_with(|| vec![0; n]);
        }
        let Some(raw) = row.text.as_deref().filter(|_| row.kind.has_text()) else {
            return;
        };
        let clean = text::strip_urls(raw);
        let found = emoji_in(&clean);
        let counts = everyone.entry(row.participant_id).or_default();
        for (e, _) in &found {
            *counts.entry(e).or_default() += 1;
        }
        let Some(p) = p else {
            return;
        };
        if let Some(slot) = months.get_mut(&month) {
            slot[p] += found.len() as i64;
        }
        let acc = &mut each[p];
        acc.emoji += found.len() as i64;
        acc.messages_with_emoji += i64::from(!found.is_empty());
        acc.all_caps += i64::from(text::letter_case(&clean) == Some(Case::Upper));
        for (e, _) in &found {
            top.add(e, p, n);
            if LAUGH_EMOJI.contains(e) {
                laughs.add(e, p, n);
            }
        }
        for s in sequences(&found) {
            runs.add(&s, p, n);
        }
        for label in emoticons(&clean) {
            emoticon_counts.add(label, p, n);
        }
        for label in punctuation(&clean) {
            marks.add(label, p, n);
        }
        for t in text::tokens(&clean) {
            if let Some(kind) = lexicon::laugh_kind(&t.word) {
                laughs.add(kind.label(), p, n);
            } else if t.stretched {
                acc.stretched += 1;
                let raw = t.raw.to_lowercase();
                let (longest, by_person) = stretched
                    .entry(t.word)
                    .or_insert_with(|| (String::new(), vec![0; n]));
                if raw.chars().count() > longest.chars().count() {
                    *longest = raw;
                }
                by_person[p] += 1;
            }
        }
    })?;

    let empty = HashMap::new();
    let mut all: HashMap<&'static str, i64> = HashMap::new();
    for counts in everyone.values() {
        for (&e, &c) in counts {
            *all.entry(e).or_default() += c;
        }
    }
    let people_out: Vec<PersonEmoji> = people
        .iter()
        .enumerate()
        .map(|(p, &participant_id)| {
            let mine = everyone.get(&participant_id).unwrap_or(&empty);
            let acc = &each[p];
            PersonEmoji {
                participant_id,
                messages: acc.messages,
                emoji: acc.emoji,
                unique_emoji: mine.len() as i64,
                diversity: ratio(mine.len() as i64, acc.emoji),
                messages_with_emoji: acc.messages_with_emoji,
                emoji_share: ratio(acc.messages_with_emoji, acc.messages),
                distinctive: distinctive(mine, &all, MIN_DISTINCTIVE_COUNT, DISTINCTIVE, |_| false)
                    .into_iter()
                    .map(|(e, count, score)| DistinctiveEmoji {
                        emoji: e.to_owned(),
                        count,
                        score,
                    })
                    .collect(),
            }
        })
        .collect();

    let mut stretched: Vec<StretchedWord> = stretched
        .into_iter()
        .map(|(word, (longest, by_person))| StretchedWord {
            word,
            longest,
            total: by_person.iter().sum(),
            by_person,
        })
        .collect();
    stretched.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.word.cmp(&b.word)));
    stretched.truncate(STRETCHED);

    let messages: i64 = each.iter().map(|a| a.messages).sum();
    let emoji: i64 = each.iter().map(|a| a.emoji).sum();
    let with_emoji: i64 = each.iter().map(|a| a.messages_with_emoji).sum();
    let unique = top.0.len() as i64;
    Ok(EmojiStats {
        messages,
        emoji,
        unique_emoji: unique,
        diversity: ratio(unique, emoji),
        messages_with_emoji: with_emoji,
        emoji_share: ratio(with_emoji, messages),
        people: people_out,
        top_emoji: top.ranked(TOP_EMOJI),
        sequences: runs.ranked(SEQUENCES),
        months: dense_months(months, n),
        expressions: Expressions {
            emoticons: emoticon_counts.ranked(usize::MAX),
            punctuation: marks.ranked(usize::MAX),
            stretched,
            stretched_by_person: each.iter().map(|a| a.stretched).collect(),
            all_caps_by_person: each.iter().map(|a| a.all_caps).collect(),
            laughter: laughs.ranked(Laugh::ALL.len() + LAUGH_EMOJI.len()),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emoji_list(text: &str) -> Vec<&'static str> {
        emoji_in(text).into_iter().map(|(e, _)| e).collect()
    }

    #[test]
    fn emoji_are_whole_grapheme_clusters() {
        // Skin tone, family (joined with zero-width joiners), flag, heart.
        assert_eq!(emoji_list("👍🏽 👨‍👩‍👧 🇰🇷 ❤️"), vec!["👍🏽", "👨‍👩‍👧", "🇰🇷", "❤️"]);
        // Without the variation selector it is still the same heart.
        assert_eq!(emoji_list("❤"), vec!["❤️"]);
        assert_eq!(emoji_list("1 # * a 안녕 ㅋ"), Vec::<&str>::new());
        assert_eq!(emoji_list("1️⃣"), vec!["1️⃣"]);
    }

    #[test]
    fn adjacent_emoji_form_sequences() {
        let found = emoji_in("ok 😂😂 then 🔥 ❤️🔥🎉!");
        assert_eq!(sequences(&found), vec!["😂😂", "❤️🔥🎉"]);
        let long = "😂".repeat(12);
        assert_eq!(sequences(&emoji_in(&long)), vec!["😂".repeat(MAX_SEQUENCE)]);
    }

    #[test]
    fn emoticons_need_clean_edges() {
        assert_eq!(emoticons("hi :) and :-) xD"), vec![":)", ":)", "xD"]);
        assert!(emoticons("xDrive at 10:30 or 3:Dx").is_empty());
        assert_eq!(emoticons("ok:D <3"), vec![":D", "<3"]);
        assert_eq!(
            emoticons("진짜ㅠㅠㅠ ㅜㅜ ^^^ ;;"),
            vec!["^^", ";;", "ㅠㅠ", "ㅠㅠ"]
        );
    }

    #[test]
    fn punctuation_runs_count_once() {
        assert_eq!(
            punctuation("what?! no!!! why? ok. so... hm…"),
            vec!["?!", "!!", "?", "...", "..."]
        );
        assert_eq!(punctuation("a.b.. ??"), vec!["??"]);
    }
}
