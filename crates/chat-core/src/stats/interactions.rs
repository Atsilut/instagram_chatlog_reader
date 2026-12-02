// SPDX-License-Identifier: AGPL-3.0-or-later

//! How people answer each other: response times overall, by hour and by person, who
//! starts and ends conversations, runs of messages, questions, and short and long
//! replies.
//!
//! A response is a message from someone other than the sender of the message before
//! it, sent within the response window. It is measured from that previous message,
//! the last one of the other person's run. Session boundaries do not limit responses.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use super::calendar::{apply_zone, hour_of};
use super::scan::{self, Detail, Row};
use super::sessions::SessionBuilder;
use super::{people, ratio, text, StatsFilter, StatsOptions};
use crate::Result;

/// Inclusive reply-time ranges, in minutes. The last range runs through the reply
/// window, and only when that window is longer than 6 hours.
const REPLY_BUCKETS: [(i64, i64); 6] = [
    (0, 0),
    (1, 5),
    (6, 15),
    (16, 60),
    (61, 360),
    (361, i64::MAX),
];
pub(crate) const SHORT_REPLY_WORDS: u32 = 3;
/// A reply is long when it has more words than this share of replies.
pub(crate) const LONG_REPLY_PERCENTILE: f64 = 0.9;
/// Hangul endings that ask a question without a question mark.
const KO_QUESTION_ENDINGS: [&str; 5] = ["까요", "나요", "냐", "니", "까"];
/// A final syllable that asks a question after a syllable ending in ㄹ (먹을래).
const KO_L_QUESTION_SYLLABLE: char = '래';
const HANGUL_FIRST: u32 = 0xAC00;
const HANGUL_LAST: u32 = 0xD7A3;
const FINALS: u32 = 28;
/// Index of ㄹ among the final consonants of a Hangul syllable.
const FINAL_L: u32 = 8;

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

/// Consecutive messages from one person with nobody else writing in between.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub participant_id: i64,
    pub messages: i64,
    /// From the first to the last message.
    pub minutes: i64,
    pub start_minute: i64,
    pub first_sort_key: i64,
    pub last_sort_key: i64,
}

impl Run {
    fn start(row: &Row) -> Self {
        Self {
            participant_id: row.participant_id,
            messages: 1,
            minutes: 0,
            start_minute: row.ts_minute,
            first_sort_key: row.sort_key,
            last_sort_key: row.sort_key,
        }
    }

    fn end_minute(&self) -> i64 {
        self.start_minute + self.minutes
    }

