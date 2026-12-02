// SPDX-License-Identifier: AGPL-3.0-or-later

//! Historical extremes: the longest and shortest messages, the busiest days, months
//! and years, the longest conversation and silence, the fastest and slowest replies,
//! and the longest runs of messages. Every record can be opened in the chat.

use std::collections::{BTreeMap, HashMap};

use rusqlite::Connection;
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use super::calendar::{apply_zone, day_of, month_index_of_day, year_of_day};
use super::emoji::emoji_in;
use super::interactions::{self, Response, Run};
use super::lexicon::StopWords;
use super::scan::{self, Detail};
use super::sessions::{Gap, SessionBuilder, SessionInfo};
use super::{text, StatsFilter, StatsOptions};
use crate::Result;

/// Grapheme clusters of a message kept to show it.
const PREVIEW: usize = 120;

/// A message and the number that made it a record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRecord {
    pub participant_id: i64,
    pub sort_key: i64,
    pub minute: i64,
    pub value: i64,
    /// The start of the message's text.
    pub preview: String,
}

/// A day and its count, with the day's first message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayRecord {
    /// Days since 1970-01-01.
    pub day: i64,
    pub value: i64,
    pub sort_key: i64,
}

/// A month (`year * 12 + month0`) or a year and its message count, with its first message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodRecord {
    pub period: i32,
    pub value: i64,
    pub sort_key: i64,
}

/// The word written most often on one day, with its first use that day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayWordRecord {
    pub day: i64,
    pub word: String,
    pub count: i64,
    pub sort_key: i64,
}

/// Each record is `None` when nothing in the period qualifies. Every record,
/// including conversations and silences, covers the selected people.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Records {
    /// In characters of written text, URLs aside.
    pub longest_message: Option<MessageRecord>,
    pub shortest_message: Option<MessageRecord>,
    pub most_emoji_message: Option<MessageRecord>,
    pub most_messages_day: Option<DayRecord>,
    pub most_words_day: Option<DayRecord>,
    /// Attachments, shared posts included.
    pub most_media_day: Option<DayRecord>,
    pub most_active_month: Option<PeriodRecord>,
    pub most_active_year: Option<PeriodRecord>,
    /// Stop words left out.
    pub top_word_day: Option<DayWordRecord>,
    pub longest_conversation: Option<SessionInfo>,
    pub longest_silence: Option<Gap>,
    pub fastest_response: Option<Response>,
    pub slowest_response: Option<Response>,
    /// The run with the most messages.
    pub most_consecutive: Option<Run>,
    /// The longest-lasting run without a silence longer than the session gap.
    pub longest_streak: Option<Run>,
}

/// Keeps `value` when it beats `best` by `key`; the earlier one wins a tie.
fn keep<T, K: PartialOrd>(best: &mut Option<T>, value: T, key: impl Fn(&T) -> K) {
    if best.as_ref().is_none_or(|b| key(&value) > key(b)) {
        *best = Some(value);
    }
}

fn preview(text: &str) -> String {
    text.trim().graphemes(true).take(PREVIEW).collect()
}

/// One day's counts, finished when the next day starts.
struct Day {
    day: i64,
    sort_key: i64,
    messages: i64,
    words: i64,
    media: i64,
    /// Count and first use of each word.
    counts: HashMap<String, (i64, i64)>,
}

impl Day {
    fn new(day: i64, sort_key: i64) -> Self {
        Self {
            day,
            sort_key,
            messages: 0,
            words: 0,
            media: 0,
            counts: HashMap::new(),
        }
    }
}

#[derive(Default)]
struct DayBests {
    messages: Option<DayRecord>,
    words: Option<DayRecord>,
    media: Option<DayRecord>,
    word: Option<DayWordRecord>,
}

impl DayBests {
    fn finish(&mut self, d: Day) {
        let record = |value| DayRecord {
            day: d.day,
            value,
            sort_key: d.sort_key,
        };
        keep(&mut self.messages, record(d.messages), |r| r.value);
        if d.words > 0 {
            keep(&mut self.words, record(d.words), |r| r.value);
        }
        if d.media > 0 {
            keep(&mut self.media, record(d.media), |r| r.value);
        }
        let top = d
            .counts
            .into_iter()
            .max_by(|a, b| a.1 .0.cmp(&b.1 .0).then(b.1 .1.cmp(&a.1 .1)));
        if let Some((word, (count, sort_key))) = top {
            let r = DayWordRecord {
                day: d.day,
                word,
                count,
                sort_key,
            };
            keep(&mut self.word, r, |r| r.count);
        }
    }
}

