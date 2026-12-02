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
    // "Hello" and "hello" stay distinct; the Words tab folds case later.
    assert_eq!(t.unique_words, 4);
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
    assert_eq!(of(joy).totals.unique_words, 3);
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
fn participant_filter_counts_sessions_from_the_selected_people() {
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
    // Joy's two messages are 40 minutes apart, past the 30-minute gap.
    assert_eq!(a.sessions.count, 2);
    assert_eq!(a.sessions.longest.unwrap().messages, 1);
    assert_eq!(a.longest_gap.unwrap().minutes, 40);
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

fn stop_options(extra: &[&str], removed: &[&str]) -> stats::StatsOptions {
    stats::StatsOptions {
        extra_stop_words: extra.iter().map(|w| w.to_string()).collect(),
        removed_stop_words: removed.iter().map(|w| w.to_string()).collect(),
        ..Default::default()
    }
}

fn top_words(w: &stats::WordStats) -> Vec<(&str, i64)> {
    w.top_words
        .iter()
        .map(|c| (c.word.as_str(), c.total))
        .collect()
}

#[test]
fn top_words_skip_stop_words_and_reaction_notices() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "The pizza is sooooo good"),
            m(ME, "Jul 01, 2025 9:01 am", "pizza pizza PIZZA tonight"),
            m("Joy", "Jul 01, 2025 9:02 am", "친구가 피자 좋아해"),
            m(
                ME,
                "Jul 01, 2025 9:03 am",
                "친구한테 피자 사줘 https://pizza.example/x",
            ),
            m("Joy", "Jul 01, 2025 9:04 am", "Reacted 😂 to your message"),
            m(ME, "Jul 01, 2025 9:05 am", "Liked a message"),
        ],
    );
    let w = stats::words(lib.conn(), &whole(id), &Default::default()).unwrap();
    assert_eq!(
        &top_words(&w)[..3],
        &[("pizza", 4), ("친구", 2), ("피자", 2)]
    );
    assert!(top_words(&w)
        .iter()
        .all(|(word, _)| !["the", "is", "so"].contains(word)));
    assert!(!top_words(&w).iter().any(|(word, _)| *word == "reacted"));
    // Every word, stop words too, but not the URL.
    assert_eq!(w.total_words, 15);

    let joy = person(&lib, id, "Joy");
    let bob = person(&lib, id, ME);
    let pos = |pid| {
        w.people
            .iter()
            .position(|p| p.participant_id == pid)
            .unwrap()
    };
    assert_eq!(w.top_words[0].by_person[pos(joy)], 1);
    assert_eq!(w.top_words[0].by_person[pos(bob)], 3);
    assert_eq!(w.people[pos(bob)].messages, 3);
    let repeat = &w.most_repeated[0];
    assert_eq!((repeat.word.as_str(), repeat.count), ("pizza", 3));
    assert_eq!(repeat.participant_id, bob);
    // "pizza pizza PIZZA" is mixed; the Korean message has no cased letters.
    assert_eq!(w.people[pos(bob)].capitalization.mixed, 1);
    assert_eq!(w.people[pos(bob)].capitalization.lowercase, 0);
    assert_eq!(w.people[pos(joy)].capitalization.capitalized, 1);

    let shared: Vec<&str> = w.shared.iter().map(|c| c.word.as_str()).collect();
    assert_eq!(shared, vec!["pizza", "친구", "피자"]);

    let custom = stats::words(lib.conn(), &whole(id), &stop_options(&["Pizza"], &["the"])).unwrap();
    assert!(!top_words(&custom).iter().any(|(word, _)| *word == "pizza"));
    assert!(top_words(&custom).contains(&("the", 1)));
}

#[test]
fn distinctive_words_compare_with_everyone_else() {
    let tmp = tempfile::tempdir().unwrap();
    let mut msgs = Vec::new();
    for i in 0..5 {
        let time = format!("Jul 0{}, 2025 9:00 am", i + 1);
        msgs.push(m("Joy", &time, "cats are lovely and cats are fun"));
        msgs.push(m(
            ME,
            &time.replace("9:00", "9:01"),
            "dogs are lovely and dogs are fun",
        ));
    }
    let (lib, id) = chat(tmp.path(), "joy_111", "Joy", &msgs);
    let joy = person(&lib, id, "Joy");
    let words_of = |w: &stats::WordStats, pid: i64| -> Vec<String> {
        let p = w.people.iter().find(|p| p.participant_id == pid).unwrap();
        p.distinctive.iter().map(|d| d.word.clone()).collect()
    };

    let w = stats::words(lib.conn(), &whole(id), &Default::default()).unwrap();
    assert_eq!(words_of(&w, joy), vec!["cats"]);
    assert_eq!(words_of(&w, person(&lib, id, ME)), vec!["dogs"]);

    // Only Joy selected: still compared with Bob, who is not in the result.
    let only_joy = stats::StatsFilter {
        participant_ids: vec![joy],
        ..whole(id)
    };
    let w = stats::words(lib.conn(), &only_joy, &Default::default()).unwrap();
    assert_eq!(w.people.len(), 1);
    assert_eq!(words_of(&w, joy), vec!["cats"]);
    assert!(w.top_words.iter().all(|c| c.word != "dogs"));
    assert!(w.shared.is_empty());

    // The two six-word phrases cover the message; shorter pieces only occur inside
    // them, and two-word phrases are listed as bigrams only.
    let phrases: Vec<&str> = w.phrases.iter().map(|c| c.word.as_str()).collect();
    assert_eq!(
        phrases,
        vec![
            "are lovely and cats are fun",
            "cats are lovely and cats are"
        ]
    );
    assert_eq!(w.phrases[0].total, 5);
    assert_eq!(w.bigrams[0].word, "cats are");
    assert_eq!(w.bigrams[0].total, 10);
}

