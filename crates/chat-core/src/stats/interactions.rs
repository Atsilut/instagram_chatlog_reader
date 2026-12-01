// SPDX-License-Identifier: AGPL-3.0-or-later

//! How people answer each other: response times overall, by hour and by person.
//!
//! A response is a message from someone other than the sender of the message before
//! it, sent within the response window. It is measured from that previous message,
//! the last one of the other person's run. Session boundaries do not limit responses.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use super::calendar::hour_of;
use super::scan::{self, Detail};
use super::{people, StatsFilter, StatsOptions};
use crate::Result;

/// Inclusive lower edges of the response-time buckets, in minutes: under 1 minute,
/// 1-4, 5-14, 15-59, 1-6 hours, and 6 hours up to the window.
const BUCKET_STARTS: [i64; 6] = [0, 1, 5, 15, 60, 360];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    /// Who replied.
    pub participant_id: i64,
    /// Who sent the message being answered.
    pub to_participant_id: i64,
    pub minutes: i64,
    /// When the reply was sent.
    pub minute: i64,
    pub sort_key: i64,
    /// The message being answered.
    pub prompt_sort_key: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseSummary {
    pub count: i64,
    pub avg_minutes: f64,
    pub median_minutes: Option<f64>,
    /// The earliest of the fastest responses.
    pub fastest: Option<Response>,
    /// The earliest of the slowest responses.
    pub slowest: Option<Response>,
}

