//! Concurrent binary search tree protected with optimistic lock coupling.

use core::cmp::Ordering;
use core::mem::{self, ManuallyDrop};
use core::sync::atomic::Ordering as AtomicOrdering;

use crossbeam_epoch::{unprotected, Atomic, Guard, Owned, Shared};
use lock::seqlock::ReadGuard;

mod base;

use crate::map::ConcurrentMap;
pub use base::Bst;
use base::{AtomicRW, Cursor, Dir, Node, NodeInner};

impl<'g, K: Ord, V> Cursor<'g, K, V> {
    fn finish_guard(&mut self) {
        unsafe {
            ManuallyDrop::take(&mut self.guard).finish();
        }
    }

    /// Discards the current node and resumes at its parent.
    fn pop(&mut self) -> Result<(), ()> {
        let (parent, dir) = self.ancestors.pop().ok_or(())?;
        self.finish_guard();
        self.current = parent;
        self.dir = dir;
        self.guard = ManuallyDrop::new(unsafe { parent.deref().inner.read_lock() });
        Ok(())
    }

    /// Moves to `current`, retaining the preceding node in the traversal history.
    fn push(
        &mut self,
        current: Shared<'g, Node<K, V>>,
        guard: ReadGuard<'g, NodeInner<K, V>>,
        dir: Dir,
    ) -> Result<(), ()> {
        if !self.guard.validate() {
            self.guard.restart();
            mem::forget(guard);
            return Err(());
        }

        self.ancestors.push((self.current, self.dir));
        self.finish_guard();
        self.current = current.with_tag(0);
        self.guard = ManuallyDrop::new(guard);
        self.dir = dir;
        Ok(())
    }

    fn reset_to_root(&mut self) {
        while !self.is_root() {
            self.pop().unwrap();
        }
    }

    fn find(&mut self, key: &K, guard: &'g Guard) -> Ordering {
        loop {
            let child = self
                .guard
                .child(self.dir)
                .load(AtomicOrdering::Acquire, guard);
            if child.is_null() {
                return match self.dir {
                    Dir::L => Ordering::Less,
                    Dir::R => Ordering::Greater,
                };
            }

            let child = child.with_tag(0);
            let ordering = key.cmp(&unsafe { child.deref() }.key);
            let dir = match ordering {
                Ordering::Less => Dir::L,
                Ordering::Equal => self.dir,
                Ordering::Greater => Dir::R,
            };
            let child_guard = unsafe { child.deref().inner.read_lock() };

            if self.push(child, child_guard, dir).is_err() {
                self.reset_to_root();
                continue;
            }
            if ordering == Ordering::Equal {
                return ordering;
            }
        }
    }

    fn cleanup(&mut self, guard: &Guard) {
        loop {
            if self.is_root() {
                return;
            }

            let current_read = (&*self.guard).clone();
            let current_write = match current_read.upgrade() {
                Ok(write) => write,
                Err(()) => return,
            };

            if current_write.value.is_some() {
                return;
            }

            let left = current_write.left.load(AtomicOrdering::Acquire, guard);
            let right = current_write.right.load(AtomicOrdering::Acquire, guard);
            if !left.is_null() && !right.is_null() {
                return;
            }
            let replacement = if left.is_null() { right } else { left };
            let (parent, dir) = *self.ancestors.last().unwrap();
            let parent_read = unsafe { parent.deref().inner.read_lock() };
            let parent_write = match parent_read.upgrade() {
                Ok(write) => write,
                Err(()) => return,
            };

            let child = parent_write.child(dir).load(AtomicOrdering::Acquire, guard);
            if child.with_tag(0) != self.current {
                return;
            }

            current_write
                .left
                .store(left.with_tag(1), AtomicOrdering::Release);
            current_write
                .right
                .store(right.with_tag(1), AtomicOrdering::Release);
            parent_write
                .child(dir)
                .store(replacement.with_tag(0), AtomicOrdering::Release);
            drop(parent_write);
            drop(current_write);
            unsafe { guard.defer_destroy(self.current) };

            self.pop().unwrap();
        }
    }
}
impl<K: Ord, V> ConcurrentMap<K, V> for Bst<K, V>
where
    K: Clone,
    Option<V>: AtomicRW,
{
    fn insert<'a>(&'a self, key: &'a K, value: V, guard: &'a Guard) -> Result<(), V> {
        let mut value = Some(value);
        loop {
            let mut cursor = self.cursor(guard);
            let ordering = cursor.find(key, guard);
            let write = match (&*cursor.guard).clone().upgrade() {
                Ok(write) => write,
                Err(()) => continue,
            };

            if ordering == Ordering::Equal {
                if write.value.is_some() {
                    return Err(value.take().unwrap());
                }
                unsafe { write.value.atomic_write(value.take()) };
                return Ok(());
            }

            if !write
                .child(cursor.dir)
                .load(AtomicOrdering::Acquire, guard)
                .is_null()
            {
                continue;
            }
            write.child(cursor.dir).store(
                Owned::new(Node {
                    key: key.clone(),
                    inner: lock::seqlock::SeqLock::new(NodeInner {
                        value: value.take(),
                        left: Atomic::null(),
                        right: Atomic::null(),
                    }),
                }),
                AtomicOrdering::Release,
            );
            return Ok(());
        }
    }

    fn delete(&self, key: &K, guard: &Guard) -> Result<V, ()> {
        loop {
            let mut cursor = self.cursor(guard);
            if cursor.find(key, guard) != Ordering::Equal {
                return Err(());
            }
            let write = match (&*cursor.guard).clone().upgrade() {
                Ok(write) => write,
                Err(()) => continue,
            };
            let value = unsafe { write.value.atomic_swap(None) };
            drop(write);
            match value {
                Some(value) => {
                    cursor.guard.restart();
                    cursor.cleanup(guard);
                    return Ok(value);
                }
                None => return Err(()),
            }
        }
    }

    fn lookup<'a, F, R>(&'a self, key: &'a K, guard: &'a Guard, f: F) -> R
    where
        F: FnOnce(Option<&V>) -> R,
    {
        loop {
            let mut cursor = self.cursor(guard);
            if cursor.find(key, guard) != Ordering::Equal {
                return f(None);
            }
            let write = match (&*cursor.guard).clone().upgrade() {
                Ok(write) => write,
                Err(()) => continue,
            };
            return f(write.value.as_ref());
        }
    }
}

impl<K: Ord, V> Drop for Bst<K, V> {
    fn drop(&mut self) {
        unsafe fn destroy<K: Ord, V>(node: Shared<'_, Node<K, V>>) {
            if node.is_null() {
                return;
            }
            let mut node = node.into_owned();
            let inner = node.inner.get_mut();
            destroy(inner.left.load(AtomicOrdering::Relaxed, unprotected()));
            destroy(inner.right.load(AtomicOrdering::Relaxed, unprotected()));
            drop(node);
        }

        unsafe {
            destroy(self.root.load(AtomicOrdering::Relaxed, unprotected()));
        }
    }
}