#[test]
fn word_timeline_counts_each_month() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jan 10, 2025 9:00 am", "Good night, good night"),
            m(ME, "Feb 10, 2025 9:00 am", "hello"),
            m(ME, "Mar 10, 2025 9:00 am", "good niiiight!"),
        ],
    );
    let t = stats::word_timeline(lib.conn(), &whole(id), "Good Night").unwrap();
    assert_eq!(t.query, vec!["good", "night"]);
    let months: Vec<(i32, i64)> = t.months.iter().map(|m| (m.month, m.total)).collect();
    assert_eq!(
        months,
        vec![(2025 * 12, 2), (2025 * 12 + 1, 0), (2025 * 12 + 2, 1)]
    );
    assert_eq!(t.total, 3);

    let t = stats::word_timeline(lib.conn(), &whole(id), "친구").unwrap();
    assert_eq!(t.total, 0);
    assert_eq!(t.months.len(), 3);
}

#[test]
fn categories_count_laughter_and_korean_words() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "ㅋㅋㅋㅋ 헐 대박"),
            m(ME, "Jul 01, 2025 9:01 am", "hahaha lol 진짜"),
        ],
    );
    let w = stats::words(lib.conn(), &whole(id), &Default::default()).unwrap();
    let of = |c: stats::Category| w.categories.iter().find(|x| x.category == c).unwrap();
    assert_eq!(w.categories.len(), 7);
    assert_eq!(of(stats::Category::Laughter).total, 3);
    assert_eq!(of(stats::Category::Surprise).total, 2);
    assert_eq!(of(stats::Category::Intensifiers).total, 1);
    assert_eq!(of(stats::Category::Abbreviations).total, 1);
    let laughs: Vec<&str> = of(stats::Category::Laughter)
        .top_terms
        .iter()
        .map(|t| t.word.as_str())
        .collect();
    assert_eq!(laughs, vec!["haha", "lol", "ㅋㅋ"]);
}

#[test]
fn emoji_counts_share_and_expressions() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jan 10, 2025 9:00 am", "ㅋㅋㅋㅋ 😂😂 대박"),
            m("Joy", "Jan 10, 2025 9:01 am", "WHAT ARE YOU DOING?!"),
            m(ME, "Mar 10, 2025 9:00 am", "lol 😂 soooo good :) ❤"),
            m(ME, "Mar 10, 2025 9:01 am", "no emoji here..."),
            m("Joy", "Mar 10, 2025 9:02 am", "Reacted 😂 to your message"),
        ],
    );
    let joy = person(&lib, id, "Joy");
    let bob = person(&lib, id, ME);
    let e = stats::emoji(lib.conn(), &whole(id)).unwrap();
    let pos = |pid| {
        e.people
            .iter()
            .position(|p| p.participant_id == pid)
            .unwrap()
    };

    assert_eq!((e.messages, e.emoji, e.unique_emoji), (4, 4, 2));
    assert_eq!(e.messages_with_emoji, 2);
    assert_eq!(e.emoji_share, 0.5);
    assert_eq!(e.top_emoji[0].label, "😂");
    assert_eq!(e.top_emoji[0].total, 3);
    assert_eq!(e.top_emoji[1].label, "❤️");
    assert_eq!(e.people[pos(joy)].emoji, 2);
    assert_eq!(e.people[pos(joy)].emoji_share, 0.5);
    assert_eq!(e.people[pos(bob)].unique_emoji, 2);
    assert_eq!(e.sequences.len(), 1);
    assert_eq!(e.sequences[0].label, "😂😂");

    let months: Vec<(i32, i64)> = e.months.iter().map(|m| (m.month, m.total)).collect();
    assert_eq!(
        months,
        vec![(2025 * 12, 2), (2025 * 12 + 1, 0), (2025 * 12 + 2, 2)]
    );

    let x = &e.expressions;
    let label = |v: &[stats::LabelCount], l: &str| v.iter().find(|c| c.label == l).map(|c| c.total);
    assert_eq!(label(&x.emoticons, ":)"), Some(1));
    assert_eq!(label(&x.punctuation, "?!"), Some(1));
    assert_eq!(label(&x.punctuation, "..."), Some(1));
    assert_eq!(x.all_caps_by_person[pos(joy)], 1);
    assert_eq!(x.all_caps_by_person[pos(bob)], 0);
    // ㅋㅋㅋㅋ is laughter, not a stretched word.
    assert_eq!(x.stretched.len(), 1);
    assert_eq!(x.stretched[0].word, "so");
    assert_eq!(x.stretched[0].longest, "soooo");
    assert_eq!(x.stretched_by_person[pos(bob)], 1);
    assert_eq!(label(&x.laughter, "😂"), Some(3));
    assert_eq!(label(&x.laughter, "ㅋㅋ"), Some(1));
    assert_eq!(label(&x.laughter, "lol"), Some(1));
    assert_eq!(x.laughter[0].label, "😂");
}

