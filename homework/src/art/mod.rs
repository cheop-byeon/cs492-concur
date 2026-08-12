use core::iter::Peekable;
use core::ptr;

mod node;

use crate::map::*;
use node::*;

/// Adaptive radix tree.
///
/// IMPORTANT: you should not change this type.
#[derive(Debug)]
pub struct Art<V> {
    root: NodeBox<V>,
}

#[derive(Debug)]
struct Cursor<'a, V> {
    parent: Option<&'a mut NodeBox<V>>,
    child: &'a mut NodeBox<V>,
    index: u8,
    length: u8,
}

/// Entry API for Art.
///
/// See https://doc.rust-lang.org/std/collections/hash_map/enum.Entry.html for more details of the
/// entry API.
#[derive(Debug)]
pub struct Entry<'a, V, I: Iterator<Item = u8> + DoubleEndedIterator> {
    cursor: Cursor<'a, V>,
    key: Peekable<I>,
}

impl<'a, V, I: 'a + Iterator<Item = u8> + DoubleEndedIterator> Entry<'a, V, I> {
    /// Inserts the generated value if the entry is vacant.
    ///
    /// This follows the paper’s pessimistic path-compression strategy: when the current node’s
    /// compressed key partially matches the remaining search key, the compressed prefix is split into
    /// a new parent node and the old path is retained as the sibling child.
    ///
    /// Returns `Ok(v)` if inserted, where `v` is a mutable reference to the inserted value;
    /// `Err((v, f))` if not inserted, where `v` is a mutable reference to the existing value and
    /// `f` is the given value generator.
    #[inline]
    pub fn or_insert_with<F>(mut self, f: F) -> Result<&'a mut V, (&'a mut V, F)>
    where
        F: FnOnce() -> V,
    {
        let child_ptr: *mut NodeBox<V> = self.cursor.child;

        if self.key.peek().is_none() {
            let existing = unsafe {
                let (header, body) = (*child_ptr).deref_mut().unwrap();
                assert_eq!(self.cursor.length, header.length());
                body.right().map(|v| v as *mut V)
            };
            if let Some(v) = existing {
                return Err((unsafe { &mut *v }, f));
            }
        }

        let header_len = unsafe {
            let (header, _) = (*child_ptr).deref().unwrap();
            header.length() as usize
        };

        if (self.cursor.length as usize) < header_len {
            let prefix = unsafe {
                let (header, _) = (*child_ptr).deref().unwrap();
                header.key()[..usize::from(self.cursor.length)].to_vec()
            };
            let new_key = *self.key.peek().unwrap();
            let (new_child, result) = NodeBox::new_path(self.key.by_ref(), f);

            let mut old_child = unsafe { ptr::read(child_ptr) };
            {
                let (header, _) = old_child.deref_mut().unwrap();
                header.shrink_key(self.cursor.length);
            }
            let old_key = old_child.deref().unwrap().0.key()[0];

            let parent_header = NodeHeader::new(&prefix).unwrap();
            let parent = NodeBox::newi(
                parent_header,
                vec![(old_key, old_child), (new_key, new_child)],
                0,
            );
            unsafe {
                ptr::write(child_ptr, parent);
            }
            return unsafe { Ok(&mut *(result as *mut V)) };
        }

        let key = *self.key.peek().unwrap();
        let (new_child, result) = NodeBox::new_path(self.key.by_ref(), f);

        let update = unsafe {
            let (_, body) = (*child_ptr).deref_mut().unwrap();
            let base = body.left().unwrap();
            base.update(key, new_child)
        };

        if let Err(new_child) = update {
            let node = unsafe { ptr::read(child_ptr) };
            let (header, mut children): (NodeHeader, Vec<(u8, NodeBox<V>)>) = node.into();
            let min_size = children.len();
            children.push((key, new_child));
            unsafe {
                ptr::write(child_ptr, NodeBox::newi(header, children, min_size));
            }
        }

        unsafe { Ok(&mut *(result as *mut V)) }
    }

    /// Inserts the given value if the entry is vacant.
    ///
    /// Returns `Ok(v)` if inserted, where `v` is a mutable reference to the inserted value;
    /// `Err((v, f))` if not inserted, where `v` is a mutable reference to the existing value and
    /// `f` is the given value generator.
    pub fn or_insert(self, default: V) -> Result<&'a mut V, (&'a mut V, V)> {
        self.or_insert_with(|| default).map_err(|(v, f)| (v, f()))
    }

    /// Provides in-place mutable access to an occupied entry before any potential inserts into the
    /// map.
    pub fn and_modify<F>(mut self, f: F) -> Self
    where
        F: FnOnce(&mut V),
    {
        if let Some(v) = self.lookup() {
            f(v);
        }

        self
    }

    /// Deletes the value at the entry.
    ///
    /// Returns `Ok(v)` if the entry contains a value, `v`; `Err(())` if the entry does not contain
    /// a value.
    pub fn delete(mut self) -> Result<V, ()> {
        if self.key.peek().is_some() {
            return Err(());
        }

        let child_ptr: *mut NodeBox<V> = self.cursor.child;
        unsafe {
            let (header, body) = (*child_ptr).deref().unwrap();
            assert_eq!(self.cursor.length, header.length());
            if body.right().is_some() {
                if self.cursor.parent.is_none() {
                    let node = ptr::read(child_ptr);
                    let value = node.into_value();
                    ptr::write(child_ptr, NodeBox::newi(NodeHeader::default(), vec![], 256));
                    return Ok(value);
                }

                let parent = self.cursor.parent.unwrap();
                let (_, body) = parent.deref_mut().unwrap();
                let base = body.left().unwrap();
                let removed = base.delete(self.cursor.index)?;
                if removed.is_null() {
                    return Err(());
                }
                return Ok(removed.into_value());
            }
        }

        Err(())
    }

    /// Lookups the entry's value.
    pub fn lookup(&mut self) -> Option<&mut V> {
        if self.key.peek().is_some() {
            return None;
        }

        let (header, body) = self.cursor.child.deref_mut().unwrap();
        assert_eq!(self.cursor.length, header.length());
        body.right()
    }
}