/// The busiest key of `periods`, which hold a count and the first message of each.
fn busiest(periods: &BTreeMap<i32, (i64, i64)>) -> Option<PeriodRecord> {
    let mut best = None;
    for (&period, &(value, sort_key)) in periods {
        keep(
            &mut best,
            PeriodRecord {
                period,
                value,
                sort_key,
            },
            |r| r.value,
        );
    }
    best
}

pub fn records(conn: &Connection, filter: &StatsFilter, options: &StatsOptions) -> Result<Records> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    let stop = StopWords::new(options);
    let mut sessions = SessionBuilder::new(options.session_gap());
    let mut out = Records::default();
    let mut days = DayBests::default();
    let mut day: Option<Day> = None;
    let mut months: BTreeMap<i32, (i64, i64)> = BTreeMap::new();
    let mut years: BTreeMap<i32, (i64, i64)> = BTreeMap::new();

    scan::for_each(conn, filter, Detail::Full, |row, selected| {
        if !selected {
            return;
        }
        sessions.push(row.ts_minute, row.sort_key);
        let today = day_of(row.ts_minute);
        if day.as_ref().is_none_or(|d| d.day != today) {
            if let Some(done) = day.replace(Day::new(today, row.sort_key)) {
                days.finish(done);
            }
        }
        let d = day.as_mut().expect("day was just set");
        d.messages += 1;
        d.media += row.media.total();
        let month = month_index_of_day(today);
        for (map, key) in [(&mut months, month), (&mut years, year_of_day(today))] {
            map.entry(key).or_insert((0, row.sort_key)).0 += 1;
        }

        let Some(raw) = row.text.as_deref().filter(|_| row.kind.has_text()) else {
            return;
        };
        let clean = text::strip_urls(raw);
        let m = text::measure(&clean);
        if m.chars == 0 {
            return;
        }
        d.words += m.words as i64;
        for t in text::tokens(&clean) {
            if !stop.contains(&t.word) {
                d.counts.entry(t.word).or_insert((0, row.sort_key)).0 += 1;
            }
        }
        let record = |value: i64| MessageRecord {
            participant_id: row.participant_id,
            sort_key: row.sort_key,
            minute: row.ts_minute,
            value,
            preview: preview(&clean),
        };
        let chars = m.chars as i64;
        if out.longest_message.as_ref().is_none_or(|r| chars > r.value) {
            out.longest_message = Some(record(chars));
        }
        if out
            .shortest_message
            .as_ref()
            .is_none_or(|r| chars < r.value)
        {
            out.shortest_message = Some(record(chars));
        }
        let emoji = emoji_in(&clean).len() as i64;
        if emoji > 0
            && out
                .most_emoji_message
                .as_ref()
                .is_none_or(|r| emoji > r.value)
        {
            out.most_emoji_message = Some(record(emoji));
        }
    })?;
    if let Some(done) = day.take() {
        days.finish(done);
    }
    let (session_stats, gap) = sessions.finish();
    let i = interactions::interactions(conn, filter, options)?;

    Ok(Records {
        most_messages_day: days.messages,
        most_words_day: days.words,
        most_media_day: days.media,
        top_word_day: days.word,
        most_active_month: busiest(&months),
        most_active_year: busiest(&years),
        longest_conversation: session_stats.longest,
        longest_silence: gap,
        fastest_response: i.responses.fastest,
        slowest_response: i.responses.slowest,
        most_consecutive: i.longest_run,
        longest_streak: i.longest_streak,
        ..out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_prefers_the_earlier_of_equals() {
        let mut best = None;
        for (value, id) in [(2, 'a'), (5, 'b'), (5, 'c'), (1, 'd')] {
            keep(&mut best, (value, id), |v| v.0);
        }
        assert_eq!(best, Some((5, 'b')));
    }

    #[test]
    fn previews_keep_whole_graphemes() {
        let long = "👍🏽".repeat(200);
        assert_eq!(preview(&long).graphemes(true).count(), PREVIEW);
        assert_eq!(preview("  hi  "), "hi");
    }

    #[test]
    fn a_day_keeps_its_most_used_word_and_first_use() {
        let mut bests = DayBests::default();
        let mut d = Day::new(3, 10);
        d.messages = 2;
        d.counts.insert("pizza".into(), (2, 12));
        d.counts.insert("pasta".into(), (2, 11));
        d.counts.insert("soup".into(), (1, 10));
        bests.finish(d);
        let w = bests.word.unwrap();
        assert_eq!((w.word.as_str(), w.count, w.sort_key), ("pasta", 2, 11));
        assert_eq!(bests.messages.unwrap().value, 2);
        assert_eq!(bests.words, None);
        assert_eq!(bests.media, None);
    }
}
