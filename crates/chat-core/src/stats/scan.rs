// SPDX-License-Identifier: AGPL-3.0-or-later

//! One ordered pass over the messages a [`StatsFilter`] covers.

use rusqlite::{params, Connection};
use serde::Serialize;

use super::{text, StatsFilter};
use crate::import::SEQ_PER_MINUTE;
use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Text,
    Media,
    Share,
    Link,
    Like,
    Empty,
}

impl Kind {
    fn parse(s: &str) -> Self {
        Self::from_name(s).unwrap_or(Self::Text)
    }

    /// The kind stored under `name`, or `None` for an unknown name.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "text" => Self::Text,
            "media" => Self::Media,
            "share" => Self::Share,
            "link" => Self::Link,
            "like" => Self::Like,
            "empty" => Self::Empty,
            _ => return None,
        })
    }

    /// Whether the message's text is something a person wrote.
    pub(crate) fn has_text(self) -> bool {
        !matches!(self, Self::Like | Self::Empty)
    }
}

/// Attachments by type. GIFs include GIPHY links; `share` is a shared post, reel or story.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaCounts {
    pub photo: i64,
    pub video: i64,
    pub audio: i64,
    pub gif: i64,
    pub file: i64,
    pub share: i64,
}

impl MediaCounts {
    pub fn total(&self) -> i64 {
        self.photo + self.video + self.audio + self.gif + self.file + self.share
    }

    pub(crate) fn add(&mut self, other: &MediaCounts) {
        self.photo += other.photo;
        self.video += other.video;
        self.audio += other.audio;
        self.gif += other.gif;
        self.file += other.file;
        self.share += other.share;
    }

    fn count(&mut self, part_type: &str) {
        match part_type {
            "photo" => self.photo += 1,
            "video" => self.video += 1,
            "audio" => self.audio += 1,
            "gif" | "remote_gif" => self.gif += 1,
            "file" => self.file += 1,
            "share" => self.share += 1,
            _ => {}
        }
    }
}

/// How much of each message to load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Detail {
    /// Sender and time only: text, media and links are left empty.
    Time,
    /// Also the text; media are left empty and links count only URLs in the text.
    Text,
    Full,
}

pub(crate) struct Row {
    pub id: i64,
    pub participant_id: i64,
    pub ts_minute: i64,
    pub sort_key: i64,
    pub kind: Kind,
    pub text: Option<String>,
    pub media: MediaCounts,
    /// Distinct URLs in the text and link previews.
    pub links: u32,
}

impl StatsFilter {
    pub(crate) fn selects(&self, participant_id: i64) -> bool {
        self.participant_ids.is_empty() || self.participant_ids.contains(&participant_id)
    }

    /// Inclusive `sort_key` range, so the `(thread_id, sort_key)` index serves the scan.
    fn sort_key_range(&self) -> (i64, i64) {
        (
            self.from_minute
                .map_or(i64::MIN, |m| m.saturating_mul(SEQ_PER_MINUTE)),
            self.to_minute.map_or(i64::MAX, |m| {
                m.saturating_mul(SEQ_PER_MINUTE)
                    .saturating_add(SEQ_PER_MINUTE - 1)
            }),
        )
    }
}

/// Calls `f` for every message in `sort_key` order with whether its sender is selected.
/// Reaction notices are skipped.
pub(crate) fn for_each(
    conn: &Connection,
    filter: &StatsFilter,
    detail: Detail,
    mut f: impl FnMut(&Row, bool),
) -> Result<()> {
    let (lo, hi) = filter.sort_key_range();
    let details = match detail {
        Detail::Time => "NULL, NULL, NULL",
        Detail::Text => "m.text, NULL, NULL",
        Detail::Full => {
            "m.text,
             (SELECT group_concat(p.type) FROM message_parts p WHERE p.message_id = m.id),
             (SELECT group_concat(p.url, char(10)) FROM message_parts p
               WHERE p.message_id = m.id AND p.type = 'link' AND p.url IS NOT NULL)"
        }
    };
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT m.participant_id, m.ts_minute, m.sort_key, m.kind, {details}, m.id
         FROM messages m
         WHERE m.thread_id = ?1 AND m.kind != 'reaction_notice'
           AND m.sort_key BETWEEN ?2 AND ?3
         ORDER BY m.sort_key"
    ))?;
    let mut rows = stmt.query(params![filter.thread_id, lo, hi])?;
    while let Some(r) = rows.next()? {
        let text = r.get::<_, Option<String>>(4)?.and_then(text::written);
        let part_types: Option<String> = r.get(5)?;
        let link_urls: Option<String> = r.get(6)?;

        let mut media = MediaCounts::default();
        for t in part_types.as_deref().unwrap_or("").split(',') {
            media.count(t);
        }
        let mut seen: Vec<&str> = link_urls.as_deref().unwrap_or("").lines().collect();
        seen.extend(text.as_deref().into_iter().flat_map(text::urls));
        seen.retain(|u| !u.is_empty());
        seen.sort_unstable();
        seen.dedup();

        let row = Row {
            id: r.get(7)?,
            participant_id: r.get(0)?,
            ts_minute: r.get(1)?,
            sort_key: r.get(2)?,
            kind: Kind::parse(&r.get::<_, String>(3)?),
            links: seen.len() as u32,
            text,
            media,
        };
        let selected = filter.selects(row.participant_id);
        f(&row, selected);
    }
    Ok(())
}