impl<V> Default for Art<V> {
    fn default() -> Self {
        Self {
            root: NodeBox::newi(NodeHeader::default(), vec![], 256),
        }
    }
}

impl<V> Art<V> {
    /// Encodes a given string into an array of `u8`. Appending a sentinel value (0xff) to make sure
    /// a string is not a prefix of another.
    fn encode_key<'a>(key: &'a str) -> impl 'a + Iterator<Item = u8> + DoubleEndedIterator {
        key.bytes().chain(vec![KEY_ENDMARK].into_iter())
    }

    /// Creates an adaptive radix tree.
    pub fn new() -> Self {
        Self::default()
    }

    fn cursor<'a, I>(&'a mut self, key: &mut Peekable<I>) -> Cursor<'a, V>
    where
        I: 'a + Iterator<Item = u8>,
    {
        let mut parent: Option<*mut NodeBox<V>> = None;
        let mut child: *mut NodeBox<V> = &mut self.root;
        let mut index = 0;

        loop {
            let (header, body) = unsafe { (*child).deref_mut().unwrap() };
            let mut length = 0;

            for k in header.key() {
                if key.peek().copied() != Some(*k) {
                    return Cursor {
                        parent: parent.map(|p| unsafe { &mut *p }),
                        child: unsafe { &mut *child },
                        index,
                        length,
                    };
                }

                key.next();
                length += 1;
            }

            let next = key.peek().copied();
            let base = body.left();
            if let (Some(k), Some(base)) = (next, base) {
                if let Some((i, c)) = base.lookup_mut(k) {
                    parent = Some(child);
                    child = c;
                    index = i;
                    continue;
                }
            }

            return Cursor {
                parent: parent.map(|p| unsafe { &mut *p }),
                child: unsafe { &mut *child },
                index,
                length,
            };
        }
    }

    /// Creates an entry.
    pub fn entry<'a, I>(&'a mut self, key: I) -> Entry<'a, V, I>
    where
        I: 'a + Iterator<Item = u8> + DoubleEndedIterator,
    {
        let mut key = key.peekable();
        let cursor = self.cursor(&mut key);
        Entry { cursor, key }
    }
}

impl<V> SequentialMap<str, V> for Art<V> {
    fn insert<'a>(&'a mut self, key: &'a str, value: V) -> Result<&'a mut V, (&'a mut V, V)> {
        let key = Self::encode_key(key);
        self.entry(key).or_insert(value)
    }

    fn delete(&mut self, key: &str) -> Result<V, ()> {
        let key = Self::encode_key(key);
        self.entry(key).delete()
    }

    fn lookup<'a>(&'a self, key: &'a str) -> Option<&'a V> {
        let key = Self::encode_key(key);
        unsafe {
            (*(self as *const _ as *mut Self))
                .entry(key)
                .lookup()
                .map(|v| &*(v as *const V))
        }
    }
}