#[test]
fn generated_text_is_left_out_of_text_statistics() {
    let tmp = tempfile::tempdir().unwrap();
    let mut msgs = Vec::new();
    for i in 0..4 {
        let time = format!("Jul 0{}, 2025 9:00 am", i + 1);
        msgs.push(m("Joy", &time, "Joy sent an attachment."));
        msgs.push(m(
            ME,
            &time.replace("9:00", "9:01"),
            "You sent an attachment.",
        ));
    }
    msgs.push(m("Joy", "Jul 09, 2025 9:00 am", "see you soon (edited)"));
    let (lib, id) = chat(tmp.path(), "joy_111", "Joy", &msgs);

    let o = stats::overview(lib.conn(), &whole(id)).unwrap();
    assert_eq!(o.total.messages, 9);
    assert_eq!(o.total.text_messages, 1);
    assert_eq!(o.total.words, 3);

    let w = stats::words(lib.conn(), &whole(id), &Default::default()).unwrap();
    assert!(w.phrases.is_empty() && w.bigrams.is_empty());
    let words: Vec<&str> = w.top_words.iter().map(|c| c.word.as_str()).collect();
    assert_eq!(words, vec!["see", "soon"]);
}

fn reply_options(max: i64, exclude: &[&str]) -> stats::StatsOptions {
    stats::StatsOptions {
        response_max_min: max,
        response_exclude_kinds: exclude.iter().map(|k| k.to_string()).collect(),
        ..Default::default()
    }
}

/// Joy writes twice, Bob answers 45 minutes later (after a 30-minute session gap),
/// then Joy, a like from Bob and Joy again.
fn reply_chat(tmp: &std::path::Path) -> (Library, i64) {
    chat(
        tmp,
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 8:50 am", "hello"),
            m("Joy", "Jul 01, 2025 8:59 am", "are you there"),
            m(ME, "Jul 01, 2025 9:44 am", "yes sorry"),
            m("Joy", "Jul 01, 2025 9:45 am", "no worries"),
            m(ME, "Jul 01, 2025 9:47 am", "Liked a message"),
            m("Joy", "Jul 01, 2025 9:47 am", "ok"),
        ],
    )
}

#[test]
fn replies_pair_across_sessions_within_the_window() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = reply_chat(tmp.path());
    let joy = person(&lib, id, "Joy");
    let bob = person(&lib, id, ME);

    let i = stats::interactions(lib.conn(), &whole(id), &Default::default()).unwrap();
    assert_eq!(i.response_max_min, 360);
    let r = &i.responses;
    assert_eq!(r.count, 4);
    assert_eq!(r.avg_minutes, 12.0);
    assert_eq!(r.median_minutes, Some(1.5));
    let fastest = r.fastest.unwrap();
    assert_eq!((fastest.participant_id, fastest.minutes), (joy, 0));
    let slowest = r.slowest.unwrap();
    assert_eq!((slowest.participant_id, slowest.minutes), (bob, 45));
    assert_eq!(slowest.to_participant_id, joy);
    assert_eq!(slowest.minute, minute(2025, 7, 1, 9, 44));

    let of = |pid: i64| i.people.iter().find(|p| p.participant_id == pid).unwrap();
    assert_eq!(of(bob).responses.count, 2);
    assert_eq!(of(bob).responses.avg_minutes, 23.5);
    assert_eq!(of(joy).responses.median_minutes, Some(0.5));

    let totals: Vec<i64> = i.histogram.iter().map(|b| b.total).collect();
    assert_eq!(totals, vec![1, 2, 0, 1, 0]);
    assert_eq!(i.histogram.last().unwrap().max, 360);
    assert_eq!(i.by_hour.len(), 24);
    assert_eq!((i.by_hour[8].count, i.by_hour[9].count), (1, 3));
    assert_eq!(i.by_hour[8].avg_minutes, 45.0);
}

#[test]
fn response_window_and_excluded_kinds_drop_replies() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = reply_chat(tmp.path());

    let i = stats::interactions(lib.conn(), &whole(id), &reply_options(30, &[])).unwrap();
    assert_eq!(i.responses.count, 3);
    assert_eq!(i.responses.slowest.unwrap().minutes, 2);
    assert_eq!(i.histogram.last().unwrap().max, 30);

    let i = stats::interactions(lib.conn(), &whole(id), &reply_options(360, &["like"])).unwrap();
    let minutes: Vec<i64> = [i.responses.fastest, i.responses.slowest]
        .iter()
        .map(|r| r.unwrap().minutes)
        .collect();
    assert_eq!(i.responses.count, 2);
    assert_eq!(minutes, vec![1, 45]);
}

