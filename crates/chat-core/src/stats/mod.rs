// SPDX-License-Identifier: AGPL-3.0-or-later

//! Statistics for one chat, computed on demand from the library.
//!
//! Reaction notices ("Reacted 😂 to your message") are not messages; likes are.
//! Times are UTC minutes. Hours, weekdays, and days follow `StatsFilter::time_zone`
//! for the call, and stay on UTC when that zone is missing or unknown.

mod activity;
mod calendar;
mod compare;
mod drill;
mod emoji;
mod interactions;
mod lexicon;
mod overview;
mod records;
mod scan;
mod sessions;
mod text;
mod words;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::{query, Result};

pub use compare::{compare, Comparison, MarkCount, PersonComparison};
pub use drill::{drill, DrillQuery, LetterCase, ReplyLength, SessionEdge};
pub use emoji::{
    emoji, DistinctiveEmoji, EmojiStats, Expressions, LabelCount, PersonEmoji, StretchedWord,
};
pub use interactions::{
    interactions, HourResponses, Interactions, PersonInteractions, Response, ResponseBucket,
    ResponseSummary, Run,
};
pub use lexicon::{Category, Laugh};

pub use activity::{
    activity, Activity, DayBounds, DayMinute, DayPoint, LateNight, Point, Streak, WeekSplit,
    YearCount,
};
pub use overview::{overview, Bucket, MonthCount, Overview, PersonTotals, Totals};
pub use records::{records, DayRecord, DayWordRecord, MessageRecord, PeriodRecord, Records};
pub use scan::MediaCounts;
pub use sessions::{session_list, Gap, SessionInfo, SessionList, SessionStats, SessionSummary};
pub use words::{
    word_timeline, words, Capitalization, CategoryCount, Distinctive, PersonWords, RepeatRecord,
    Term, WordCount, WordRecord, WordStats, WordTimeline,
};

const DEFAULT_SESSION_GAP_MIN: i64 = 30;
const MAX_SESSION_GAP_MIN: i64 = 24 * 60;
const DEFAULT_RESPONSE_MAX_MIN: i64 = 6 * 60;
const MAX_RESPONSE_MAX_MIN: i64 = 7 * 24 * 60;

/// Which messages of a chat the statistics cover.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsFilter {
    pub thread_id: i64,
    /// Inclusive, in wall-clock minutes.
    pub from_minute: Option<i64>,
    /// Inclusive, in wall-clock minutes.
    pub to_minute: Option<i64>,
    /// Empty means everyone.
    #[serde(default)]
    pub participant_ids: Vec<i64>,
    /// IANA zone for hours, weekdays, and days. Missing or unknown means UTC.
    #[serde(default)]
    pub time_zone: Option<String>,
}

/// User-adjustable definitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StatsOptions {
    /// A silence longer than this starts a new conversation session.
    pub session_gap_min: i64,
    /// Words left out of word rankings on top of the built-in stop words.
    pub extra_stop_words: Vec<String>,
    /// Built-in stop words that should be counted after all.
    pub removed_stop_words: Vec<String>,
    /// A reply that comes later than this is not counted as a response.
    pub response_max_min: i64,
    /// Message kinds (`like`, `media`, `share`, `link`) treated as absent when pairing
    /// replies and counting runs of messages.
    pub response_exclude_kinds: Vec<String>,
}

impl Default for StatsOptions {
    fn default() -> Self {
        Self {
            session_gap_min: DEFAULT_SESSION_GAP_MIN,
            extra_stop_words: Vec::new(),
            removed_stop_words: Vec::new(),
            response_max_min: DEFAULT_RESPONSE_MAX_MIN,
            response_exclude_kinds: Vec::new(),
        }
    }
}

impl StatsOptions {
    /// The session gap limited to 1 minute .. 1 day.
    pub fn session_gap(&self) -> i64 {
        self.session_gap_min.clamp(1, MAX_SESSION_GAP_MIN)
    }

    /// The longest counted response time, limited to 1 minute .. 7 days.
    pub fn response_max(&self) -> i64 {
        self.response_max_min.clamp(1, MAX_RESPONSE_MAX_MIN)
    }

