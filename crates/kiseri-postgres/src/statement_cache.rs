//! A bounded cache from SQL text to a prepared statement, one per connection, and the texts a pool
//! prepares instead of a query's own behind a transaction pooler.

use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Keeps at most `capacity` values, dropping the least recently used one to make room. Generic
/// over the value so the eviction order is tested without a server.
///
/// A `Statement` closes itself on the server when its last clone drops, so the cache bounds the
/// statements the session holds. Evicted values are dropped after the lock is released.
pub(crate) struct Cache<V> {
    capacity: usize,
    inner: Mutex<Inner<V>>,
}

struct Inner<V> {
    entries: HashMap<String, (V, u64)>,
    /// Grows with every use; an entry's number says how recently it was used.
    tick: u64,
}

impl<V: Clone> Cache<V> {
    /// A cache for `capacity` values; `0` holds nothing.
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            capacity,
            inner: Mutex::new(Inner {
                entries: HashMap::new(),
                tick: 0,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner<V>> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The value for `sql`, marked as just used.
    pub(crate) fn get(&self, sql: &str) -> Option<V> {
        let mut inner = self.lock();
        inner.tick += 1;
        let tick = inner.tick;
        let (value, used) = inner.entries.get_mut(sql)?;
        *used = tick;
        Some(value.clone())
    }

    /// Stores `value` for `sql`, evicting the least recently used entry when the cache is full.
    pub(crate) fn insert(&self, sql: &str, value: V) {
        if self.capacity == 0 {
            return;
        }
        let evicted = {
            let mut inner = self.lock();
            inner.tick += 1;
            let tick = inner.tick;
            let mut evicted = inner.entries.insert(sql.to_owned(), (value, tick));
            if evicted.is_none() && inner.entries.len() > self.capacity {
                let oldest = inner
                    .entries
                    .iter()
                    .min_by_key(|(_, (_, used))| *used)
                    .map(|(key, _)| key.clone());
                evicted = oldest.and_then(|key| inner.entries.remove(&key));
            }
            evicted
        };
        drop(evicted);
    }

    /// Forgets `sql`.
    pub(crate) fn remove(&self, sql: &str) {
        let removed = self.lock().entries.remove(sql);
        drop(removed);
    }

    /// Forgets everything.
    pub(crate) fn clear(&self) {
        let removed = std::mem::take(&mut self.lock().entries);
        drop(removed);
    }
}

/// The queries of a pool that need another SQL text behind a transaction pooler.
///
/// PgBouncer keeps one server statement per SQL text for all its clients. Once the schema changes
/// what a statement returns, the server refuses that statement, and preparing the same text again
/// only finds it again. A comment at the end makes a text PgBouncer has not seen.
///
/// The number in the comment is random, not counted: another process on the same pooler would count
/// through the same texts, and could have used one before the change.
#[derive(Default)]
pub(crate) struct NewTexts(Mutex<HashMap<String, u64>>);

/// A forgotten query fails and is renewed once more, so the map is cleared when it grows large.
const NEW_TEXTS_LIMIT: usize = 1024;

impl NewTexts {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, u64>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The text to prepare for `sql`, if its own no longer works.
    pub(crate) fn get(&self, sql: &str) -> Option<String> {
        let number = *self.lock().get(sql)?;
        // On a line of its own: `sql` may end in a `--` comment.
        Some(format!("{sql}\n-- {number:016x}"))
    }

    /// Gives `sql` a text no client of the pooler has used.
    pub(crate) fn renew(&self, sql: &str) {
        let number = RandomState::new().build_hasher().finish();
        let mut texts = self.lock();
        if texts.len() >= NEW_TEXTS_LIMIT {
            texts.clear();
        }
        texts.insert(sql.to_owned(), number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(cache: &Cache<u32>) -> Vec<String> {
        let mut keys: Vec<_> = cache.lock().entries.keys().cloned().collect();
        keys.sort();
        keys
    }

    #[test]
    fn the_least_recently_used_entry_goes_first() {
        let cache = Cache::new(2);
        cache.insert("lumos", 1);
        cache.insert("nox", 2);
        assert_eq!(cache.get("lumos"), Some(1));
        cache.insert("accio", 3);
        assert_eq!(keys(&cache), ["accio", "lumos"]);
        assert_eq!(cache.get("nox"), None);
    }

    #[test]
    fn it_never_holds_more_than_its_capacity() {
        let cache = Cache::new(3);
        for n in 0..20 {
            cache.insert(&format!("spell {n}"), n);
            assert!(cache.lock().entries.len() <= 3);
        }
        assert_eq!(keys(&cache), ["spell 17", "spell 18", "spell 19"]);
    }

    #[test]
    fn a_replaced_entry_keeps_the_others() {
        let cache = Cache::new(2);
        cache.insert("lumos", 1);
        cache.insert("nox", 2);
        cache.insert("nox", 3);
        assert_eq!(keys(&cache), ["lumos", "nox"]);
        assert_eq!(cache.get("nox"), Some(3));
    }

    #[test]
    fn capacity_zero_holds_nothing() {
        let cache = Cache::new(0);
        cache.insert("lumos", 1);
        assert_eq!(cache.get("lumos"), None);
    }

    #[test]
    fn remove_and_clear_forget() {
        let cache = Cache::new(4);
        cache.insert("lumos", 1);
        cache.insert("nox", 2);
        cache.remove("lumos");
        assert_eq!(keys(&cache), ["nox"]);
        cache.clear();
        assert!(keys(&cache).is_empty());
    }

    #[test]
    fn a_renewed_text_is_new_each_time_and_keeps_the_query_whole() {
        let texts = NewTexts::default();
        let sql = "select * from wizard -- all of them";
        assert_eq!(texts.get(sql), None);
        texts.renew(sql);
        let first = texts.get(sql).unwrap();
        assert!(first.starts_with(&format!("{sql}\n-- ")), "{first}");
        assert_eq!(texts.get(sql).as_ref(), Some(&first));
        texts.renew(sql);
        assert_ne!(texts.get(sql), Some(first));
        assert_eq!(texts.get("select * from house"), None);
    }

    #[test]
    fn the_renewed_texts_are_bounded() {
        let texts = NewTexts::default();
        for n in 0..=NEW_TEXTS_LIMIT {
            texts.renew(&format!("select {n}"));
        }
        assert!(texts.lock().len() <= NEW_TEXTS_LIMIT);
        assert!(texts.get(&format!("select {NEW_TEXTS_LIMIT}")).is_some());
    }
}