#[test]
fn responses_are_credited_to_the_selected_replier() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = reply_chat(tmp.path());
    let joy = person(&lib, id, "Joy");
    let filter = stats::StatsFilter {
        participant_ids: vec![joy],
        ..whole(id)
    };
    let i = stats::interactions(lib.conn(), &filter, &Default::default()).unwrap();
    assert_eq!(i.people.len(), 1);
    assert_eq!(i.responses.count, 2);
    assert!(i.histogram.iter().all(|b| b.by_person.len() == 1));
    assert_eq!(i.people[0].responses.slowest.unwrap().minutes, 1);
}

#[test]
fn group_chat_turn_taking() {
    let tmp = tempfile::tempdir().unwrap();
    let long = "on my way now, I will be there in about ten minutes";
    let (lib, id) = chat(
        tmp.path(),
        "trip_222",
        "Weekend trip",
        &[
            m("Ann", "Jul 02, 2025 9:00 am", "anyone up?"),
            m("Ann", "Jul 02, 2025 9:01 am", "hello"),
            m(ME, "Jul 02, 2025 9:05 am", "yes"),
            m("Cat", "Jul 02, 2025 9:06 am", "me too"),
            m(ME, "Jul 02, 2025 11:00 am", "lunch?"),
            m("Cat", "Jul 02, 2025 11:02 am", "sure"),
            m("Cat", "Jul 02, 2025 11:03 am", "where"),
            m("Cat", "Jul 02, 2025 11:04 am", "when"),
            m("Cat", "Jul 02, 2025 2:00 pm", "here"),
            m("Ann", "Jul 02, 2025 2:10 pm", long),
        ],
    );
    let ann = person(&lib, id, "Ann");
    let bob = person(&lib, id, ME);
    let cat = person(&lib, id, "Cat");
    let i = stats::interactions(lib.conn(), &whole(id), &Default::default()).unwrap();
    let of = |pid: i64| i.people.iter().find(|p| p.participant_id == pid).unwrap();

    assert_eq!(i.sessions, 3);
    let starts: Vec<(i64, i64)> = [ann, bob, cat]
        .iter()
        .map(|&p| (of(p).initiated, of(p).ended))
        .collect();
    assert_eq!(starts, vec![(1, 1), (1, 0), (1, 2)]);
    assert_eq!(of(ann).initiation_share, 1.0 / 3.0);

    assert_eq!(
        (of(ann).runs, of(ann).double_texts, of(ann).consecutive),
        (2, 1, 1)
    );
    assert_eq!((of(bob).runs, of(bob).double_texts), (2, 0));
    assert_eq!(
        (of(cat).runs, of(cat).double_texts, of(cat).consecutive),
        (2, 1, 3)
    );
    assert_eq!(of(cat).avg_run, 2.5);
    let run = i.longest_run.unwrap();
    assert_eq!(
        (run.participant_id, run.messages, run.minutes),
        (cat, 4, 178)
    );
    let streak = i.longest_streak.unwrap();
    assert_eq!(
        (streak.participant_id, streak.messages, streak.minutes),
        (cat, 3, 2)
    );
    assert_eq!(streak.start_minute, minute(2025, 7, 2, 11, 2));

    assert_eq!(
        (of(ann).questions, of(bob).questions, of(cat).questions),
        (1, 1, 0)
    );
    assert_eq!(of(bob).question_share, 0.5);
    assert_eq!((of(ann).messages, of(ann).received), (3, 7));
    assert_eq!(of(cat).sent_received_ratio, 1.0);
    assert_eq!(of(bob).sent_received_ratio, 0.25);

    assert_eq!(i.responses.count, 5);
    assert_eq!(i.long_reply_words, 12);
    assert_eq!((of(ann).short_replies, of(ann).long_replies), (0, 0));
    assert_eq!((of(bob).short_replies, of(cat).short_replies), (2, 2));
    assert_eq!(of(cat).long_replies, 0);
}

#[test]
fn long_replies_exceed_the_reply_word_percentile() {
    let tmp = tempfile::tempdir().unwrap();
    let long = "one two three four five six seven eight nine ten";
    let mut msgs = Vec::new();
    for i in 0..10 {
        msgs.push(m("Joy", &format!("Jul 01, 2025 9:{:02} am", i * 2), "hi"));
        let reply = if i == 9 { long } else { "ok" };
        msgs.push(m(ME, &format!("Jul 01, 2025 9:{:02} am", i * 2 + 1), reply));
    }
    let (lib, id) = chat(tmp.path(), "joy_111", "Joy", &msgs);
    let joy = person(&lib, id, "Joy");
    let bob = person(&lib, id, ME);
    let i = stats::interactions(lib.conn(), &whole(id), &Default::default()).unwrap();
    let of = |pid: i64| i.people.iter().find(|p| p.participant_id == pid).unwrap();

    assert_eq!(i.long_reply_words, 1);
    assert_eq!((of(bob).short_replies, of(bob).long_replies), (9, 1));
    assert_eq!((of(joy).short_replies, of(joy).long_replies), (9, 0));
}

