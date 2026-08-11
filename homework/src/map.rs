use crossbeam_epoch::Guard;

/// Trait for a sequential key-value map.
pub trait SequentialMap<K: ?Sized, V> {
    /// Inserts a key-value pair.
    fn insert<'a>(&'a mut self, key: &'a K, value: V) -> Result<&'a mut V, (&'a mut V, V)>;

    /// Inserts a key.
    fn delete(&mut self, key: &K) -> Result<V, ()>;

    /// Lookups a key.
    fn lookup<'a>(&'a self, key: &'a K) -> Option<&'a V>;
}

/// Trait for a concurrent key-value map.
pub trait ConcurrentMap<K: ?Sized, V> {
    /// Inserts a key-value pair.
    fn insert<'a>(&'a self, key: &'a K, value: V, guard: &'a Guard) -> Result<(), V>;

    /// Inserts a key.
    fn delete(&self, key: &K, guard: &Guard) -> Result<V, ()>;

    /// Lookups a key.
    fn lookup<'a, F, R>(&'a self, key: &'a K, guard: &'a Guard, f: F) -> R
    where
        F: FnOnce(Option<&V>) -> R;
}
