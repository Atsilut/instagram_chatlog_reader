// SPDX-License-Identifier: AGPL-3.0-or-later

//! Calendar arithmetic on wall-clock minutes (stored as if they were UTC).

use chrono::{DateTime, Datelike};

pub(crate) const MINUTES_PER_DAY: i64 = 1440;

/// Days since 1970-01-01.
pub(crate) fn day_of(ts_minute: i64) -> i64 {
    ts_minute.div_euclid(MINUTES_PER_DAY)
}

/// `year * 12 + month0`, so consecutive months differ by one.
pub(crate) fn month_index_of_day(day: i64) -> i32 {
    DateTime::from_timestamp(day * 86_400, 0)
        .map(|d| d.year() * 12 + d.month0() as i32)
        .unwrap_or(0)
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
    fn month_index_counts_months() {
        assert_eq!(month_index_of_day(20_270), 2025 * 12 + 6);
        assert_eq!(month_index_of_day(20_270 - 1), 2025 * 12 + 5);
        assert_eq!(month_index_of_day(0), 1970 * 12);
    }
}