#[test]
fn comparison_matches_the_other_statistics() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "hi!! 😀"),
            m(ME, "Jul 01, 2025 9:03 am", "hey, how are you?"),
            m("Joy", "Jul 01, 2025 9:04 am", "good"),
            m("Joy", "Jul 01, 2025 11:30 pm", "night 😴😴"),
            m(ME, "Jul 02, 2025 8:00 am", "see https://example.com"),
        ],
    );
    let joy = person(&lib, id, "Joy");
    let options = stats::StatsOptions::default();
    let c = stats::compare(lib.conn(), &whole(id), &options).unwrap();
    let o = stats::overview(lib.conn(), &whole(id)).unwrap();
    let e = stats::emoji(lib.conn(), &whole(id)).unwrap();
    let i = stats::interactions(lib.conn(), &whole(id), &options).unwrap();

    assert_eq!(c.people.len(), 2);
    for (p, cp) in c.people.iter().enumerate() {
        assert_eq!(cp.participant_id, o.people[p].participant_id);
        assert_eq!(cp.messages, o.people[p].totals.messages);
        assert_eq!(cp.unique_words, o.people[p].totals.unique_words);
        assert_eq!(cp.links, o.people[p].totals.links);
        assert_eq!(cp.emoji, e.people[p].emoji);
        assert_eq!(cp.responses, i.people[p].responses.count);
        assert_eq!(cp.initiated, i.people[p].initiated);
        assert_eq!(cp.questions, i.people[p].questions);
        let hours: f64 = c.hourly_share[p].iter().sum();
        let days: f64 = c.weekday_share[p].iter().sum();
        assert!((hours - 1.0).abs() < 1e-9 && (days - 1.0).abs() < 1e-9);
        assert_eq!(c.hourly_share[p].len(), 24);
    }
    let j = c.people.iter().find(|p| p.participant_id == joy).unwrap();
    assert_eq!((j.messages, j.emoji, j.peak_hour), (3, 3, Some(9)));
    assert_eq!(j.response_avg_minutes, 1.0);
    let marks: Vec<(&str, i64)> = j
        .punctuation
        .iter()
        .filter(|m| m.count > 0)
        .map(|m| (m.mark.as_str(), m.count))
        .collect();
    assert_eq!(marks, vec![("!!", 1)]);
}

#[test]
fn records_pick_the_earliest_extremes() {
    let tmp = tempfile::tempdir().unwrap();
    let pizza = "pizza pizza pizza and more pizza tonight 🍕🍕🍕";
    let msgs = [
        m("Joy", "Jul 01, 2025 9:00 am", "hello there friend"),
        m(ME, "Jul 01, 2025 9:01 am", "k"),
        m("Joy", "Jul 01, 2025 9:02 am", pizza),
        m(ME, "Jul 01, 2025 9:03 am", "").photo("1.jpg"),
        m(ME, "Jul 02, 2025 10:00 am", "ok and you"),
        m("Joy", "Aug 03, 2025 9:00 am", "x"),
    ];
    let export = write_chat(
        tmp.path(),
        "2025-08-05",
        "joy_111",
        "Joy",
        &msgs,
        100,
        &["1.jpg"],
    );
    let mut lib = library(tmp.path());
    run(&mut lib, &[export]);
    let id = query::threads(lib.conn()).unwrap()[0].id;
    let joy = person(&lib, id, "Joy");
    let bob = person(&lib, id, ME);
    let jul_1 = minute(2025, 7, 1, 0, 0) / 1440;

    let r = stats::records(lib.conn(), &whole(id), &Default::default()).unwrap();
    let longest = r.longest_message.unwrap();
    assert_eq!(
        (longest.participant_id, longest.preview.as_str()),
        (joy, pizza)
    );
    let shortest = r.shortest_message.unwrap();
    assert_eq!((shortest.participant_id, shortest.value), (bob, 1));
    assert_eq!(shortest.preview, "k");
    let emoji = r.most_emoji_message.unwrap();
    assert_eq!((emoji.value, emoji.minute), (3, minute(2025, 7, 1, 9, 2)));

    let day = r.most_messages_day.unwrap();
    assert_eq!((day.day, day.value), (jul_1, 4));
    assert_eq!(r.most_words_day.unwrap().day, jul_1);
    assert_eq!(r.most_media_day.unwrap().value, 1);
    let month = r.most_active_month.unwrap();
    assert_eq!((month.period, month.value), (2025 * 12 + 6, 5));
    assert_eq!(r.most_active_year.unwrap().value, 6);
    let word = r.top_word_day.unwrap();
    assert_eq!(
        (word.day, word.word.as_str(), word.count),
        (jul_1, "pizza", 4)
    );

    assert_eq!(r.longest_conversation.unwrap().minutes, 3);
    let silence = r.longest_silence.unwrap();
    assert_eq!(silence.to_minute, minute(2025, 8, 3, 9, 0));
    let fastest = r.fastest_response.unwrap();
    assert_eq!((fastest.participant_id, fastest.minutes), (bob, 1));
    let run = r.most_consecutive.unwrap();
    assert_eq!((run.participant_id, run.messages), (bob, 2));

    let filter = stats::StatsFilter {
        participant_ids: vec![joy],
        ..whole(id)
    };
    let r = stats::records(lib.conn(), &filter, &Default::default()).unwrap();
    assert_eq!(r.shortest_message.unwrap().preview, "x");
    assert_eq!(r.most_media_day, None);
    assert_eq!(r.most_messages_day.unwrap().value, 2);
}

