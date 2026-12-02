// SPDX-License-Identifier: AGPL-3.0-or-later

//! Conversation sessions: runs of messages with no silence longer than the gap.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use super::scan::{self, Detail};
use super::{people, ratio, StatsFilter, StatsOptions};
use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub start_minute: i64,
    pub end_minute: i64,
    /// From the first to the last message; 0 for a session within one minute.
    pub minutes: i64,
    pub messages: i64,
    pub first_sort_key: i64,
    pub last_sort_key: i64,
}

/// The silence between two consecutive messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub minutes: i64,
    pub from_minute: i64,
    pub to_minute: i64,
    pub before_sort_key: i64,
    pub after_sort_key: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStats {
    pub count: i64,
    pub avg_minutes: f64,
    pub avg_messages: f64,
    pub longest: Option<SessionInfo>,
}

/// A session with the number of messages each selected person wrote in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    #[serde(flatten)]
    pub info: SessionInfo,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionList {
    /// The order of every `by_person` list.
    pub people: Vec<i64>,
    /// In time order.
    pub sessions: Vec<SessionSummary>,
}

/// Every session of the period, built from the selected people's messages.
pub fn session_list(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
) -> Result<SessionList> {
    let people = people(conn, filter)?;
    let index: HashMap<i64, usize> = people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut builder = SessionBuilder::new(options.session_gap());
    let mut sessions: Vec<SessionSummary> = Vec::new();

    scan::for_each(conn, filter, Detail::Time, |row, selected| {
        if !selected {
            return;
        }
        let started = builder.push(row.ts_minute, row.sort_key);
        let info = builder.current.expect("a message was just added");
        if started {
            sessions.push(SessionSummary {
                info,
                by_person: vec![0; people.len()],
            });
        }
        let s = sessions
            .last_mut()
            .expect("the first message starts a session");
        s.info = info;
        if let Some(&p) = index.get(&row.participant_id).filter(|_| selected) {
            s.by_person[p] += 1;
        }
    })?;
    Ok(SessionList { people, sessions })
}

/// Splits messages, fed in time order, into sessions without keeping each one.
pub(crate) struct SessionBuilder {
    gap: i64,
    current: Option<SessionInfo>,
    count: i64,
    minutes: i64,
    messages: i64,
    longest: Option<SessionInfo>,
    longest_gap: Option<Gap>,
}

impl SessionBuilder {
    pub(crate) fn new(gap: i64) -> Self {
        Self {
            gap,
            current: None,
            count: 0,
            minutes: 0,
            messages: 0,
            longest: None,
            longest_gap: None,
        }
    }

    /// Adds the next message; returns whether it starts a new session.
    pub(crate) fn push(&mut self, ts_minute: i64, sort_key: i64) -> bool {
        if let Some(cur) = self.current.as_mut() {
            let silence = ts_minute - cur.end_minute;
            if self.longest_gap.is_none_or(|g| silence > g.minutes) {
                self.longest_gap = Some(Gap {
                    minutes: silence,
                    from_minute: cur.end_minute,
                    to_minute: ts_minute,
                    before_sort_key: cur.last_sort_key,
                    after_sort_key: sort_key,
                });
            }
            if silence <= self.gap {
                cur.end_minute = ts_minute;
                cur.minutes = ts_minute - cur.start_minute;
                cur.messages += 1;
                cur.last_sort_key = sort_key;
                return false;
            }
            self.close();
        }
        self.current = Some(SessionInfo {
            start_minute: ts_minute,
            end_minute: ts_minute,
            minutes: 0,
            messages: 1,
            first_sort_key: sort_key,
            last_sort_key: sort_key,
        });
        true
    }

    fn close(&mut self) {
        let Some(s) = self.current.take() else {
            return;
        };
        self.count += 1;
        self.minutes += s.minutes;
        self.messages += s.messages;
        if self.longest.is_none_or(|l| s.minutes > l.minutes) {
            self.longest = Some(s);
        }
    }

    pub(crate) fn finish(mut self) -> (SessionStats, Option<Gap>) {
        self.close();
        let stats = SessionStats {
            count: self.count,
            avg_minutes: ratio(self.minutes, self.count),
            avg_messages: ratio(self.messages, self.count),
            longest: self.longest,
        };
        (stats, self.longest_gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(gap: i64, minutes: &[i64]) -> (SessionStats, Option<Gap>) {
        let mut b = SessionBuilder::new(gap);
        for (i, &m) in minutes.iter().enumerate() {
            b.push(m, m * 10_000 + i as i64);
        }
        b.finish()
    }

    #[test]
    fn a_gap_equal_to_the_threshold_stays_in_the_session() {
        let (s, _) = build(30, &[0, 30, 60]);
        assert_eq!(s.count, 1);
        assert_eq!(s.longest.unwrap().minutes, 60);
        let (s, _) = build(30, &[0, 31]);
        assert_eq!(s.count, 2);
    }

    #[test]
    fn keeps_the_earlier_of_equal_sessions_and_gaps() {
        let (s, gap) = build(5, &[0, 2, 20, 22, 40]);
        assert_eq!(s.count, 3);
        assert_eq!(s.longest.unwrap().start_minute, 0);
        assert_eq!(s.avg_messages, 5.0 / 3.0);
        let gap = gap.unwrap();
        assert_eq!((gap.minutes, gap.from_minute, gap.to_minute), (18, 2, 20));
    }

    #[test]
    fn push_reports_session_starts() {
        let mut b = SessionBuilder::new(5);
        let starts: Vec<bool> = [0, 3, 20, 25, 31]
            .iter()
            .map(|&m| b.push(m, m * 10_000))
            .collect();
        assert_eq!(starts, [true, false, true, false, true]);
    }

    #[test]
    fn no_messages_means_no_sessions() {
        let (s, gap) = build(30, &[]);
        assert_eq!(s, SessionStats::default());
        assert_eq!(gap, None);
    }
}
