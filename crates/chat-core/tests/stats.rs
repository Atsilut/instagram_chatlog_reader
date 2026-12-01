// SPDX-License-Identifier: AGPL-3.0-or-later

mod common;

use chat_core::query;
use chat_core::stats;
use chat_core::Library;
use common::{library, m, run, write_chat, M, ME};

/// Wall-clock minutes for a date and time, as the import stores them.
fn minute(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> i64 {
    chrono::NaiveDate::from_ymd_opt(y, mo, d)
        .unwrap()
        .and_hms_opt(h, mi, 0)
        .unwrap()
        .and_utc()
        .timestamp()
        / 60
}

/// Imports one chat and returns the library with the chat's id.
fn chat(tmp: &std::path::Path, folder: &str, title: &str, msgs: &[M]) -> (Library, i64) {
    let export = write_chat(tmp, "2025-08-01", folder, title, msgs, 100, &[]);
    let mut lib = library(tmp);
    run(&mut lib, &[export]);
    let id = query::threads(lib.conn())
        .unwrap()
        .into_iter()
        .find(|t| t.title == title)
        .unwrap()
        .id;
    (lib, id)
}

fn whole(thread_id: i64) -> stats::StatsFilter {
    stats::StatsFilter {
        thread_id,
        ..Default::default()
    }
}

fn person(lib: &Library, thread_id: i64, name: &str) -> i64 {
    query::participants(lib.conn(), thread_id)
        .unwrap()
        .into_iter()
        .find(|p| p.display_name == name)
        .unwrap()
        .id
}

#[test]
fn overview_counts_text_media_links_and_likes() {
    let tmp = tempfile::tempdir().unwrap();
    let msgs = [
        m("Joy", "Jul 01, 2025 9:00 am", "Hello hello world"),
        m(ME, "Jul 01, 2025 9:01 am", "").photo("1.jpg"),
        m(ME, "Jul 01, 2025 9:02 am", "see https://example.com/x"),
        m("Joy", "Jul 01, 2025 9:03 am", "Liked a message"),
        m("Joy", "Jul 01, 2025 9:04 am", "Reacted 😂 to your message"),
    ];
    let export = write_chat(
        tmp.path(),
        "2025-08-01",
        "joy_111",
        "Joy",
        &msgs,
        100,
        &["1.jpg"],
    );
    let mut lib = library(tmp.path());
    run(&mut lib, &[export]);
    let id = query::threads(lib.conn()).unwrap()[0].id;

    let o = stats::overview(lib.conn(), &whole(id)).unwrap();
    let t = &o.total;
    assert_eq!(t.messages, 4);
    assert_eq!(t.text_messages, 2);
    assert_eq!(t.words, 4);
    assert_eq!(t.characters, 20);
    assert_eq!(t.unique_words, 3);
    assert_eq!(t.links, 1);
    assert_eq!(t.media.photo, 1);
    assert_eq!(t.media_total, 1);
    assert_eq!(t.likes, 1);
    assert_eq!(t.avg_chars, 10.0);
    assert_eq!(t.avg_words, 2.0);
    assert_eq!((o.span_days, o.active_days), (1, 1));
    assert_eq!(t.per_day, 4.0);

    let joy = person(&lib, id, "Joy");
    let bob = person(&lib, id, ME);
    let of = |pid: i64| o.people.iter().find(|p| p.participant_id == pid).unwrap();
    assert_eq!(o.people.len(), 2);
    assert_eq!(of(joy).totals.messages, 2);
    assert_eq!(of(bob).totals.messages, 2);
    assert_eq!(of(joy).share, 0.5);
    assert_eq!(of(joy).totals.unique_words, 2);
    assert_eq!(of(bob).totals.links, 1);

    let lengths: Vec<i64> = o.length_histogram.iter().map(|b| b.total).collect();
    assert_eq!(lengths, vec![0, 1, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(o.words_histogram[0].total, 1);
    assert_eq!(o.words_histogram[2].total, 1);
}

#[test]
fn months_are_dense_between_first_and_last() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jan 15, 2025 9:00 am", "winter"),
            m(ME, "Mar 02, 2025 9:00 am", "spring"),
            m(ME, "Mar 03, 2025 9:00 am", "again"),
        ],
    );
    let o = stats::overview(lib.conn(), &whole(id)).unwrap();
    let months: Vec<(i32, i64)> = o.months.iter().map(|m| (m.month, m.total)).collect();
    assert_eq!(
        months,
        vec![(2025 * 12, 1), (2025 * 12 + 1, 0), (2025 * 12 + 2, 2)]
    );
    assert_eq!(o.span_days, 48);
    assert_eq!(o.active_days, 3);
    assert_eq!(o.total.per_month, 1.0);
}

