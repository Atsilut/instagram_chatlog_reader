// SPDX-License-Identifier: AGPL-3.0-or-later

//! The messages behind a statistic, so a chart or table entry can list them. As in
//! every other result, only the people the filter selects count.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::calendar::{
    apply_zone, day_of, first_day_of_month, hour_of, month_index_of_day, utc_minute_of_civil,
    weekday_of_day, year_of_day, MINUTES_PER_DAY,
};
use super::emoji::emoji_in;
use super::interactions::{
    self, percentile, ReplyPairer, Step, LONG_REPLY_PERCENTILE, SHORT_REPLY_WORDS,
};
use super::lexicon::{self, Category};
use super::scan::{self, Detail, Row};
use super::sessions::SessionBuilder;
use super::text::Case;
use super::words::{occurrences, query_words};
use super::{text, StatsFilter, StatsOptions};
use crate::import::SEQ_PER_MINUTE;
use crate::Result;

/// How a message uses capital letters, matching the Words tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LetterCase {
    Lower,
    Capitalized,
    Upper,
    Mixed,
}

/// The first or last message of a conversation session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionEdge {
    Start,
    End,
}

/// A short reply or one longer than the 90th percentile of reply word counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplyLength {
    Short,
    Long,
}

/// What to list. Days count from 1970-01-01, weekdays from Sunday = 0, and months are
/// `year * 12 + month0`, as in the statistics results.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DrillQuery {
    Day {
        day: i64,
    },
    /// An hour of the day, on one weekday only when `weekday` is set.
    Hour {
        hour: u8,
        #[serde(default)]
        weekday: Option<u8>,
    },
    Weekday {
        weekday: u8,
    },
    Month {
        month: i32,
    },
    Year {
        year: i32,
    },
    /// A conversation session, from its first to its last message.
    Session {
        first_sort_key: i64,
        last_sort_key: i64,
    },
    /// A word in any spelling that counts as it ("soooo" for "so").
    Word {
        word: String,
    },
    /// Consecutive words within one message.
    Phrase {
        phrase: String,
    },
    Emoji {
        emoji: String,
    },
    /// Messages with at least one word of the category.
    Category {
        category: Category,
    },
    /// Replies that took `min..=max` minutes, as in the response-time histogram.
    ResponseBucket {
        min: i64,
        max: i64,
    },
    /// Every selected message in the filter; used to list one person's messages.
    Messages,
    /// Text messages whose character count falls in `min..=max`. `max` is open when absent.
    LengthBucket {
        min: u32,
        max: Option<u32>,
    },
    /// Text messages whose word count falls in `min..=max`. `max` is open when absent.
    WordBucket {
        min: u32,
        max: Option<u32>,
    },
    Capitalization {
        pattern: LetterCase,
    },
    /// Replies to a message sent during `hour`.
    ResponseHour {
        hour: u8,
    },
    SessionEdge {
        edge: SessionEdge,
    },
    Questions,
    /// Messages that belong to a run of two or more from the same person.
    DoubleTexts,
    ReplyLength {
        length: ReplyLength,
    },
    /// Hours of the day from `from` through `to`, inclusive.
    HourSpan {
        from: u8,
        to: u8,
    },
    Weekdays {
        weekdays: Vec<u8>,
    },
    /// Days from `first_day` through `last_day`, inclusive.
    DaySpan {
        first_day: i64,
        last_day: i64,
    },
    /// Messages that still have written text after URLs are removed.
    HasText,
    HasEmoji,
    HasMedia,
    HasLink,
}