    fn extend(&mut self, row: &Row) {
        self.messages += 1;
        self.minutes = row.ts_minute - self.start_minute;
        self.last_sort_key = row.sort_key;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonInteractions {
    pub participant_id: i64,
    pub messages: i64,
    /// Messages from everyone else, selected or not.
    pub received: i64,
    pub sent_received_ratio: f64,
    /// Responses this person sent.
    pub responses: ResponseSummary,
    /// Sessions this person wrote the first message of.
    pub initiated: i64,
    /// Sessions this person wrote the last message of.
    pub ended: i64,
    /// `initiated` over all sessions, 0..1.
    pub initiation_share: f64,
    pub runs: i64,
    /// Messages per run.
    pub avg_run: f64,
    /// Runs of two or more messages.
    pub double_texts: i64,
    /// `double_texts` over `runs`, 0..1.
    pub double_text_share: f64,
    /// Messages sent directly after one's own message.
    pub consecutive: i64,
    pub longest_run: Option<Run>,
    pub questions: i64,
    /// `questions` over `messages`, 0..1.
    pub question_share: f64,
    /// Text responses of one to three words.
    pub short_replies: i64,
    /// Responses with more words than `Interactions::long_reply_words`.
    pub long_replies: i64,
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
    /// Conversation sessions among the selected people.
    pub sessions: i64,
    /// The run with the most messages.
    pub longest_run: Option<Run>,
    /// The longest-lasting part of a run without a silence longer than the session gap.
    pub longest_streak: Option<Run>,
    /// The 90th percentile of reply word counts.
    pub long_reply_words: u32,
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
            avg_minutes: ratio(sum, count),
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

/// The nearest-rank percentile `p` (0..1) of `values`, or 0 when empty.
pub(crate) fn percentile(values: &mut [u32], p: f64) -> u32 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let rank = (p * values.len() as f64).ceil() as usize;
    values[rank.clamp(1, values.len()) - 1]
}

/// The buckets that fit under `cap`. A range that starts inside the window ends at
/// `cap` when the window is shorter than the range.
fn buckets(cap: i64, people: usize) -> Vec<ResponseBucket> {
    REPLY_BUCKETS
        .iter()
        .filter(|(min, _)| *min <= cap)
        .map(|&(min, max)| ResponseBucket {
            min,
            max: max.min(cap),
            total: 0,
            by_person: vec![0; people],
        })
        .collect()
}

fn is_syllable(c: char) -> bool {
    (HANGUL_FIRST..=HANGUL_LAST).contains(&(c as u32))
}

fn ends_in_l(c: char) -> bool {
    is_syllable(c) && (c as u32 - HANGUL_FIRST) % FINALS == FINAL_L
}

/// Whether text (without URLs) asks a question: it has a question mark, or its last
/// Hangul word ends like a question.
pub(crate) fn is_question(text: &str) -> bool {
    if text.contains(['?', '？']) {
        return true;
    }
    let Some(word) = text.split_whitespace().next_back() else {
        return false;
    };
    let word = word.trim_end_matches(|c: char| !is_syllable(c));
    if KO_QUESTION_ENDINGS.iter().any(|e| word.ends_with(e)) {
        return true;
    }
    let mut rev = word.chars().rev();
    match (rev.next(), rev.next()) {
        (Some(last), Some(before)) => last == KO_L_QUESTION_SYLLABLE && ends_in_l(before),
        _ => false,
    }
}

#[derive(Default)]
struct PersonAcc {
    times: Times,
    messages: i64,
    initiated: i64,
    ended: i64,
    runs: i64,
    run_messages: i64,
    double_texts: i64,
    longest_run: Option<Run>,
    questions: i64,
    short_replies: i64,
    reply_words: Vec<u32>,
}

/// Keeps `run` if it has more messages than `best`; the earlier one wins a tie.
fn keep_longest(run: Run, best: &mut Option<Run>) {
    if best.is_none_or(|b| run.messages > b.messages) {
        *best = Some(run);
    }
}

/// Keeps `streak` if it lasted longer than `best`; single messages are not streaks.
fn keep_streak(streak: Run, best: &mut Option<Run>) {
    if streak.messages > 1 && best.is_none_or(|b| streak.minutes > b.minutes) {
        *best = Some(streak);
    }
}

/// A run of messages and its latest streak.
pub(crate) struct OpenRun {
    pub run: Run,
    pub streak: Run,
}

/// What a message did to the runs of messages.
pub(crate) enum Step {
    /// Its kind is left out of reply pairing.
    Skipped,
    /// It continued its sender's run; `broken` is the streak that a silence longer than
    /// the session gap ended.
    Continued { broken: Option<Run> },
    /// It started a new run after `closed`, and answered it within the response window
    /// when `response` is set. Whether the sender is selected is up to the caller.
    Started {
        closed: Option<OpenRun>,
        response: Option<Response>,
    },
}

/// Splits messages, fed in time order, into runs and pairs the first message of each
/// run with the last message of the run before it.
pub(crate) struct ReplyPairer<'o> {
    options: &'o StatsOptions,
    open: Option<OpenRun>,
}

impl<'o> ReplyPairer<'o> {
    pub(crate) fn new(options: &'o StatsOptions) -> Self {
        Self {
            options,
            open: None,
        }
    }

