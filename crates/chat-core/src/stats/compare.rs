// SPDX-License-Identifier: AGPL-3.0-or-later

//! Each person's habits side by side: volume, length, vocabulary, emoji, punctuation,
//! replies, turn-taking, media and when they write.

use rusqlite::Connection;
use serde::Serialize;

use super::calendar::apply_zone;
use super::scan::MediaCounts;
use super::{activity, emoji, interactions, overview, ratio, StatsFilter, StatsOptions};
use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkCount {
    pub mark: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonComparison {
    pub participant_id: i64,
    pub messages: i64,
    /// Part of all counted messages, 0..1.
    pub message_share: f64,
    pub words: i64,
    pub avg_chars: f64,
    pub avg_words: f64,
    pub unique_words: i64,
    pub emoji: i64,
    pub unique_emoji: i64,
    pub emoji_diversity: f64,
    /// Part of this person's messages with at least one emoji, 0..1.
    pub emoji_share: f64,
    /// `!`, `?`, `...` and the other marks the Words & Emojis tab counts.
    pub punctuation: Vec<MarkCount>,
    pub responses: i64,
    pub response_avg_minutes: f64,
    pub response_median_minutes: Option<f64>,
    pub initiated: i64,
    pub initiation_share: f64,
    pub double_texts: i64,
    pub double_text_share: f64,
    pub questions: i64,
    pub question_share: f64,
    pub media: MediaCounts,
    pub media_total: i64,
    pub links: i64,
    /// The hour this person writes most in; the earlier hour wins a tie.
    pub peak_hour: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    /// One entry per person, in the same order as the share rows.
    pub people: Vec<PersonComparison>,
    /// `[person][hour]`: the part of that person's messages sent in each hour.
    pub hourly_share: Vec<Vec<f64>>,
    /// `[person][weekday]`, Sunday first, the same way.
    pub weekday_share: Vec<Vec<f64>>,
}

/// Each person's row of `points` divided by their total, so a row sums to 1, or 0
/// for someone without messages.
fn shares(points: &[activity::Point], people: usize) -> Vec<Vec<f64>> {
    (0..people)
        .map(|p| {
            let total: i64 = points.iter().map(|x| x.by_person[p]).sum();
            points
                .iter()
                .map(|x| ratio(x.by_person[p], total))
                .collect()
        })
        .collect()
}

pub fn compare(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
) -> Result<Comparison> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    let o = overview::overview(conn, filter)?;
    let e = emoji::emoji(conn, filter)?;
    let i = interactions::interactions(conn, filter, options)?;
    let a = activity::activity(conn, filter, options)?;
    let n = o.people.len();

    let people = (0..n)
        .map(|p| {
            let t = &o.people[p];
            let em = &e.people[p];
            let it = &i.people[p];
            let peak_hour = (0..24u8)
                .filter(|&h| a.hourly[h as usize].by_person[p] > 0)
                .max_by_key(|&h| (a.hourly[h as usize].by_person[p], std::cmp::Reverse(h)));
            PersonComparison {
                participant_id: t.participant_id,
                messages: t.totals.messages,
                message_share: t.share,
                words: t.totals.words,
                avg_chars: t.totals.avg_chars,
                avg_words: t.totals.avg_words,
                unique_words: t.totals.unique_words,
                emoji: em.emoji,
                unique_emoji: em.unique_emoji,
                emoji_diversity: em.diversity,
                emoji_share: em.emoji_share,
                punctuation: e
                    .expressions
                    .punctuation
                    .iter()
                    .map(|l| MarkCount {
                        mark: l.label.clone(),
                        count: l.by_person[p],
                    })
                    .collect(),
                responses: it.responses.count,
                response_avg_minutes: it.responses.avg_minutes,
                response_median_minutes: it.responses.median_minutes,
                initiated: it.initiated,
                initiation_share: it.initiation_share,
                double_texts: it.double_texts,
                double_text_share: it.double_text_share,
                questions: it.questions,
                question_share: it.question_share,
                media: t.totals.media,
                media_total: t.totals.media_total,
                links: t.totals.links,
                peak_hour,
            }
        })
        .collect();

    Ok(Comparison {
        people,
        hourly_share: shares(&a.hourly, n),
        weekday_share: shares(&a.weekday, n),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_sum_to_one_per_person() {
        let points: Vec<activity::Point> = [[2, 0], [1, 0], [1, 0]]
            .iter()
            .map(|by| activity::Point {
                total: by.iter().sum(),
                by_person: by.to_vec(),
            })
            .collect();
        let s = shares(&points, 2);
        assert_eq!(s[0], vec![0.5, 0.25, 0.25]);
        assert_eq!(s[1], vec![0.0, 0.0, 0.0]);
    }
}
