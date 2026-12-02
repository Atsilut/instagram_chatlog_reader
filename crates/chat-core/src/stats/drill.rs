// SPDX-License-Identifier: AGPL-3.0-or-later

//! The messages behind a statistic, so a chart or table entry can list them. As in
//! every other result, only the people the filter selects count.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::calendar::{
    day_of, first_day_of_month, hour_of, month_index_of_day, weekday_of_day, year_of_day,
    MINUTES_PER_DAY,
};
use super::emoji::emoji_in;
use super::interactions::{ReplyPairer, Step};
use super::lexicon::{self, Category};
use super::scan::{self, Detail, Row};
use super::words::{occurrences, query_words};
use super::{text, StatsFilter, StatsOptions};
use crate::import::SEQ_PER_MINUTE;
use crate::Result;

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
}

impl DrillQuery {
    /// The inclusive minutes the query can match, so the scan reads only those.
    fn span(&self) -> Option<(i64, i64)> {
        let days = |first: i64, next: i64| (first * MINUTES_PER_DAY, next * MINUTES_PER_DAY - 1);
        match *self {
            Self::Day { day } => Some(days(day, day + 1)),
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

/// Ids of the selected people's messages that `query` matches, in `sort_key` order.
pub fn drill(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
    query: &DrillQuery,
) -> Result<Vec<i64>> {
    let mut ids = Vec::new();
    if let DrillQuery::ResponseBucket { min, max } = *query {
        let mut pairer = ReplyPairer::new(options);
        scan::for_each(conn, filter, Detail::Time, |row, selected| {
            if let Step::Started {
                response: Some(r), ..
            } = pairer.push(row)
            {
                if selected && (min..=max).contains(&r.minutes) {
                    ids.push(row.id);
                }
            }
        })?;
        return Ok(ids);
    }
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
