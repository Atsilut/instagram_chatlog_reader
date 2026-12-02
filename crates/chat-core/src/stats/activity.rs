// SPDX-License-Identifier: AGPL-3.0-or-later

//! When people write: daily to yearly volume, hour and weekday patterns, sessions,
//! gaps and streaks.

use std::collections::{BTreeMap, HashMap};

use rusqlite::Connection;
use serde::Serialize;

use super::calendar::{
    apply_zone, day_of, hour_of, is_weekend, minute_of_day, month_index_of_day, weekday_of_day,
    year_of_day,
};
use super::scan::{self, Detail};
use super::sessions::{Gap, SessionBuilder, SessionStats};
use super::{people, ratio, MonthCount, StatsFilter, StatsOptions};
use crate::Result;

/// Hours 0-4 count as late night.
const LATE_NIGHT_END_HOUR: usize = 5;
const PEAK_HOURS: usize = 3;
const PEAK_DAYS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayPoint {
    /// Days since 1970-01-01.
    pub day: i64,
    pub total: i64,
    pub by_person: Vec<i64>,
    pub first_minute_of_day: i32,
    pub last_minute_of_day: i32,
    pub first_sort_key: i64,
    pub last_sort_key: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub total: i64,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearCount {
    pub year: i32,
    pub total: i64,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekSplit {
    pub weekday_messages: i64,
    pub weekend_messages: i64,
    /// Calendar days of each kind from the first to the last message.
    pub weekday_days: i64,
    pub weekend_days: i64,
    pub avg_per_weekday: f64,
    pub avg_per_weekend_day: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LateNight {
    /// Messages sent from midnight to 4:59 AM.
    pub messages: i64,
    pub share: f64,
    pub by_person: Vec<i64>,
    pub busiest_day: Option<i64>,
    pub busiest_day_messages: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Streak {
    pub days: i64,
    pub first_day: i64,
    pub last_day: i64,
}

/// A message's day and time of day, with its position for jumping to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayMinute {
    pub day: i64,
    pub minute_of_day: i32,
    pub sort_key: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayBounds {
    /// Average time of day of each day's first message.
    pub avg_first_minute: Option<i32>,
    /// Average time of day of each day's last message.
    pub avg_last_minute: Option<i32>,
    /// The day that started earliest in the day.
    pub earliest_first: Option<DayMinute>,
    /// The day that ended latest in the day.
    pub latest_last: Option<DayMinute>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    /// Participant ids, in the order of every `by_person` list.
    pub people: Vec<i64>,
    /// Days with at least one counted message, oldest first.
    pub days: Vec<DayPoint>,
    /// 24 entries, one per hour.
    pub hourly: Vec<Point>,
    /// 7 entries, Sunday first.
    pub weekday: Vec<Point>,
    pub months: Vec<MonthCount>,
    pub years: Vec<YearCount>,
    /// `[weekday][hour]`, Sunday first.
    pub heatmap: Vec<Vec<i64>>,
    /// Busiest hours, most messages first.
    pub peak_hours: Vec<u8>,
    /// Busiest days, most messages first.
    pub peak_days: Vec<DayPoint>,
    pub weekend: WeekSplit,
    pub late_night: LateNight,
    /// Split from the selected people's messages.
    pub sessions: SessionStats,
    /// The longest silence between the selected people's messages.
    pub longest_gap: Option<Gap>,
    pub streak: Option<Streak>,
    pub day_bounds: DayBounds,
}

struct DayAcc {
    by_person: Vec<i64>,
    first: (i32, i64),
    last: (i32, i64),
    late: i64,
}

fn point(n: usize) -> Point {
    Point {
        total: 0,
        by_person: vec![0; n],
    }
}

fn bump(counts: &mut [i64], p: usize) -> i64 {
    counts[p] += 1;
    counts.iter().sum()
}

pub fn activity(
    conn: &Connection,
    filter: &StatsFilter,
    options: &StatsOptions,
) -> Result<Activity> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    let people = people(conn, filter)?;
    let n = people.len();
    let index: HashMap<i64, usize> = people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut sessions = SessionBuilder::new(options.session_gap());
    let mut days: BTreeMap<i64, DayAcc> = BTreeMap::new();
    let mut hourly: Vec<Point> = (0..24).map(|_| point(n)).collect();
    let mut weekday: Vec<Point> = (0..7).map(|_| point(n)).collect();
    let mut heatmap = vec![vec![0i64; 24]; 7];
    let mut late_by_person = vec![0i64; n];
    let mut total = 0i64;

    scan::for_each(conn, filter, Detail::Time, |row, selected| {
        if selected {
            sessions.push(row.ts_minute, row.sort_key);
        }
        let Some(&p) = index.get(&row.participant_id).filter(|_| selected) else {
            return;
        };
        total += 1;
        let day = day_of(row.ts_minute);
        let minute = minute_of_day(row.ts_minute);
        let hour = hour_of(row.ts_minute);
        let wd = weekday_of_day(day);

        let d = days.entry(day).or_insert_with(|| DayAcc {
            by_person: vec![0; n],
            first: (minute, row.sort_key),
            last: (minute, row.sort_key),
            late: 0,
        });
        d.by_person[p] += 1;
        d.last = (minute, row.sort_key);

        hourly[hour].total = bump(&mut hourly[hour].by_person, p);
        weekday[wd].total = bump(&mut weekday[wd].by_person, p);
        heatmap[wd][hour] += 1;
        if hour < LATE_NIGHT_END_HOUR {
            d.late += 1;
            late_by_person[p] += 1;
        }
    })?;
    let (sessions, longest_gap) = sessions.finish();

    let points: Vec<DayPoint> = days
        .iter()
        .map(|(&day, d)| DayPoint {
            day,
            total: d.by_person.iter().sum(),
            by_person: d.by_person.clone(),
            first_minute_of_day: d.first.0,
            last_minute_of_day: d.last.0,
            first_sort_key: d.first.1,
            last_sort_key: d.last.1,
        })
        .collect();

    let mut months: BTreeMap<i32, Vec<i64>> = BTreeMap::new();
    let mut years: BTreeMap<i32, Vec<i64>> = BTreeMap::new();
    for d in &points {
        for (key, map) in [
            (month_index_of_day(d.day), &mut months),
            (year_of_day(d.day), &mut years),
        ] {
            let counts = map.entry(key).or_insert_with(|| vec![0; n]);
            for (c, v) in counts.iter_mut().zip(&d.by_person) {
                *c += v;
            }
        }
    }

    let mut peak_hours: Vec<u8> = (0..24u8)
        .filter(|&h| hourly[h as usize].total > 0)
        .collect();
    peak_hours.sort_by_key(|&h| std::cmp::Reverse(hourly[h as usize].total));
    peak_hours.truncate(PEAK_HOURS);

    let mut peak_days = points.clone();
    peak_days.sort_by_key(|d| std::cmp::Reverse(d.total));
    peak_days.truncate(PEAK_DAYS);

    Ok(Activity {
        weekend: week_split(&points),
        late_night: late_night(&days, late_by_person, total),
        streak: streak(&points),
        day_bounds: day_bounds(&points),
        months: dense(&months, n)
            .into_iter()
            .map(|(month, total, by_person)| MonthCount {
                month,
                total,
                by_person,
            })
            .collect(),
        years: dense(&years, n)
            .into_iter()
            .map(|(year, total, by_person)| YearCount {
                year,
                total,
                by_person,
            })
            .collect(),
        people,
        days: points,
        hourly,
        weekday,
        heatmap,
        peak_hours,
        peak_days,
        sessions,
        longest_gap,
    })
}

/// Every key from the first to the last, with zeroes for missing ones.
fn dense(map: &BTreeMap<i32, Vec<i64>>, n: usize) -> Vec<(i32, i64, Vec<i64>)> {
    let (Some(&lo), Some(&hi)) = (map.keys().next(), map.keys().next_back()) else {
        return Vec::new();
    };
    (lo..=hi)
        .map(|k| {
            let counts = map.get(&k).cloned().unwrap_or_else(|| vec![0; n]);
            (k, counts.iter().sum(), counts)
        })
        .collect()
}

fn week_split(points: &[DayPoint]) -> WeekSplit {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return WeekSplit::default();
    };
    let mut s = WeekSplit::default();
    for day in first.day..=last.day {
        if is_weekend(weekday_of_day(day)) {
            s.weekend_days += 1;
        } else {
            s.weekday_days += 1;
        }
    }
    for d in points {
        if is_weekend(weekday_of_day(d.day)) {
            s.weekend_messages += d.total;
        } else {
            s.weekday_messages += d.total;
        }
    }
    s.avg_per_weekday = ratio(s.weekday_messages, s.weekday_days);
    s.avg_per_weekend_day = ratio(s.weekend_messages, s.weekend_days);
    s
}

fn late_night(days: &BTreeMap<i64, DayAcc>, by_person: Vec<i64>, total: i64) -> LateNight {
    let messages: i64 = by_person.iter().sum();
    let busiest =
        days.iter()
            .filter(|(_, d)| d.late > 0)
            .fold(None::<(i64, i64)>, |best, (&day, d)| match best {
                Some((_, n)) if n >= d.late => best,
                _ => Some((day, d.late)),
            });
    LateNight {
        messages,
        share: ratio(messages, total),
        by_person,
        busiest_day: busiest.map(|b| b.0),
        busiest_day_messages: busiest.map_or(0, |b| b.1),
    }
}

/// The longest run of consecutive active days; the earlier one wins a tie.
fn streak(points: &[DayPoint]) -> Option<Streak> {
    let mut best: Option<Streak> = None;
    let mut run: Option<Streak> = None;
    for d in points {
        run = match run {
            Some(r) if r.last_day + 1 == d.day => Some(Streak {
                days: r.days + 1,
                last_day: d.day,
                ..r
            }),
            _ => Some(Streak {
                days: 1,
                first_day: d.day,
                last_day: d.day,
            }),
        };
        if let Some(r) = run {
            if best.is_none_or(|b| r.days > b.days) {
                best = Some(r);
            }
        }
    }
    best
}

fn day_bounds(points: &[DayPoint]) -> DayBounds {
    if points.is_empty() {
        return DayBounds::default();
    }
    let count = points.len() as i64;
    let avg = |f: fn(&DayPoint) -> i32| {
        let sum: i64 = points.iter().map(|d| f(d) as i64).sum();
        Some((sum as f64 / count as f64).round() as i32)
    };
    let earliest = points.iter().min_by_key(|d| d.first_minute_of_day);
    let latest = points.iter().rev().max_by_key(|d| d.last_minute_of_day);
    DayBounds {
        avg_first_minute: avg(|d| d.first_minute_of_day),
        avg_last_minute: avg(|d| d.last_minute_of_day),
        earliest_first: earliest.map(|d| DayMinute {
            day: d.day,
            minute_of_day: d.first_minute_of_day,
            sort_key: d.first_sort_key,
        }),
        latest_last: latest.map(|d| DayMinute {
            day: d.day,
            minute_of_day: d.last_minute_of_day,
            sort_key: d.last_sort_key,
        }),
    }
}
