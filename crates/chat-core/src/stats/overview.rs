// SPDX-License-Identifier: AGPL-3.0-or-later

//! Totals, averages, per-person shares, monthly volume and message-length histograms.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::Connection;
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use super::calendar::{apply_zone, day_of, month_index_of_day};
use super::scan::{self, MediaCounts};
use super::{people, ratio, text, StatsFilter};
use crate::Result;

/// Character-count buckets: 1, 2-5, 6-10, 11-20, 21-50, 51-100, 101-200, 201-500, 501+.
const LENGTH_BUCKETS: [(u32, Option<u32>); 9] = [
    (1, Some(1)),
    (2, Some(5)),
    (6, Some(10)),
    (11, Some(20)),
    (21, Some(50)),
    (51, Some(100)),
    (101, Some(200)),
    (201, Some(500)),
    (501, None),
];

/// Word-count buckets: 1, 2, 3-5, 6-10, 11-20, 21+.
const WORD_BUCKETS: [(u32, Option<u32>); 6] = [
    (1, Some(1)),
    (2, Some(2)),
    (3, Some(5)),
    (6, Some(10)),
    (11, Some(20)),
    (21, None),
];

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub messages: i64,
    /// Messages with written text left after URLs are removed.
    pub text_messages: i64,
    pub words: i64,
    pub characters: i64,
    pub unique_words: i64,
    pub media: MediaCounts,
    pub media_total: i64,
    pub links: i64,
    pub likes: i64,
    /// Characters per text message.
    pub avg_chars: f64,
    /// Words per text message.
    pub avg_words: f64,
    /// Over every calendar day from the first to the last message.
    pub per_day: f64,
    /// Over days with at least one message from this person (or anyone, for the total).
    pub per_active_day: f64,
    pub per_month: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonTotals {
    pub participant_id: i64,
    #[serde(flatten)]
    pub totals: Totals,
    /// This person's part of all counted messages, 0..1.
    pub share: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthCount {
    /// `year * 12 + month0`.
    pub month: i32,
    pub total: i64,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    pub min: u32,
    /// `None` for the open-ended last bucket.
    pub max: Option<u32>,
    pub total: i64,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub total: Totals,
    /// One entry per person, in the same order as every `by_person` list.
    pub people: Vec<PersonTotals>,
    pub first_minute: Option<i64>,
    pub last_minute: Option<i64>,
    /// Calendar days from the first to the last message, both included.
    pub span_days: i64,
    pub active_days: i64,
    /// Every month from the first to the last message, including empty ones.
    pub months: Vec<MonthCount>,
    pub length_histogram: Vec<Bucket>,
    pub words_histogram: Vec<Bucket>,
}

#[derive(Default)]
struct Acc {
    messages: i64,
    text_messages: i64,
    words: i64,
    characters: i64,
    media: MediaCounts,
    links: i64,
    likes: i64,
    vocab: HashSet<String>,
    days: HashSet<i64>,
}

impl Acc {
    fn totals(&self, span_days: i64, months: usize) -> Totals {
        Totals {
            messages: self.messages,
            text_messages: self.text_messages,
            words: self.words,
            characters: self.characters,
            unique_words: self.vocab.len() as i64,
            media: self.media,
            media_total: self.media.total(),
            links: self.links,
            likes: self.likes,
            avg_chars: ratio(self.characters, self.text_messages),
            avg_words: ratio(self.words, self.text_messages),
            per_day: ratio(self.messages, span_days),
            per_active_day: ratio(self.messages, self.days.len() as i64),
            per_month: ratio(self.messages, months as i64),
        }
    }
}

fn bucket_index(buckets: &[(u32, Option<u32>)], value: u32) -> Option<usize> {
    buckets
        .iter()
        .position(|&(min, max)| value >= min && max.is_none_or(|max| value <= max))
}

fn empty_buckets(buckets: &[(u32, Option<u32>)], people: usize) -> Vec<Bucket> {
    buckets
        .iter()
        .map(|&(min, max)| Bucket {
            min,
            max,
            total: 0,
            by_person: vec![0; people],
        })
        .collect()
}

/// Every month from the first to the last key of `months`, with `people` zeros for
/// months that have no entry.
pub(crate) fn dense_months(months: BTreeMap<i32, Vec<i64>>, people: usize) -> Vec<MonthCount> {
    match (months.keys().next(), months.keys().next_back()) {
        (Some(&lo), Some(&hi)) => (lo..=hi)
            .map(|month| {
                let by_person = months
                    .get(&month)
                    .cloned()
                    .unwrap_or_else(|| vec![0; people]);
                MonthCount {
                    month,
                    total: by_person.iter().sum(),
                    by_person,
                }
            })
            .collect(),
        _ => Vec::new(),
    }
}

pub fn overview(conn: &Connection, filter: &StatsFilter) -> Result<Overview> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    let people = people(conn, filter)?;
    let n = people.len();
    let index: HashMap<i64, usize> = people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut total = Acc::default();
    let mut each: Vec<Acc> = (0..n).map(|_| Acc::default()).collect();
    let mut months: BTreeMap<i32, Vec<i64>> = BTreeMap::new();
    let mut lengths = empty_buckets(&LENGTH_BUCKETS, n);
    let mut word_counts = empty_buckets(&WORD_BUCKETS, n);
    let mut first_minute = None;
    let mut last_minute = None;

    scan::for_each(conn, filter, scan::Detail::Full, |row, selected| {
        let Some(&p) = index.get(&row.participant_id).filter(|_| selected) else {
            return;
        };
        first_minute.get_or_insert(row.ts_minute);
        last_minute = Some(row.ts_minute);
        let day = day_of(row.ts_minute);
        months
            .entry(month_index_of_day(day))
            .or_insert_with(|| vec![0; n])[p] += 1;

        let measure = match (&row.text, row.kind.has_text()) {
            (Some(t), true) => {
                let clean = text::strip_urls(t);
                let m = text::measure(&clean);
                if m.chars > 0 {
                    for w in clean.unicode_words() {
                        let w = w.to_owned();
                        each[p].vocab.insert(w.clone());
                        total.vocab.insert(w);
                    }
                }
                m
            }
            _ => text::TextMeasure::default(),
        };
        if measure.chars > 0 {
            if let Some(b) = bucket_index(&LENGTH_BUCKETS, measure.chars) {
                lengths[b].total += 1;
                lengths[b].by_person[p] += 1;
            }
        }
        if let Some(b) = bucket_index(&WORD_BUCKETS, measure.words) {
            word_counts[b].total += 1;
            word_counts[b].by_person[p] += 1;
        }

        for acc in [&mut total, &mut each[p]] {
            acc.messages += 1;
            acc.days.insert(day);
            acc.media.add(&row.media);
            acc.links += row.links as i64;
            if row.kind == scan::Kind::Like {
                acc.likes += 1;
            }
            if measure.chars > 0 {
                acc.text_messages += 1;
                acc.characters += measure.chars as i64;
                acc.words += measure.words as i64;
            }
        }
    })?;

    let span_days = match (first_minute, last_minute) {
        (Some(a), Some(b)) => day_of(b) - day_of(a) + 1,
        _ => 0,
    };
    let months = dense_months(months, n);

    Ok(Overview {
        total: total.totals(span_days, months.len()),
        people: people
            .iter()
            .zip(&each)
            .map(|(&participant_id, acc)| PersonTotals {
                participant_id,
                totals: acc.totals(span_days, months.len()),
                share: ratio(acc.messages, total.messages),
            })
            .collect(),
        first_minute,
        last_minute,
        span_days,
        active_days: total.days.len() as i64,
        months,
        length_histogram: lengths,
        words_histogram: word_counts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_cover_every_positive_count() {
        assert_eq!(bucket_index(&LENGTH_BUCKETS, 0), None);
        assert_eq!(bucket_index(&LENGTH_BUCKETS, 1), Some(0));
        assert_eq!(bucket_index(&LENGTH_BUCKETS, 5), Some(1));
        assert_eq!(bucket_index(&LENGTH_BUCKETS, 500), Some(7));
        assert_eq!(bucket_index(&LENGTH_BUCKETS, 10_000), Some(8));
        assert_eq!(bucket_index(&WORD_BUCKETS, 2), Some(1));
        assert_eq!(bucket_index(&WORD_BUCKETS, 21), Some(5));
    }
}