/// Responses that took `min..=max` minutes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseBucket {
    pub min: i64,
    pub max: i64,
    pub total: i64,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HourResponses {
    pub count: i64,
    pub avg_minutes: f64,
    pub median_minutes: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonInteractions {
    pub participant_id: i64,
    /// Responses this person sent.
    pub responses: ResponseSummary,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Interactions {
    /// The longest time that still counted as a response.
    pub response_max_min: i64,
    pub responses: ResponseSummary,
    pub histogram: Vec<ResponseBucket>,
    /// 24 entries, by the hour of the message being answered.
    pub by_hour: Vec<HourResponses>,
    /// One entry per person, in the same order as every `by_person` list.
    pub people: Vec<PersonInteractions>,
}

/// Response times, kept to work out the median.
#[derive(Default)]
struct Times {
    minutes: Vec<i64>,
    fastest: Option<Response>,
    slowest: Option<Response>,
}

impl Times {
    fn push(&mut self, r: Response) {
        self.minutes.push(r.minutes);
        if self.fastest.is_none_or(|f| r.minutes < f.minutes) {
            self.fastest = Some(r);
        }
        if self.slowest.is_none_or(|s| r.minutes > s.minutes) {
            self.slowest = Some(r);
        }
    }

    fn summary(mut self) -> ResponseSummary {
        let count = self.minutes.len() as i64;
        let sum: i64 = self.minutes.iter().sum();
        ResponseSummary {
            count,
            avg_minutes: super::ratio(sum, count),
            median_minutes: median(&mut self.minutes),
            fastest: self.fastest,
            slowest: self.slowest,
        }
    }
}

/// The middle value, or the mean of the two middle values; `None` when empty.
fn median(values: &mut [i64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 1 {
        values[mid] as f64
    } else {
        (values[mid - 1] + values[mid]) as f64 / 2.0
    })
}

/// The buckets that fit under `cap`; the last one ends at `cap`.
fn buckets(cap: i64, people: usize) -> Vec<ResponseBucket> {
    BUCKET_STARTS
        .iter()
        .enumerate()
        .filter(|(_, &min)| min <= cap)
        .map(|(i, &min)| ResponseBucket {
            min,
            max: BUCKET_STARTS
                .get(i + 1)
                .map_or(cap, |&next| (next - 1).min(cap)),
            total: 0,
            by_person: vec![0; people],
        })
        .collect()
}

/// The previous counted message, for pairing replies.
#[derive(Clone, Copy)]
struct Prev {
    participant_id: i64,
    ts_minute: i64,
    sort_key: i64,
}

pub fn interactions(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
) -> Result<Interactions> {
    let people = people(conn, filter)?;
    let n = people.len();
    let index: HashMap<i64, usize> = people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let cap = options.response_max();
    let mut all = Times::default();
    let mut each: Vec<Times> = (0..n).map(|_| Times::default()).collect();
    let mut hours: Vec<Vec<i64>> = vec![Vec::new(); 24];
    let mut histogram = buckets(cap, n);
    let mut prev: Option<Prev> = None;

    scan::for_each(conn, filter, Detail::Time, |row, selected| {
        if options.excludes(row.kind) {
            return;
        }
        let before = prev.replace(Prev {
            participant_id: row.participant_id,
            ts_minute: row.ts_minute,
            sort_key: row.sort_key,
        });
        let Some(before) = before.filter(|b| b.participant_id != row.participant_id) else {
            return;
        };
        let minutes = row.ts_minute - before.ts_minute;
        let Some(&p) = index.get(&row.participant_id).filter(|_| selected) else {
            return;
        };
        if minutes > cap {
            return;
        }
        let r = Response {
            participant_id: row.participant_id,
            to_participant_id: before.participant_id,
            minutes,
            minute: row.ts_minute,
            sort_key: row.sort_key,
            prompt_sort_key: before.sort_key,
        };
        all.push(r);
        each[p].push(r);
        hours[hour_of(before.ts_minute)].push(minutes);
        if let Some(b) = histogram.iter_mut().find(|b| minutes <= b.max) {
            b.total += 1;
            b.by_person[p] += 1;
        }
    })?;

    Ok(Interactions {
        response_max_min: cap,
        responses: all.summary(),
        histogram,
        by_hour: hours
            .into_iter()
            .map(|mut m| {
                let count = m.len() as i64;
                HourResponses {
                    count,
                    avg_minutes: super::ratio(m.iter().sum(), count),
                    median_minutes: median(&mut m),
                }
            })
            .collect(),
        people: people
            .iter()
            .zip(each)
            .map(|(&participant_id, t)| PersonInteractions {
                participant_id,
                responses: t.summary(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_odd_and_even_counts() {
        assert_eq!(median(&mut []), None);
        assert_eq!(median(&mut [7, 1, 3]), Some(3.0));
        assert_eq!(median(&mut [4, 1, 2, 9]), Some(3.0));
        assert_eq!(median(&mut [0, 1]), Some(0.5));
    }

    fn edges(cap: i64) -> Vec<(i64, i64)> {
        buckets(cap, 0).iter().map(|b| (b.min, b.max)).collect()
    }

    #[test]
    fn buckets_end_at_the_cap() {
        assert_eq!(edges(60), [(0, 0), (1, 4), (5, 14), (15, 59), (60, 60)]);
        assert_eq!(
            edges(360),
            [(0, 0), (1, 4), (5, 14), (15, 59), (60, 359), (360, 360)]
        );
        assert_eq!(
            edges(720),
            [(0, 0), (1, 4), (5, 14), (15, 59), (60, 359), (360, 720)]
        );
        assert_eq!(edges(10), [(0, 0), (1, 4), (5, 10)]);
    }

    fn response(minutes: i64, sort_key: i64) -> Response {
        Response {
            participant_id: 1,
            to_participant_id: 2,
            minutes,
            minute: 0,
            sort_key,
            prompt_sort_key: 0,
        }
    }

    #[test]
    fn earliest_fastest_and_slowest_win_ties() {
        let mut t = Times::default();
        for (m, k) in [(3, 1), (0, 2), (9, 3), (0, 4), (9, 5)] {
            t.push(response(m, k));
        }
        let s = t.summary();
        assert_eq!(s.count, 5);
        assert_eq!(s.avg_minutes, 4.2);
        assert_eq!(s.median_minutes, Some(3.0));
        assert_eq!(s.fastest.unwrap().sort_key, 2);
        assert_eq!(s.slowest.unwrap().sort_key, 3);
    }
}
