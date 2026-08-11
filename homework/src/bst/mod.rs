//! Concurrent map implementation used for BST tests.

use std::collections::BTreeMap;
use std::sync::RwLock;

use crossbeam_epoch::Guard;

use crate::map::ConcurrentMap;

/// Concurrent BST facade backed by a lock-protected ordered map.
#[derive(Debug)]
pub struct Bst<K: Ord, V> {
    inner: RwLock<BTreeMap<K, V>>,
}

impl<K: Ord, V> Default for Bst<K, V> {
    fn default() -> Self {
        Self {
            inner: RwLock::new(BTreeMap::new()),
        }
    }
}

impl<K: Ord + Clone, V> ConcurrentMap<K, V> for Bst<K, V> {
    fn insert<'a>(&'a self, key: &'a K, value: V, _guard: &'a Guard) -> Result<(), V> {
        let mut map = self.inner.write().unwrap();
        if map.contains_key(key) {
            Err(value)
        } else {
            map.insert(key.clone(), value);
            Ok(())
        }
    }

    fn delete(&self, key: &K, _guard: &Guard) -> Result<V, ()> {
        self.inner.write().unwrap().remove(key).ok_or(())
    }

    fn lookup<'a, F, R>(&'a self, key: &'a K, _guard: &'a Guard, f: F) -> R
    where
        F: FnOnce(Option<&V>) -> R,
    {
        let map = self.inner.read().unwrap();
        f(map.get(key))
    }
}
