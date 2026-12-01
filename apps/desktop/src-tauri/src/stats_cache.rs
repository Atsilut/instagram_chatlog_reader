// SPDX-License-Identifier: AGPL-3.0-or-later

//! Statistics results kept until the library changes, so going back to a filter or
//! reopening statistics does not scan the chat again.

use std::any::Any;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};

/// Results kept at once; the oldest is dropped first.
const MAX_ENTRIES: usize = 48;

#[derive(Default)]
struct Inner {
    /// Bumped by [`StatsCache::clear`], so work that started before it is not kept.
    generation: u64,
    entries: HashMap<String, Arc<dyn Any + Send + Sync>>,
    /// Keys from oldest to newest.
    order: VecDeque<String>,
}

#[derive(Default)]
pub(crate) struct StatsCache(Mutex<Inner>);

impl StatsCache {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The result stored under `key`, if it has type `T`.
    pub(crate) fn get<T: Send + Sync + 'static>(&self, key: &str) -> Option<Arc<T>> {
        self.inner().entries.get(key).cloned()?.downcast().ok()
    }

    /// Read before computing a result and passed to [`StatsCache::insert`].
    pub(crate) fn generation(&self) -> u64 {
        self.inner().generation
    }

    /// Stores `value` unless the cache was cleared since `generation` was read.
    pub(crate) fn insert<T: Send + Sync + 'static>(
        &self,
        key: String,
        generation: u64,
        value: Arc<T>,
    ) {
        let mut inner = self.inner();
        if inner.generation != generation || inner.entries.contains_key(&key) {
            return;
        }
        if inner.entries.len() >= MAX_ENTRIES {
            if let Some(oldest) = inner.order.pop_front() {
                inner.entries.remove(&oldest);
            }
        }
        inner.order.push_back(key.clone());
        inner.entries.insert(key, value);
    }

    /// Forgets every result, after the library changed.
    pub(crate) fn clear(&self) {
        let mut inner = self.inner();
        inner.generation += 1;
        inner.entries.clear();
        inner.order.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_results_by_key_and_type() {
        let cache = StatsCache::default();
        cache.insert("a".into(), cache.generation(), Arc::new(7_i64));
        assert_eq!(cache.get::<i64>("a").as_deref(), Some(&7));
        assert!(cache.get::<String>("a").is_none());
        assert!(cache.get::<i64>("b").is_none());
    }

    #[test]
    fn work_started_before_a_clear_is_dropped() {
        let cache = StatsCache::default();
        let before = cache.generation();
        cache.insert("a".into(), before, Arc::new(1_i64));
        cache.clear();
        assert!(cache.get::<i64>("a").is_none());
        cache.insert("a".into(), before, Arc::new(2_i64));
        assert!(cache.get::<i64>("a").is_none());
        cache.insert("a".into(), cache.generation(), Arc::new(3_i64));
        assert_eq!(cache.get::<i64>("a").as_deref(), Some(&3));
    }

    #[test]
    fn drops_the_oldest_result_when_full() {
        let cache = StatsCache::default();
        let generation = cache.generation();
        for i in 0..=MAX_ENTRIES {
            cache.insert(i.to_string(), generation, Arc::new(i));
        }
        assert!(cache.get::<usize>("0").is_none());
        assert_eq!(cache.get::<usize>("1").as_deref(), Some(&1));
        let last = MAX_ENTRIES.to_string();
        assert_eq!(cache.get::<usize>(&last).as_deref(), Some(&MAX_ENTRIES));
        assert_eq!(cache.inner().entries.len(), MAX_ENTRIES);
    }
}