impl DrillQuery {
    /// The inclusive minutes the query can match, so the scan reads only those.
    fn span(&self) -> Option<(i64, i64)> {
        let days = |first: i64, next: i64| {
            (
                utc_minute_of_civil(first * MINUTES_PER_DAY),
                utc_minute_of_civil(next * MINUTES_PER_DAY) - 1,
            )
        };
        match *self {
            Self::Day { day } => Some(days(day, day + 1)),
            Self::DaySpan {
                first_day,
                last_day,
            } => Some(days(first_day, last_day.saturating_add(1))),
            Self::Month { month } => Some(days(
                first_day_of_month(month),
                first_day_of_month(month + 1),
            )),
            Self::Year { year } => Some(days(
                first_day_of_month(year * 12),
                first_day_of_month((year + 1) * 12),
            )),
            Self::Session {
                first_sort_key,
                last_sort_key,
            } => Some((
                first_sort_key.div_euclid(SEQ_PER_MINUTE),
                last_sort_key.div_euclid(SEQ_PER_MINUTE),
            )),
            _ => None,
        }
    }
}

/// A query prepared for matching messages.
enum Matcher<'q> {
    Time(&'q DrillQuery),
    /// Consecutive counted words, as the word timeline matches them.
    Words(Vec<String>),
    Emoji(&'q str),
    Category(Category),
}

impl<'q> Matcher<'q> {
    fn new(query: &'q DrillQuery) -> Self {
        match query {
            DrillQuery::Word { word: text } | DrillQuery::Phrase { phrase: text } => {
                Self::Words(query_words(text))
            }
            DrillQuery::Emoji { emoji } => Self::Emoji(emoji),
            &DrillQuery::Category { category } => Self::Category(category),
            _ => Self::Time(query),
        }
    }

    fn detail(&self) -> Detail {
        match self {
            Self::Time(
                DrillQuery::LengthBucket { .. }
                | DrillQuery::WordBucket { .. }
                | DrillQuery::Capitalization { .. }
                | DrillQuery::Questions
                | DrillQuery::HasText
                | DrillQuery::HasEmoji,
            ) => Detail::Text,
            Self::Time(DrillQuery::HasMedia | DrillQuery::HasLink) => Detail::Full,
            Self::Time(_) => Detail::Time,
            _ => Detail::Text,
        }
    }

    fn matches(&self, row: &Row) -> bool {
        let day = day_of(row.ts_minute);
        let clean = || {
            row.text
                .as_deref()
                .filter(|_| row.kind.has_text())
                .map(text::strip_urls)
        };
        match *self {
            Self::Words(ref words) => clean().is_some_and(|t| occurrences(&t, words) > 0),
            Self::Emoji(emoji) => {
                clean().is_some_and(|t| emoji_in(&t).iter().any(|&(e, _)| e == emoji))
            }
            Self::Category(category) => clean().is_some_and(|t| {
                text::tokens(&t)
                    .iter()
                    .any(|w| lexicon::categories(&w.word).any(|c| c == category))
            }),
            Self::Time(&DrillQuery::Day { day: d }) => day == d,
            Self::Time(&DrillQuery::Hour { hour, weekday }) => {
                hour_of(row.ts_minute) == hour as usize
                    && weekday.is_none_or(|w| weekday_of_day(day) == w as usize)
            }
            Self::Time(&DrillQuery::Weekday { weekday }) => weekday_of_day(day) == weekday as usize,
            Self::Time(&DrillQuery::Month { month }) => month_index_of_day(day) == month,
            Self::Time(&DrillQuery::Year { year }) => year_of_day(day) == year,
            Self::Time(&DrillQuery::Session {
                first_sort_key,
                last_sort_key,
            }) => (first_sort_key..=last_sort_key).contains(&row.sort_key),
            Self::Time(&DrillQuery::Messages) => true,
            Self::Time(&DrillQuery::LengthBucket { min, max }) => {
                let measured = text::measure(clean().as_deref().unwrap_or(""));
                measured.chars > 0 && in_bucket(measured.chars, min, max)
            }
            Self::Time(&DrillQuery::WordBucket { min, max }) => in_bucket(
                text::measure(clean().as_deref().unwrap_or("")).words,
                min,
                max,
            ),
            Self::Time(&DrillQuery::Capitalization { pattern }) => clean()
                .as_deref()
                .and_then(text::letter_case)
                .is_some_and(|case| letter_case(case) == pattern),
            Self::Time(&DrillQuery::Questions) => {
                clean().is_some_and(|t| interactions::is_question(&t))
            }
            Self::Time(&DrillQuery::HourSpan { from, to }) => {
                (from as usize..=to as usize).contains(&hour_of(row.ts_minute))
            }
            Self::Time(DrillQuery::Weekdays { weekdays }) => {
                weekdays.contains(&(weekday_of_day(day) as u8))
            }
            Self::Time(&DrillQuery::DaySpan {
                first_day,
                last_day,
            }) => (first_day..=last_day).contains(&day),
            Self::Time(&DrillQuery::HasText) => {
                text::measure(clean().as_deref().unwrap_or("")).chars > 0
            }
            Self::Time(&DrillQuery::HasEmoji) => clean().is_some_and(|t| !emoji_in(&t).is_empty()),
            Self::Time(&DrillQuery::HasMedia) => row.media.total() > 0,
            Self::Time(&DrillQuery::HasLink) => row.links > 0,
            Self::Time(_) => false,
        }
    }
}

/// `filter` limited to the minutes `query` can match.
fn narrowed(filter: &StatsFilter, query: &DrillQuery) -> StatsFilter {
    let mut f = filter.clone();
    if let Some((lo, hi)) = query.span() {
        f.from_minute = Some(f.from_minute.map_or(lo, |m| m.max(lo)));
        f.to_minute = Some(f.to_minute.map_or(hi, |m| m.min(hi)));
    }
    f
}

fn in_bucket(value: u32, min: u32, max: Option<u32>) -> bool {
    value >= min && max.is_none_or(|max| value <= max)
}

fn letter_case(case: Case) -> LetterCase {
    match case {
        Case::Lower => LetterCase::Lower,
        Case::Capitalized => LetterCase::Capitalized,
        Case::Upper => LetterCase::Upper,
        Case::Mixed => LetterCase::Mixed,
    }
}

struct ReplyHit {
    id: i64,
    minutes: i64,
    minute: i64,
    /// Word count when the reply has written text.
    words: Option<u32>,
}

fn reply_hits(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
    with_text: bool,
) -> Result<Vec<ReplyHit>> {
    let mut hits = Vec::new();
    let mut pairer = ReplyPairer::new(options);
    let detail = if with_text {
        Detail::Text
    } else {
        Detail::Time
    };
    scan::for_each(conn, filter, detail, |row, selected| {
        let measured = row
            .text
            .as_deref()
            .filter(|_| row.kind.has_text())
            .map(text::strip_urls)
            .map(|t| text::measure(&t))
            .unwrap_or_default();
        if let Step::Started {
            response: Some(r), ..
        } = pairer.push(row)
        {
            if selected {
                hits.push(ReplyHit {
                    id: row.id,
                    minutes: r.minutes,
                    minute: r.minute,
                    words: (measured.chars > 0).then_some(measured.words),
                });
            }
        }
    })?;
    Ok(hits)
}

fn session_edge_ids(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
    edge: SessionEdge,
) -> Result<Vec<i64>> {
    let mut builder = SessionBuilder::new(options.session_gap());
    let mut previous: Option<i64> = None;
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    scan::for_each(conn, filter, Detail::Time, |row, selected| {
        if !selected {
            return;
        }
        if builder.push(row.ts_minute, row.sort_key) {
            if let Some(id) = previous {
                ends.push(id);
            }
            starts.push(row.id);
        }
        previous = Some(row.id);
    })?;
    if let Some(id) = previous {
        ends.push(id);
    }
    Ok(match edge {
        SessionEdge::Start => starts,
        SessionEdge::End => ends,
    })
}

fn double_text_ids(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
) -> Result<Vec<i64>> {
    let mut ids = Vec::new();
    let mut open_sender: Option<i64> = None;
    let mut run_ids: Vec<i64> = Vec::new();
    let mut run_messages = 0i64;
    let flush = |ids: &mut Vec<i64>, run_ids: &mut Vec<i64>, run_messages: i64| {
        if run_messages > 1 {
            ids.append(run_ids);
        } else {
            run_ids.clear();
        }
    };
    scan::for_each(conn, filter, Detail::Time, |row, selected| {
        if options.excludes(row.kind) {
            return;
        }
        if open_sender == Some(row.participant_id) {
            run_messages += 1;
            if selected {
                run_ids.push(row.id);
            }
            return;
        }
        flush(&mut ids, &mut run_ids, run_messages);
        open_sender = Some(row.participant_id);
        run_messages = 1;
        if selected {
            run_ids.push(row.id);
        }
    })?;
    flush(&mut ids, &mut run_ids, run_messages);
    Ok(ids)
}

/// Ids of the selected people's messages that `query` matches, in `sort_key` order.
pub fn drill(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
    query: &DrillQuery,
) -> Result<Vec<i64>> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    match *query {
        DrillQuery::ResponseBucket { min, max } => {
            let hits = reply_hits(conn, filter, options, false)?;
            return Ok(hits
                .into_iter()
                .filter(|h| (min..=max).contains(&h.minutes))
                .map(|h| h.id)
                .collect());
        }
        DrillQuery::ResponseHour { hour } => {
            let hits = reply_hits(conn, filter, options, false)?;
            return Ok(hits
                .into_iter()
                .filter(|h| hour_of(h.minute - h.minutes) == hour as usize)
                .map(|h| h.id)
                .collect());
        }
        DrillQuery::ReplyLength { length } => {
            let hits = reply_hits(conn, filter, options, true)?;
            let mut counts: Vec<u32> = hits.iter().filter_map(|h| h.words).collect();
            let threshold = percentile(&mut counts, LONG_REPLY_PERCENTILE);
            return Ok(hits
                .into_iter()
                .filter(|h| match (length, h.words) {
                    (ReplyLength::Short, Some(words)) => words <= SHORT_REPLY_WORDS,
                    (ReplyLength::Long, Some(words)) => words > threshold,
                    _ => false,
                })
                .map(|h| h.id)
                .collect());
        }
        DrillQuery::SessionEdge { edge } => {
            return session_edge_ids(conn, filter, options, edge);
        }
        DrillQuery::DoubleTexts => return double_text_ids(conn, filter, options),
        _ => {}
    }
    let mut ids = Vec::new();
    let matcher = Matcher::new(query);
    scan::for_each(
        conn,
        &narrowed(filter, query),
        matcher.detail(),
        |row, selected| {
            if selected && matcher.matches(row) {
                ids.push(row.id);
            }
        },
    )?;
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_read_from_camel_case_json() {
        let q: DrillQuery = serde_json::from_str(r#"{"kind":"hour","hour":9}"#).unwrap();
        assert_eq!(
            q,
            DrillQuery::Hour {
                hour: 9,
                weekday: None
            }
        );
        let q: DrillQuery =
            serde_json::from_str(r#"{"kind":"session","firstSortKey":1,"lastSortKey":2}"#).unwrap();
        assert_eq!(
            q,
            DrillQuery::Session {
                first_sort_key: 1,
                last_sort_key: 2
            }
        );
    }

    #[test]
    fn spans_keep_the_tighter_bound() {
        let filter = StatsFilter {
            from_minute: Some(20_270 * MINUTES_PER_DAY + 600),
            ..Default::default()
        };
        let f = narrowed(&filter, &DrillQuery::Day { day: 20_270 });
        assert_eq!(f.from_minute, Some(20_270 * MINUTES_PER_DAY + 600));
        assert_eq!(f.to_minute, Some(20_271 * MINUTES_PER_DAY - 1));
        let f = narrowed(&filter, &DrillQuery::Weekday { weekday: 2 });
        assert_eq!(f, filter);
        let (lo, hi) = DrillQuery::Year { year: 2025 }.span().unwrap();
        assert_eq!(hi - lo + 1, 365 * MINUTES_PER_DAY);
    }
}