#[test]
fn time_range_is_inclusive() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "a"),
            m(ME, "Jul 01, 2025 9:05 am", "b"),
            m("Joy", "Jul 01, 2025 9:10 am", "c"),
            m(ME, "Jul 01, 2025 9:15 am", "d"),
        ],
    );
    let filter = stats::StatsFilter {
        from_minute: Some(minute(2025, 7, 1, 9, 5)),
        to_minute: Some(minute(2025, 7, 1, 9, 10)),
        ..whole(id)
    };
    let o = stats::overview(lib.conn(), &filter).unwrap();
    assert_eq!(o.total.messages, 2);
    assert_eq!(o.first_minute, Some(minute(2025, 7, 1, 9, 5)));
    assert_eq!(o.last_minute, Some(minute(2025, 7, 1, 9, 10)));
}

#[test]
fn group_chat_lists_every_participant() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "trip_222",
        "Weekend trip",
        &[
            m("Ann", "Jul 02, 2025 9:00 am", "trip?"),
            m(ME, "Jul 02, 2025 9:01 am", "yes"),
            m("Cat", "Jul 09, 2025 9:02 am", "me too"),
        ],
    );
    let filter = stats::StatsFilter {
        to_minute: Some(minute(2025, 7, 3, 0, 0)),
        ..whole(id)
    };
    let o = stats::overview(lib.conn(), &filter).unwrap();
    assert_eq!(o.people.len(), 3);
    let cat = person(&lib, id, "Cat");
    let cat = o.people.iter().find(|p| p.participant_id == cat).unwrap();
    assert_eq!(cat.totals.messages, 0);
    assert_eq!(cat.share, 0.0);
    assert!(o.months.iter().all(|m| m.by_person.len() == 3));
    assert!(o.length_histogram.iter().all(|b| b.by_person.len() == 3));
    assert_eq!(o.total.messages, 2);

    let a = stats::activity(lib.conn(), &filter, &Default::default()).unwrap();
    assert_eq!(a.people.len(), 3);
    assert!(a.hourly.iter().all(|h| h.by_person.len() == 3));
    assert!(a.days.iter().all(|d| d.by_person.len() == 3));
    assert_eq!(a.late_night.by_person.len(), 3);
}

fn activity(lib: &Library, filter: &stats::StatsFilter, gap: i64) -> stats::Activity {
    let options = stats::StatsOptions {
        session_gap_min: gap,
        ..Default::default()
    };
    stats::activity(lib.conn(), filter, &options).unwrap()
}

#[test]
fn sessions_split_on_gaps_longer_than_threshold() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "a"),
            m(ME, "Jul 01, 2025 9:10 am", "b"),
            m("Joy", "Jul 01, 2025 9:40 am", "c"),
            m(ME, "Jul 01, 2025 10:11 am", "d"),
            m("Joy", "Jul 01, 2025 10:12 am", "e"),
        ],
    );

    let a = activity(&lib, &whole(id), 30);
    assert_eq!(a.sessions.count, 2);
    let longest = a.sessions.longest.unwrap();
    assert_eq!((longest.minutes, longest.messages), (40, 3));
    assert_eq!(longest.start_minute, minute(2025, 7, 1, 9, 0));
    assert_eq!(a.sessions.avg_minutes, 20.5);
    assert_eq!(a.sessions.avg_messages, 2.5);
    let gap = a.longest_gap.unwrap();
    assert_eq!(gap.minutes, 31);
    assert_eq!(gap.from_minute, minute(2025, 7, 1, 9, 40));

    let a = activity(&lib, &whole(id), 60);
    assert_eq!(a.sessions.count, 1);
    assert_eq!(a.sessions.longest.unwrap().minutes, 72);
}

#[test]
fn streak_gap_and_active_days() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "one"),
            m(ME, "Jul 02, 2025 9:00 am", "two"),
            m("Joy", "Jul 03, 2025 9:00 am", "three"),
            m(ME, "Jul 03, 2025 10:00 pm", "late"),
            m("Joy", "Jul 05, 2025 8:00 am", "five"),
            m(ME, "Jul 06, 2025 9:00 am", "six"),
        ],
    );
    let day = |d: u32| minute(2025, 7, d, 0, 0) / 1440;

    let a = activity(&lib, &whole(id), 30);
    let streak = a.streak.unwrap();
    assert_eq!(
        (streak.days, streak.first_day, streak.last_day),
        (3, day(1), day(3))
    );
    assert_eq!(a.days.len(), 5);
    let gap = a.longest_gap.unwrap();
    assert_eq!(gap.from_minute, minute(2025, 7, 3, 22, 0));
    assert_eq!(gap.to_minute, minute(2025, 7, 5, 8, 0));
    assert_eq!(a.peak_days[0].day, day(3));
    assert_eq!(a.peak_days[0].total, 2);
    assert_eq!(
        a.day_bounds.avg_first_minute,
        Some((9 * 60 * 4 + 8 * 60) / 5)
    );
    let latest = a.day_bounds.latest_last.unwrap();
    assert_eq!((latest.day, latest.minute_of_day), (day(3), 22 * 60));

    let o = stats::overview(lib.conn(), &whole(id)).unwrap();
    assert_eq!((o.span_days, o.active_days), (6, 5));
}

