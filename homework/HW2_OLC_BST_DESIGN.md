# Homework 2: Optimistic Lock-Coupled BST Design

## Goal

`Bst<K, V>` implements `ConcurrentMap<K, V>` as a plain, unbalanced binary search tree. It uses optimistic lock coupling (OLC): readers traverse using sequence-lock read guards, validate before advancing, and retry when a concurrent writer invalidates the observed path.

The implementation intentionally uses the provided node-based skeleton and `crossbeam_epoch` reclamation rather than a global `RwLock` or a standard-library ordered map.

## Data Structure and Invariants

Each `Node` contains:

- an immutable search key;
- a sequence-locked `NodeInner`;
- an optional value, where `None` marks a logically deleted node;
- atomic left and right child pointers.

A `Cursor` keeps the current node, its read guard, the next search direction, and a stack of ancestors. The important invariants are:

1. Cursor pointers are normalized to tag zero.
2. A detached node has at most one non-null child.
3. Detached nodes have child pointers tagged one before retirement.
4. A read guard is validated before its node is used as the stable predecessor of the next cursor position.

The local `lock` crate provides the required sequence lock. A read guard records a sequence number; writers change that number while holding the lock. `ReadGuard::upgrade` succeeds only when no writer changed the sequence after the read began.

## Algorithms

### Cursor traversal

`Cursor::find` starts at the empty root sentinel and repeatedly:

1. loads the next child pointer;
2. returns the missing-child direction when the pointer is null;
3. compares the requested key with the child key;
4. acquires a read guard for the child;
5. validates the current guard while pushing the child onto the cursor history.

If validation fails, traversal returns to the root and retries. This prevents a cursor from continuing below a parent that changed concurrently.

### Insert

Insertion finds either an equal key or the null child position where it belongs, then upgrades the current read guard:

- If an equal node already has a value, insertion returns the input value as a duplicate.
- If an equal node is logically deleted, insertion restores its value.
- If the selected child is still null, insertion stores a newly allocated node with release ordering.
- Any failed upgrade or changed child pointer causes a retry from the root.

### Lookup

Lookup traverses exactly as insertion does. After finding an equal key, it upgrades the node guard before exposing `Option<&V>` to the callback. This strong protection prevents a concurrent deletion from invalidating the value while the callback observes it.

### Delete and recursive cleanup

Deletion upgrades the matching node and atomically changes its value from `Some(V)` to `None`. The value is then logically removed. `Cursor::cleanup` recursively removes now-unnecessary nodes:

1. stop at the root, a node that still contains a value, or a node with two children;
2. upgrade the empty current node and its parent;
3. confirm that the parent still points to the current node;
4. choose the one existing child, if any, as the replacement;
5. tag the removed node's child pointers with one;
6. replace the parent edge with the child and retire the old node with `Guard::defer_destroy`;
7. move to the parent and repeat.

Epoch reclamation delays destruction until no pinned thread can still hold a pointer to the detached node.

### Drop

When the map has exclusive ownership, `Drop` recursively converts each remaining shared node pointer into an owned allocation and releases the complete tree.

## Main Challenges and Resolutions

### Stale traversal state

A child may be replaced after it is loaded but before the cursor advances. The `push` operation validates the current read guard immediately before committing the traversal history. On failure it restarts the guard, discards the speculative child guard, and restarts the search.

### Safe deletion with concurrent readers

Physical destruction immediately after unlinking a node would create use-after-free races. The implementation unlinks first, tags the retired node's child pointers, and calls `defer_destroy` through the caller's pinned epoch guard.

### Delete without breaking search paths

A node with two children cannot be removed without a more complex replacement algorithm. The implementation retains it as a value-less routing node and only contracts nodes that have zero or one child. Cleanup repeats upward so a chain of empty single-child nodes does not accumulate.

### Guard ownership

The sequence-lock read guard has an explicit `finish` operation. The cursor holds it in `ManuallyDrop` and consumes it before changing nodes, avoiding an accidental guard drop while preserving the guard's validation protocol.

## Validation

Run the focused BST tests:

```bash
cargo test --test bst_test
```

Run the full workspace suite:

```bash
cargo test
```

The BST suite includes smoke behavior, a sequential randomized map stress test, and a 16-thread concurrent stress test performing randomized lookup, insertion, and deletion operations.