/// The texts of messages listed by a drill-down, in order.
fn drilled(lib: &Library, filter: &stats::StatsFilter, q: stats::DrillQuery) -> Vec<String> {
    drilled_with(lib, filter, &Default::default(), q)
}

fn drilled_with(
    lib: &Library,
    filter: &stats::StatsFilter,
    options: &stats::StatsOptions,
    q: stats::DrillQuery,
) -> Vec<String> {
    let ids = stats::drill(lib.conn(), filter, options, &q).unwrap();
    query::messages_by_ids(lib.conn(), &ids)
        .unwrap()
        .into_iter()
        .map(|h| h.message.text.unwrap_or_default())
        .collect()
}

#[test]
fn drill_lists_the_messages_of_a_day_hour_weekday_month_or_year() {
    use stats::DrillQuery as Q;
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jun 30, 2025 11:00 pm", "june"),
            m(ME, "Jul 01, 2025 9:00 am", "a"),
            m("Joy", "Jul 01, 2025 9:20 am", "b"),
            m(ME, "Jul 01, 2025 2:00 pm", "c"),
            m("Joy", "Jul 08, 2025 9:05 am", "d"),
            m(ME, "Jul 09, 2025 9:00 am", "e"),
            m("Joy", "Jan 02, 2026 9:00 am", "f"),
        ],
    );
    let all = whole(id);
    let jul_1 = minute(2025, 7, 1, 0, 0) / 1440;
    let tuesday = 2;

    assert_eq!(drilled(&lib, &all, Q::Day { day: jul_1 }), ["a", "b", "c"]);
    let joy_only = stats::StatsFilter {
        participant_ids: vec![person(&lib, id, "Joy")],
        ..whole(id)
    };
    assert_eq!(drilled(&lib, &joy_only, Q::Day { day: jul_1 }), ["b"]);

    let nine = |weekday| Q::Hour { hour: 9, weekday };
    assert_eq!(drilled(&lib, &all, nine(None)), ["a", "b", "d", "e", "f"]);
    assert_eq!(drilled(&lib, &all, nine(Some(tuesday))), ["a", "b", "d"]);
    assert_eq!(
        drilled(&lib, &all, Q::Weekday { weekday: tuesday }),
        ["a", "b", "c", "d"]
    );

    let july = Q::Month {
        month: 2025 * 12 + 6,
    };
    assert_eq!(drilled(&lib, &all, july.clone()), ["a", "b", "c", "d", "e"]);
    assert_eq!(
        drilled(
            &lib,
            &all,
            Q::Month {
                month: 2025 * 12 + 5
            }
        ),
        ["june"]
    );
    assert_eq!(drilled(&lib, &all, Q::Year { year: 2025 }).len(), 6);
    assert_eq!(drilled(&lib, &all, Q::Year { year: 2026 }), ["f"]);

    let first_day = stats::StatsFilter {
        to_minute: Some(minute(2025, 7, 1, 23, 59)),
        ..whole(id)
    };
    assert_eq!(drilled(&lib, &first_day, july), ["a", "b", "c"]);
}

#[test]
fn drill_lists_a_conversation_session() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "a"),
            m(ME, "Jul 01, 2025 9:10 am", "b"),
            m("Joy", "Jul 01, 2025 9:20 am", "c"),
            m(ME, "Jul 01, 2025 11:00 am", "d"),
        ],
    );
    let longest = activity(&lib, &whole(id), 30).sessions.longest.unwrap();
    let q = stats::DrillQuery::Session {
        first_sort_key: longest.first_sort_key,
        last_sort_key: longest.last_sort_key,
    };
    let texts = drilled(&lib, &whole(id), q);
    assert_eq!(texts, ["a", "b", "c"]);
    assert_eq!(texts.len() as i64, longest.messages);
}

#[test]
fn drill_lists_messages_with_a_word_phrase_emoji_or_category() {
    use stats::DrillQuery as Q;
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "joy_111",
        "Joy",
        &[
            m("Joy", "Jul 01, 2025 9:00 am", "Soooo good"),
            m(ME, "Jul 01, 2025 9:01 am", "so so good"),
            m("Joy", "Jul 01, 2025 9:02 am", "pizza tonight?"),
            m(ME, "Jul 01, 2025 9:03 am", "I want pizza tonight 🍕"),
            m(
                "Joy",
                "Jul 01, 2025 9:04 am",
                "see https://pizza.example.com",
            ),
            m(ME, "Jul 01, 2025 9:05 am", "ㅋㅋㅋ"),
            m("Joy", "Jul 01, 2025 9:06 am", "hahaha 🍕🍕"),
        ],
    );
    let all = whole(id);
    let word = |w: &str| Q::Word { word: w.into() };

    assert_eq!(
        drilled(&lib, &all, word("so")),
        ["Soooo good", "so so good"]
    );
    let timeline = stats::word_timeline(lib.conn(), &all, "so").unwrap();
    assert_eq!(timeline.total, 3);

    let phrase = Q::Phrase {
        phrase: "Pizza tonight".into(),
    };
    let texts = drilled(&lib, &all, phrase);
    assert_eq!(texts, ["pizza tonight?", "I want pizza tonight 🍕"]);
    let timeline = stats::word_timeline(lib.conn(), &all, "Pizza tonight").unwrap();
    assert_eq!(timeline.total, texts.len() as i64);
    assert_eq!(drilled(&lib, &all, word("pizza")).len(), 2);

    let pizza = Q::Emoji {
        emoji: "🍕".into()
    };
    assert_eq!(
        drilled(&lib, &all, pizza),
        ["I want pizza tonight 🍕", "hahaha 🍕🍕"]
    );
    let laughs = Q::Category {
        category: stats::Category::Laughter,
    };
    assert_eq!(drilled(&lib, &all, laughs), ["ㅋㅋㅋ", "hahaha 🍕🍕"]);
    assert!(drilled(&lib, &all, word("")).is_empty());
}