#[test]
fn hours_weekdays_weekend_and_late_night() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 12:30 am", "night"),
            m(ME, "Jul 01, 2025 4:59 am", "still up"),
            m("Joy", "Jul 01, 2025 5:00 am", "morning"),
            m(ME, "Jul 05, 2025 10:00 am", "saturday"),
        ],
    );

    let a = activity(&lib, &whole(id), 30);
    assert_eq!(a.hourly[0].total, 1);
    assert_eq!(a.hourly[4].total, 1);
    assert_eq!(a.hourly[5].total, 1);
    assert_eq!(a.weekday[2].total, 3);
    assert_eq!(a.weekday[6].total, 1);
    assert_eq!(a.heatmap[2][0], 1);
    assert_eq!(a.heatmap[6][10], 1);
    assert_eq!(a.late_night.messages, 2);
    assert_eq!(a.late_night.share, 0.5);
    assert_eq!(
        a.late_night.busiest_day,
        Some(minute(2025, 7, 1, 0, 0) / 1440)
    );
    assert_eq!(a.weekend.weekend_messages, 1);
    assert_eq!(a.weekend.weekday_messages, 3);
    assert_eq!((a.weekend.weekday_days, a.weekend.weekend_days), (4, 1));
    assert_eq!(a.peak_hours, vec![0, 4, 5]);
    assert_eq!(a.years.len(), 1);
    assert_eq!(a.years[0].year, 2025);
}

#[test]
fn participant_filter_counts_selected_but_sessions_use_everyone() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "hi there"),
            m(ME, "Jul 01, 2025 9:20 am", "hello"),
            m("Joy", "Jul 01, 2025 9:40 am", "ok"),
        ],
    );
    let joy = person(&lib, id, "Joy");
    let filter = stats::StatsFilter {
        participant_ids: vec![joy],
        ..whole(id)
    };

    let o = stats::overview(lib.conn(), &filter).unwrap();
    assert_eq!(o.total.messages, 2);
    assert_eq!(o.total.words, 3);
    assert_eq!(o.people.len(), 1);
    assert_eq!(o.people[0].participant_id, joy);
    assert_eq!(o.people[0].share, 1.0);

    let a = activity(&lib, &filter, 30);
    assert_eq!(a.people, vec![joy]);
    assert_eq!(a.hourly[9].total, 2);
    assert_eq!(a.sessions.count, 1);
    assert_eq!(a.sessions.longest.unwrap().messages, 3);
    assert_eq!(a.longest_gap.unwrap().minutes, 20);
}

#[test]
fn empty_range_returns_zeroes_without_nan() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "hi"),
            m(ME, "Jul 01, 2025 9:01 am", "hey"),
        ],
    );
    let filter = stats::StatsFilter {
        to_minute: Some(minute(2025, 6, 1, 0, 0)),
        ..whole(id)
    };
    let o = stats::overview(lib.conn(), &filter).unwrap();
    assert_eq!(o.total, stats::Totals::default());
    assert_eq!((o.first_minute, o.span_days), (None, 0));
    assert!(o.months.is_empty());
    assert_eq!(o.people.len(), 2);
    serde_json::to_string(&o).unwrap();

    let a = activity(&lib, &filter, 30);
    assert!(a.days.is_empty() && a.months.is_empty() && a.years.is_empty());
    assert_eq!(a.sessions, stats::SessionStats::default());
    assert_eq!((a.longest_gap, a.streak), (None, None));
    assert_eq!(a.late_night.share, 0.0);
    assert!(a.peak_hours.is_empty());
    serde_json::to_string(&a).unwrap();
}

#[test]
fn bounds_ignore_reaction_notices() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "hi"),
            m(ME, "Jul 02, 2025 10:00 am", "Liked a message"),
            m("Joy", "Jul 03, 2025 11:00 am", "Reacted 😂 to your message"),
        ],
    );

    let b = stats::bounds(lib.conn(), id).unwrap().unwrap();
    assert_eq!(b.first_minute, minute(2025, 7, 1, 9, 0));
    assert_eq!(b.last_minute, minute(2025, 7, 2, 10, 0));
    assert_eq!(b.messages, 2);
    assert_eq!(stats::bounds(lib.conn(), id + 100).unwrap(), None);
}