    pub(crate) fn push(&mut self, row: &Row) -> Step {
        if self.options.excludes(row.kind) {
            return Step::Skipped;
        }
        if let Some(o) = self
            .open
            .as_mut()
            .filter(|o| o.run.participant_id == row.participant_id)
        {
            let mut broken = None;
            if row.ts_minute - o.streak.end_minute() > self.options.session_gap() {
                broken = Some(std::mem::replace(&mut o.streak, Run::start(row)));
            } else {
                o.streak.extend(row);
            }
            o.run.extend(row);
            return Step::Continued { broken };
        }
        let closed = self.open.replace(OpenRun {
            run: Run::start(row),
            streak: Run::start(row),
        });
        let response = closed.as_ref().and_then(|c| {
            let minutes = row.ts_minute - c.run.end_minute();
            (minutes <= self.options.response_max()).then_some(Response {
                participant_id: row.participant_id,
                to_participant_id: c.run.participant_id,
                minutes,
                minute: row.ts_minute,
                sort_key: row.sort_key,
                prompt_sort_key: c.run.last_sort_key,
            })
        });
        Step::Started { closed, response }
    }

    /// The run still open after the last message.
    pub(crate) fn finish(self) -> Option<OpenRun> {
        self.open
    }
}

/// The longest run and streak of the selected people.
#[derive(Default)]
struct Longest {
    run: Option<Run>,
    streak: Option<Run>,
}

/// Counts a finished run for its sender, `person` when selected.
fn close_run(o: OpenRun, person: Option<usize>, each: &mut [PersonAcc], longest: &mut Longest) {
    let Some(p) = person else {
        return;
    };
    let acc = &mut each[p];
    acc.runs += 1;
    acc.run_messages += o.run.messages;
    if o.run.messages > 1 {
        acc.double_texts += 1;
    }
    keep_longest(o.run, &mut acc.longest_run);
    keep_longest(o.run, &mut longest.run);
    keep_streak(o.streak, &mut longest.streak);
}

pub fn interactions(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
) -> Result<Interactions> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    let people = people(conn, filter)?;
    let n = people.len();
    let index: HashMap<i64, usize> = people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let cap = options.response_max();
    let gap = options.session_gap();
    let mut all = Times::default();
    let mut each: Vec<PersonAcc> = (0..n).map(|_| PersonAcc::default()).collect();
    let mut hours: Vec<Vec<i64>> = vec![Vec::new(); 24];
    let mut histogram = buckets(cap, n);
    let mut sessions = SessionBuilder::new(gap);
    let mut total_messages = 0i64;
    let mut last_person: Option<usize> = None;
    let person_of = |id: i64| index.get(&id).copied().filter(|_| filter.selects(id));
    let mut pairer = ReplyPairer::new(options);
    let mut longest = Longest::default();