/// Asserts that every response-time bucket lists as many replies as it counts.
fn assert_buckets_drill(lib: &Library, filter: &stats::StatsFilter, options: &stats::StatsOptions) {
    let i = stats::interactions(lib.conn(), filter, options).unwrap();
    for b in &i.histogram {
        let q = stats::DrillQuery::ResponseBucket {
            min: b.min,
            max: b.max,
        };
        let ids = stats::drill(lib.conn(), filter, options, &q).unwrap();
        assert_eq!(ids.len() as i64, b.total, "{}..={} minutes", b.min, b.max);
    }
}

#[test]
fn drill_lists_the_replies_of_each_response_bucket() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = reply_chat(tmp.path());
    let joy = person(&lib, id, "Joy");
    let joy_only = stats::StatsFilter {
        participant_ids: vec![joy],
        ..whole(id)
    };
    for options in [
        Default::default(),
        reply_options(30, &[]),
        reply_options(360, &["like"]),
    ] {
        assert_buckets_drill(&lib, &whole(id), &options);
        assert_buckets_drill(&lib, &joy_only, &options);
    }
    let slow = stats::DrillQuery::ResponseBucket { min: 16, max: 60 };
    assert_eq!(drilled(&lib, &whole(id), slow), ["yes sorry"]);
    let quick = stats::DrillQuery::ResponseBucket { min: 1, max: 5 };
    let texts = drilled_with(&lib, &whole(id), &reply_options(360, &["like"]), quick);
    assert_eq!(texts, ["no worries"]);

    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "trip_222",
        "Weekend trip",
        &[
            m("Ann", "Jul 02, 2025 9:00 am", "anyone up?"),
            m("Ann", "Jul 02, 2025 9:01 am", "hello"),
            m(ME, "Jul 02, 2025 9:05 am", "yes"),
            m("Cat", "Jul 02, 2025 9:06 am", "me too"),
            m(ME, "Jul 02, 2025 11:00 am", "lunch?"),
            m("Cat", "Jul 02, 2025 11:02 am", "sure"),
            m("Ann", "Jul 03, 2025 9:00 am", "morning"),
        ],
    );
    assert_buckets_drill(&lib, &whole(id), &Default::default());
    assert_buckets_drill(&lib, &whole(id), &reply_options(60, &[]));
}

#[test]
fn session_list_agrees_with_activity_and_minute_ranges() {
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
            m(ME, "Jul 01, 2025 10:14 am", "f"),
            m(ME, "Jul 02, 2025 8:00 am", "g"),
        ],
    );
    let joy = person(&lib, id, "Joy");
    let options = stats::StatsOptions::default();
    let list = stats::session_list(lib.conn(), &whole(id), &options).unwrap();
    let a = activity(&lib, &whole(id), 30);
    assert_eq!(list.sessions.len() as i64, a.sessions.count);
    let longest = list.sessions.iter().map(|s| s.info).reduce(|best, s| {
        if s.minutes > best.minutes {
            s
        } else {
            best
        }
    });
    assert_eq!(longest, a.sessions.longest);
    let messages: Vec<i64> = list.sessions.iter().map(|s| s.info.messages).collect();
    assert_eq!(messages, vec![3, 3, 1]);

    let j = list.people.iter().position(|&p| p == joy).unwrap();
    let joy_counts: Vec<i64> = list.sessions.iter().map(|s| s.by_person[j]).collect();
    assert_eq!(joy_counts, vec![2, 1, 0]);

    for s in &list.sessions {
        let filter = stats::StatsFilter {
            from_minute: Some(s.info.start_minute),
            to_minute: Some(s.info.end_minute),
            ..whole(id)
        };
        let o = stats::overview(lib.conn(), &filter).unwrap();
        assert_eq!(o.total.messages, s.info.messages);
        assert_eq!(o.total.messages, s.by_person.iter().sum::<i64>());
    }

    let joy_only = stats::StatsFilter {
        participant_ids: vec![joy],
        ..whole(id)
    };
    let list = stats::session_list(lib.conn(), &joy_only, &options).unwrap();
    assert_eq!(list.people.len(), 1);
    let joy_messages: Vec<i64> = list.sessions.iter().map(|s| s.info.messages).collect();
    assert_eq!(joy_messages, vec![1, 1, 1]);
    assert!(list.sessions.iter().all(|s| s.by_person == vec![1]));
}

