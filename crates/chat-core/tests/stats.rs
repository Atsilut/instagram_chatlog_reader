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
