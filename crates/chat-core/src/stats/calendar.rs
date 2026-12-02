// SPDX-License-Identifier: AGPL-3.0-or-later

//! Calendar arithmetic on wall-clock minutes (stored as if they were UTC).

use chrono::{DateTime, Datelike, NaiveDate};

pub(crate) const MINUTES_PER_DAY: i64 = 1440;

/// Days since 1970-01-01.
pub(crate) fn day_of(ts_minute: i64) -> i64 {
    ts_minute.div_euclid(MINUTES_PER_DAY)
}

pub(crate) fn minute_of_day(ts_minute: i64) -> i32 {
    ts_minute.rem_euclid(MINUTES_PER_DAY) as i32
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
}
