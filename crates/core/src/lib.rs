use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

pub const SOCKET_PATH: &str = "/tmp/sellect.sock";

#[derive(Debug, Serialize, Deserialize)]
pub enum IpcRequest {
    Ping,
    Lookup(LookupRequest),
    ShowLast,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LookupRequest {
    pub text: Option<String>,
}
#[derive(Debug, Serialize, Deserialize)]
pub enum IpcResponse {
    Pong,
    LookupResult(LookupResult),
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookupResult {
    pub original: String,
    pub translation_pt: String,
    pub definition_en: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryKind {
    Word,
    Phrase,
}

pub fn classify(text: &str) -> QueryKind {
    if text.split_whitespace().count() > 1 {
        QueryKind::Phrase
    } else {
        QueryKind::Word
    }
}

/// Number of lookups kept in memory by the daemon.
pub const CACHE_CAPACITY: usize = 128;

/// LRU cache of past lookups, so repeated words skip the `trans` round-trip.
#[derive(Debug)]
pub struct LookupCache {
    capacity: usize,
    /// Least recently used first, most recently used last.
    order: VecDeque<String>,
    entries: HashMap<String, LookupResult>,
}

impl LookupCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            order: VecDeque::new(),
            entries: HashMap::new(),
        }
    }

    pub fn get(&mut self, text: &str) -> Option<LookupResult> {
        let res = self.entries.get(text)?.clone();
        self.touch(text);
        Some(res)
    }

    pub fn insert(&mut self, text: &str, res: LookupResult) {
        if self.capacity == 0 {
            return;
        }

        if self.entries.insert(text.to_string(), res).is_some() {
            self.touch(text);
            return;
        }

        self.order.push_back(text.to_string());

        while self.order.len() > self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Move an existing key to the most-recently-used end.
    fn touch(&mut self, text: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == text) {
            let key = self.order.remove(pos).expect("position is in bounds");
            self.order.push_back(key);
        }
    }
}

impl Default for LookupCache {
    fn default() -> Self {
        Self::new(CACHE_CAPACITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(word: &str) -> LookupResult {
        LookupResult {
            original: word.to_string(),
            translation_pt: format!("{word}-pt"),
            definition_en: None,
        }
    }

    #[test]
    fn classifies_single_word_and_phrase() {
        assert_eq!(classify("book"), QueryKind::Word);
        assert_eq!(classify("  book  "), QueryKind::Word);
        assert_eq!(classify("open book"), QueryKind::Phrase);
    }

    #[test]
    fn returns_cached_lookup() {
        let mut cache = LookupCache::new(4);
        cache.insert("book", result("book"));

        assert_eq!(cache.get("book").unwrap().translation_pt, "book-pt");
        assert!(cache.get("shelf").is_none());
    }

    #[test]
    fn evicts_least_recently_used() {
        let mut cache = LookupCache::new(2);
        cache.insert("a", result("a"));
        cache.insert("b", result("b"));

        // "a" becomes the most recently used, so "b" is evicted next.
        assert!(cache.get("a").is_some());
        cache.insert("c", result("c"));

        assert_eq!(cache.len(), 2);
        assert!(cache.get("a").is_some());
        assert!(cache.get("c").is_some());
        assert!(cache.get("b").is_none());
    }

    #[test]
    fn overwriting_a_key_does_not_grow_the_cache() {
        let mut cache = LookupCache::new(2);
        cache.insert("a", result("a"));
        cache.insert("a", result("a2"));

        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get("a").unwrap().translation_pt, "a2-pt");
    }

    #[test]
    fn zero_capacity_caches_nothing() {
        let mut cache = LookupCache::new(0);
        cache.insert("a", result("a"));

        assert!(cache.is_empty());
        assert!(cache.get("a").is_none());
    }
}
