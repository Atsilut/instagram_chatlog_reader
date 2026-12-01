// SPDX-License-Identifier: AGPL-3.0-or-later

//! Statistics for one chat, computed on demand from the library.
//!
//! Reaction notices ("Reacted 😂 to your message") are not messages; likes are.
//! Times are wall-clock minutes as printed in the export, so hours and weekdays are
//! used exactly as stored.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::Result;

const DEFAULT_SESSION_GAP_MIN: i64 = 30;
const MAX_SESSION_GAP_MIN: i64 = 24 * 60;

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
}

/// User-adjustable definitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StatsOptions {
    /// A silence longer than this starts a new conversation session.
    pub session_gap_min: i64,
}

impl Default for StatsOptions {
    fn default() -> Self {
        Self {
            session_gap_min: DEFAULT_SESSION_GAP_MIN,
        }
    }
}

impl StatsOptions {
    /// The session gap limited to 1 minute .. 1 day.
    pub fn session_gap(&self) -> i64 {
        self.session_gap_min.clamp(1, MAX_SESSION_GAP_MIN)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_gap_is_clamped() {
        let gap = |m| StatsOptions { session_gap_min: m }.session_gap();
        assert_eq!(gap(0), 1);
        assert_eq!(gap(30), 30);
        assert_eq!(gap(100_000), 1440);
    }

    #[test]
    fn options_default_when_fields_are_missing() {
        let o: StatsOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(o.session_gap(), 30);
        let f: StatsFilter = serde_json::from_str(r#"{"threadId":3}"#).unwrap();
        assert_eq!(f.thread_id, 3);
        assert!(f.participant_ids.is_empty());
    }
}