    /// Whether messages of `kind` are left out of reply pairing.
    pub(crate) fn excludes(&self, kind: scan::Kind) -> bool {
        self.response_exclude_kinds
            .iter()
            .any(|k| scan::Kind::from_name(k) == Some(kind))
    }
}

/// The time span of a chat's messages, for building period choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bounds {
    pub first_minute: i64,
    pub last_minute: i64,
    pub messages: i64,
}

/// First and last message time of a chat, or `None` when it has no messages.
pub fn bounds(conn: &Connection, thread_id: i64) -> Result<Option<Bounds>> {
    let (first, last, messages): (Option<i64>, Option<i64>, i64) = conn.query_row(
        "SELECT MIN(ts_minute), MAX(ts_minute), COUNT(*) FROM messages
         WHERE thread_id = ?1 AND kind != 'reaction_notice'",
        params![thread_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(match (first, last) {
        (Some(first_minute), Some(last_minute)) => Some(Bounds {
            first_minute,
            last_minute,
            messages,
        }),
        _ => None,
    })
}

/// Participant ids a result reports on, in `query::participants` order: the selected
/// people, or everyone in the chat. People without messages are included.
fn people(conn: &Connection, filter: &StatsFilter) -> Result<Vec<i64>> {
    Ok(query::participants(conn, filter.thread_id)?
        .into_iter()
        .map(|p| p.id)
        .filter(|&id| filter.selects(id))
        .collect())
}

/// `a / b`, or 0 when `b` is 0, so results never contain NaN.
fn ratio(a: i64, b: i64) -> f64 {
    if b == 0 {
        0.0
    } else {
        a as f64 / b as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratio_never_divides_by_zero() {
        assert_eq!(ratio(3, 0), 0.0);
        assert_eq!(ratio(3, 2), 1.5);
    }

    #[test]
    fn session_gap_is_clamped() {
        let gap = |m| {
            StatsOptions {
                session_gap_min: m,
                ..Default::default()
            }
            .session_gap()
        };
        assert_eq!(gap(0), 1);
        assert_eq!(gap(30), 30);
        assert_eq!(gap(100_000), 1440);
    }

    #[test]
    fn response_max_is_clamped() {
        let max = |m| {
            StatsOptions {
                response_max_min: m,
                ..Default::default()
            }
            .response_max()
        };
        assert_eq!(max(-5), 1);
        assert_eq!(max(360), 360);
        assert_eq!(max(1_000_000), 10_080);
    }

    #[test]
    fn excluded_kinds_ignore_unknown_names() {
        let o = StatsOptions {
            response_exclude_kinds: vec!["like".into(), "pizza".into()],
            ..Default::default()
        };
        assert!(o.excludes(scan::Kind::Like));
        assert!(!o.excludes(scan::Kind::Text));
        assert!(!o.excludes(scan::Kind::Media));
        assert_eq!(scan::Kind::from_name("pizza"), None);
        assert_eq!(scan::Kind::from_name("share"), Some(scan::Kind::Share));
    }

    #[test]
    fn options_default_when_fields_are_missing() {
        let o: StatsOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(o.session_gap(), 30);
        assert!(o.extra_stop_words.is_empty() && o.removed_stop_words.is_empty());
        assert_eq!(o.response_max(), 360);
        assert!(o.response_exclude_kinds.is_empty());
        let o: StatsOptions =
            serde_json::from_str(r#"{"responseMaxMin":60,"responseExcludeKinds":["like"]}"#)
                .unwrap();
        assert_eq!((o.response_max(), o.response_exclude_kinds.len()), (60, 1));
        let o: StatsOptions =
            serde_json::from_str(r#"{"extraStopWords":["pizza"],"removedStopWords":["the"]}"#)
                .unwrap();
        assert_eq!((o.extra_stop_words.len(), o.session_gap()), (1, 30));
        let f: StatsFilter = serde_json::from_str(r#"{"threadId":3}"#).unwrap();
        assert_eq!(f.thread_id, 3);
        assert!(f.participant_ids.is_empty());
    }
}
