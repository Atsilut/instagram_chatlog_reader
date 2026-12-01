// SPDX-License-Identifier: AGPL-3.0-or-later

//! Word lists for text statistics, one word per line; `#` starts a comment.

use std::collections::HashSet;
use std::sync::OnceLock;

const KO_KEEP: &str = include_str!("ko_keep.txt");

/// Non-empty lines of a list, without comments.
fn lines(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
}

/// Korean words the tokenizer must not strip a particle from.
pub(crate) fn ko_keep() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| lines(KO_KEEP).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_skip_comments_and_blank_lines() {
        let list: Vec<&str> = lines("# head\n\na  # note\n b\n").collect();
        assert_eq!(list, vec!["a", "b"]);
        assert!(ko_keep().contains("고양이"));
    }
}