    scan::for_each(conn, filter, Detail::Text, |row, selected| {
        total_messages += 1;
        let person = person_of(row.participant_id).filter(|_| selected);
        if selected {
            if sessions.push(row.ts_minute, row.sort_key) {
                if let Some(q) = last_person {
                    each[q].ended += 1;
                }
                if let Some(p) = person {
                    each[p].initiated += 1;
                }
            }
            last_person = person;
        }

        let clean = row
            .text
            .as_deref()
            .filter(|_| row.kind.has_text())
            .map(text::strip_urls);
        let measure = clean.as_deref().map(text::measure).unwrap_or_default();
        if let Some(p) = person {
            each[p].messages += 1;
            if clean.as_deref().is_some_and(is_question) {
                each[p].questions += 1;
            }
        }
        let (closed, response) = match pairer.push(row) {
            Step::Skipped => return,
            Step::Continued { broken } => {
                if let Some(streak) = broken.filter(|_| person.is_some()) {
                    keep_streak(streak, &mut longest.streak);
                }
                return;
            }
            Step::Started { closed, response } => (closed, response),
        };
        if let Some(c) = closed {
            let sender = person_of(c.run.participant_id);
            close_run(c, sender, &mut each, &mut longest);
        }
        let (Some(p), Some(r)) = (person, response) else {
            return;
        };
        let minutes = r.minutes;
        all.push(r);
        let acc = &mut each[p];
        acc.times.push(r);
        if measure.chars > 0 {
            acc.reply_words.push(measure.words);
            if measure.words <= SHORT_REPLY_WORDS {
                acc.short_replies += 1;
            }
        }
        hours[hour_of(r.minute - minutes)].push(minutes);
        if let Some(b) = histogram.iter_mut().find(|b| minutes <= b.max) {
            b.total += 1;
            b.by_person[p] += 1;
        }
    })?;
    if let Some(q) = last_person {
        each[q].ended += 1;
    }
    if let Some(o) = pairer.finish() {
        let sender = person_of(o.run.participant_id);
        close_run(o, sender, &mut each, &mut longest);
    }
    let (session_stats, _) = sessions.finish();
    let long_reply_words = {
        let mut counts: Vec<u32> = each
            .iter()
            .flat_map(|a| a.reply_words.iter().copied())
            .collect();
        percentile(&mut counts, LONG_REPLY_PERCENTILE)
    };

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
                    avg_minutes: ratio(m.iter().sum(), count),
                    median_minutes: median(&mut m),
                }
            })
            .collect(),
        sessions: session_stats.count,
        longest_run: longest.run,
        longest_streak: longest.streak,
        long_reply_words,
        people: people
            .iter()
            .zip(each)
            .map(|(&participant_id, acc)| {
                let received = total_messages - acc.messages;
                PersonInteractions {
                    participant_id,
                    messages: acc.messages,
                    received,
                    sent_received_ratio: ratio(acc.messages, received),
                    initiated: acc.initiated,
                    ended: acc.ended,
                    initiation_share: ratio(acc.initiated, session_stats.count),
                    runs: acc.runs,
                    avg_run: ratio(acc.run_messages, acc.runs),
                    double_texts: acc.double_texts,
                    double_text_share: ratio(acc.double_texts, acc.runs),
                    consecutive: acc.run_messages - acc.runs,
                    longest_run: acc.longest_run,
                    questions: acc.questions,
                    question_share: ratio(acc.questions, acc.messages),
                    short_replies: acc.short_replies,
                    long_replies: acc
                        .reply_words
                        .iter()
                        .filter(|&&c| c > long_reply_words)
                        .count() as i64,
                    responses: acc.times.summary(),
                }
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

    #[test]
    fn percentile_uses_the_nearest_rank() {
        assert_eq!(percentile(&mut [], 0.9), 0);
        assert_eq!(percentile(&mut [5], 0.9), 5);
        let mut v: Vec<u32> = (1..=10).rev().collect();
        assert_eq!(percentile(&mut v, 0.9), 9);
        assert_eq!(percentile(&mut v, 1.0), 10);
    }

    fn edges(cap: i64) -> Vec<(i64, i64)> {
        buckets(cap, 0).iter().map(|b| (b.min, b.max)).collect()
    }

    #[test]
    fn buckets_end_at_the_cap() {
        assert_eq!(edges(60), [(0, 0), (1, 5), (6, 15), (16, 60)]);
        assert_eq!(edges(360), [(0, 0), (1, 5), (6, 15), (16, 60), (61, 360)]);
        assert_eq!(
            edges(720),
            [(0, 0), (1, 5), (6, 15), (16, 60), (61, 360), (361, 720)]
        );
        assert_eq!(edges(10), [(0, 0), (1, 5), (6, 10)]);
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

    #[test]
    fn questions_need_a_mark_or_a_question_ending() {
        for q in [
            "are you coming?",
            "진짜？",
            "내일 갈까요",
            "뭐하냐ㅋㅋ",
            "같이 갈까",
            "뭐 먹을래",
            "뭐하니",
            "밥까",
        ] {
            assert!(is_question(q), "{q}");
        }
        for s in ["봤어", "우리 오빠", "see you.", "", "몰라"] {
            assert!(!is_question(s), "{s}");
        }
    }
}
