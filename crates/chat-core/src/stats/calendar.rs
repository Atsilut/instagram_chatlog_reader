// SPDX-License-Identifier: AGPL-3.0-or-later

//! Calendar arithmetic on UTC instants, shown in the timezone of the current call.
//! With no zone installed, hours and days stay on the UTC clock.

use std::cell::RefCell;
use std::str::FromStr;

use chrono::{DateTime, Datelike, LocalResult, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;

pub(crate) const MINUTES_PER_DAY: i64 = 1440;

thread_local! {
    static ZONE: RefCell<Vec<Tz>> = const { RefCell::new(Vec::new()) };
}

/// Restores the previous zone when dropped. Hold it for the whole statistics call.
pub(crate) struct ZoneGuard;

impl Drop for ZoneGuard {
    fn drop(&mut self) {
        ZONE.with(|zone| {
            zone.borrow_mut().pop();
        });
    }
}

/// Hours, weekdays, and days use `name` until the guard is dropped. An unknown name is UTC.
pub(crate) fn apply_zone(name: Option<&str>) -> ZoneGuard {
    let tz = name
        .and_then(|name| Tz::from_str(name).ok())
        .unwrap_or(Tz::UTC);
    ZONE.with(|zone| zone.borrow_mut().push(tz));
    ZoneGuard
}

fn current_zone() -> Tz {
    ZONE.with(|zone| zone.borrow().last().copied().unwrap_or(Tz::UTC))
}

/// The UTC instant as a wall-clock minute in the current zone.
fn civil_minute(ts_minute: i64) -> i64 {
    let Some(secs) = ts_minute.checked_mul(60) else {
        return ts_minute;
    };
    let Some(utc) = DateTime::<Utc>::from_timestamp(secs, 0) else {
        return ts_minute;
    };
    utc.with_timezone(&current_zone())
        .naive_local()
        .and_utc()
        .timestamp()
        .div_euclid(60)
}

/// UTC minute of a wall-clock minute in the current zone. Ambiguous times take the earlier instant.
pub(crate) fn utc_minute_of_civil(civil_minute: i64) -> i64 {
    let Some(secs) = civil_minute.checked_mul(60) else {
        return civil_minute;
    };
    let Some(stamp) = DateTime::<Utc>::from_timestamp(secs, 0) else {
        return civil_minute;
    };
    match current_zone().from_local_datetime(&stamp.naive_utc()) {
        LocalResult::Single(dt) => dt.timestamp().div_euclid(60),
        LocalResult::Ambiguous(earlier, _) => earlier.timestamp().div_euclid(60),
        LocalResult::None => civil_minute,
    }
}

/// Days since 1970-01-01 in the current zone.
pub(crate) fn day_of(ts_minute: i64) -> i64 {
    civil_minute(ts_minute).div_euclid(MINUTES_PER_DAY)
}

pub(crate) fn minute_of_day(ts_minute: i64) -> i32 {
    civil_minute(ts_minute).rem_euclid(MINUTES_PER_DAY) as i32
}

pub(crate) fn hour_of(ts_minute: i64) -> usize {
    (minute_of_day(ts_minute) / 60) as usize
}

/// 0 = Sunday. 1970-01-01 was a Thursday.
pub(crate) fn weekday_of_day(day: i64) -> usize {
    (day + 4).rem_euclid(7) as usize
}

pub(crate) fn is_weekend(weekday: usize) -> bool {
    weekday == 0 || weekday == 6
}

/// `year * 12 + month0`, so consecutive months differ by one.
pub(crate) fn month_index_of_day(day: i64) -> i32 {
    DateTime::from_timestamp(day * 86_400, 0)
        .map(|d| d.year() * 12 + d.month0() as i32)
        .unwrap_or(0)
}

pub(crate) fn year_of_day(day: i64) -> i32 {
    month_index_of_day(day).div_euclid(12)
}

/// The first day of a month index (`year * 12 + month0`), in days since 1970-01-01.
pub(crate) fn first_day_of_month(month: i32) -> i64 {
    NaiveDate::from_ymd_opt(month.div_euclid(12), month.rem_euclid(12) as u32 + 1, 1).map_or(
        0,
        |d| {
            d.signed_duration_since(DateTime::UNIX_EPOCH.date_naive())
                .num_days()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2025-07-01 00:00 in wall-clock minutes (day 20270).
    const JUL_1_2025: i64 = 20_270 * MINUTES_PER_DAY;

    #[test]
    fn days_start_at_midnight() {
        assert_eq!(day_of(JUL_1_2025), 20_270);
        assert_eq!(day_of(JUL_1_2025 + 1439), 20_270);
        assert_eq!(day_of(JUL_1_2025 + 1440), 20_271);
        assert_eq!(day_of(-1), -1);
    }

    #[test]
    fn hours_and_weekdays_use_the_wall_clock() {
        assert_eq!(hour_of(JUL_1_2025 + 30), 0);
        assert_eq!(hour_of(JUL_1_2025 + 23 * 60 + 59), 23);
        assert_eq!(minute_of_day(JUL_1_2025 + 299), 299);
        assert_eq!(weekday_of_day(0), 4);
        assert_eq!(weekday_of_day(20_270), 2);
        assert!(is_weekend(weekday_of_day(20_274)));
        assert!(!is_weekend(weekday_of_day(20_270)));
        assert_eq!(year_of_day(20_270), 2025);
    }

    #[test]
    fn month_index_counts_months() {
        assert_eq!(month_index_of_day(20_270), 2025 * 12 + 6);
        assert_eq!(month_index_of_day(20_270 - 1), 2025 * 12 + 5);
        assert_eq!(month_index_of_day(0), 1970 * 12);
    }

    #[test]
    fn months_start_on_their_first_day() {
        assert_eq!(first_day_of_month(2025 * 12 + 6), 20_270);
        assert_eq!(first_day_of_month(1970 * 12), 0);
        for m in [2024 * 12 + 1, 2024 * 12 + 11, 2025 * 12] {
            let first = first_day_of_month(m);
            assert_eq!(month_index_of_day(first), m);
            assert_eq!(month_index_of_day(first - 1), m - 1);
        }
    }

    #[test]
    fn seoul_moves_late_afternoon_to_the_next_day() {
        let instant = JUL_1_2025 + 15 * 60;
        {
            let _zone = apply_zone(Some("Asia/Seoul"));
            assert_eq!(day_of(instant), 20_271);
            assert_eq!(hour_of(instant), 0);
            assert_eq!(minute_of_day(instant), 0);
            assert_eq!(utc_minute_of_civil(20_271 * MINUTES_PER_DAY), instant);
        }
        assert_eq!(day_of(instant), 20_270);
        assert_eq!(hour_of(instant), 15);
    }

    #[test]
    fn an_unknown_zone_stays_on_utc() {
        let _zone = apply_zone(Some("Not/AZone"));
        assert_eq!(hour_of(JUL_1_2025 + 15 * 60), 15);
    }
}