#[test]
fn drill_counts_match_the_statistics() {
    use stats::{DrillQuery as Q, LetterCase, ReplyLength, SessionEdge};
    let tmp = tempfile::tempdir().unwrap();
    let (lib, id) = chat(
        tmp.path(),
        "trip_222",
        "Weekend trip",
        &[
            m("Ann", "Jul 02, 2025 1:00 am", "HELLO THERE").photo("1.jpg"),
            m("Ann", "Jul 02, 2025 1:05 am", "still up"),
            m(ME, "Jul 02, 2025 9:05 am", "yes"),
            m("Cat", "Jul 02, 2025 9:06 am", "me too"),
            m(ME, "Jul 02, 2025 11:00 am", "lunch?"),
            m("Cat", "Jul 02, 2025 11:02 am", "sure"),
            m("Cat", "Jul 02, 2025 11:03 am", "where"),
            m("Ann", "Jul 05, 2025 10:00 am", "see https://example.com/x"),
            m(ME, "Jul 05, 2025 10:04 am", "mIxEd Case"),
        ],
    );
    let filter = whole(id);
    let options = stats::StatsOptions::default();
    let count = |q: Q| {
        stats::drill(lib.conn(), &filter, &options, &q)
            .unwrap()
            .len() as i64
    };
    let o = stats::overview(lib.conn(), &filter).unwrap();
    let i = stats::interactions(lib.conn(), &filter, &options).unwrap();
    let a = stats::activity(lib.conn(), &filter, &options).unwrap();
    let w = stats::words(lib.conn(), &filter, &options).unwrap();
    let e = stats::emoji(lib.conn(), &filter).unwrap();

    for b in &o.length_histogram {
        assert_eq!(
            count(Q::LengthBucket {
                min: b.min,
                max: b.max
            }),
            b.total,
            "length {}..{:?}",
            b.min,
            b.max
        );
    }
    for b in &o.words_histogram {
        assert_eq!(
            count(Q::WordBucket {
                min: b.min,
                max: b.max
            }),
            b.total,
            "words {}..{:?}",
            b.min,
            b.max
        );
    }
    assert_eq!(
        count(Q::Capitalization {
            pattern: LetterCase::Upper
        }),
        w.people
            .iter()
            .map(|p| p.capitalization.all_caps)
            .sum::<i64>()
    );
    assert_eq!(
        count(Q::Capitalization {
            pattern: LetterCase::Lower
        }),
        w.people
            .iter()
            .map(|p| p.capitalization.lowercase)
            .sum::<i64>()
    );
    assert_eq!(
        count(Q::Capitalization {
            pattern: LetterCase::Capitalized
        }),
        w.people
            .iter()
            .map(|p| p.capitalization.capitalized)
            .sum::<i64>()
    );
    assert_eq!(
        count(Q::Capitalization {
            pattern: LetterCase::Mixed
        }),
        w.people.iter().map(|p| p.capitalization.mixed).sum::<i64>()
    );

    assert_eq!(
        count(Q::Questions),
        i.people.iter().map(|p| p.questions).sum::<i64>()
    );
    assert_eq!(
        count(Q::ReplyLength {
            length: ReplyLength::Short
        }),
        i.people.iter().map(|p| p.short_replies).sum::<i64>()
    );
    assert_eq!(
        count(Q::ReplyLength {
            length: ReplyLength::Long
        }),
        i.people.iter().map(|p| p.long_replies).sum::<i64>()
    );
    for hour in 0..24 {
        assert_eq!(
            count(Q::ResponseHour { hour }),
            i.by_hour[hour as usize].count,
            "hour {hour}"
        );
    }
    assert_eq!(
        count(Q::SessionEdge {
            edge: SessionEdge::Start
        }),
        a.sessions.count
    );
    assert_eq!(
        count(Q::SessionEdge {
            edge: SessionEdge::End
        }),
        a.sessions.count
    );
    assert_eq!(count(Q::HourSpan { from: 0, to: 4 }), a.late_night.messages);
    assert_eq!(
        count(Q::Weekdays {
            weekdays: vec![0, 6]
        }),
        a.weekend.weekend_messages
    );
    assert_eq!(
        count(Q::Weekdays {
            weekdays: vec![1, 2, 3, 4, 5]
        }),
        a.weekend.weekday_messages
    );
    let streak = a.streak.unwrap();
    let on_streak: i64 = a
        .days
        .iter()
        .filter(|d| (streak.first_day..=streak.last_day).contains(&d.day))
        .map(|d| d.total)
        .sum::<i64>();
    assert_eq!(
        count(Q::DaySpan {
            first_day: streak.first_day,
            last_day: streak.last_day
        }),
        on_streak
    );
    assert_eq!(
        count(Q::DoubleTexts),
        i.people
            .iter()
            .map(|p| p.double_texts + p.consecutive)
            .sum::<i64>()
    );
    assert_eq!(count(Q::HasText), o.total.text_messages);
    assert_eq!(
        count(Q::HasEmoji),
        e.people.iter().map(|p| p.messages_with_emoji).sum::<i64>()
    );
    assert_eq!(count(Q::HasMedia), 1);
    assert_eq!(count(Q::HasLink), 1);
}
