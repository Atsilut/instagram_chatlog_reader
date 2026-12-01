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
