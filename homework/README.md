# Homework 1: adaptive radix tree (ART)

Implement the data structure described in the following paper: Leis *et. al.* [The Adaptive Radix
Tree: ARTful Indexing for Main-Memory Databases](https://db.in.tum.de/~leis/papers/ART.pdf).  ICDE
2013.

<!-- Leis *et. al.* [The ART of Practical
Synchronization](https://db.in.tum.de/~leis/papers/artsync.pdf).  DaMoN 2016. -->


## Specification

- **Correctness**: your `Art` should behave exactly the same as `HashMap<String, V>`.  See
  `stress()` in `tests/art_test.rs` for more details.

    + More test cases will be added for giving partial credits to partial solutions.

- **Performance**: it doesn’t matter as far as your implementation is "reasonably" fast.

- **No shrinking**: You don’t need to shrink a node even if it’s underfull.

- **Path compression**: implement the "pessimistic" path compression optimization described in the
  paper. Hint: it's already implemented in the skeleton.

- **No cheating**: You should not "cheat", e.g. using `HashMap` or other existing data structures to
  mimic the behavior of `Art`. In particular, don’t change the given `Art` data type.

- **Submission**: You can only edit and submit `art.rs` in the skeleton code. If you feel the other
  parts of the skeleton code should be changed (e.g. adding a dependency in `Cargo.toml`), ask such
  a change in the issue tracker. Submission method is TBA.


# Homework 2: binary search tree with optimistic lock coupling

Implement the concurrent binary search tree described in Bronson *et al.*
[A Practical Concurrent Binary Search Tree](https://stanford-ppl.github.io/website/papers/ppopp207-bronson.pdf).

## Specification

- **Tree type**: implement a plain binary search tree, not an AVL tree or another balanced variant.

- **Correctness**: `Bst<K, V>` must implement `ConcurrentMap<K, V>` correctly under concurrent
  insertions, lookups, and deletions. See `tests/bst_test.rs` and `tests/map_test.rs`.

- **Optimistic lock coupling**: traverse with read guards, validate a parent before advancing to its
  child, and retry a traversal when validation or a lock upgrade fails. Protect value reads in
  `ConcurrentMap::lookup()` with a `WriteGuard`, as required by the assignment.

- **Cursor invariant**: a `Cursor` stores a traversal history from the root to its current node;
  every pointer stored by a cursor is tagged zero. A node detached from `Bst` has at most one
  non-null child, and its pointers are tagged one.

- **Cleanup**: after a deletion, recursively remove empty or single-child internal nodes. Upgrade
  the current node and its parent to write guards, verify that the parent still points to the
  current node with a zero tag, tag the detached node's child pointers with one, then retire it
  with `defer_destroy()`.

- **Cursor operations**:
  - `Cursor::push()` validates the current guard before extending the traversal history and retags
    the entered pointer with zero.
  - `Cursor::pop()` moves to the previous ancestor and acquires a read guard for it.
  - `Cursor::find()` loads a child, compares keys, locks the child, calls `push()`, and retries
    from the root when validation fails.

- **Testing**: run `cargo test --test bst_test`, `cargo test stress`, or `cargo test`. The original
  grading used sequential and concurrent stress tests, including deletion cases; memory errors or
  leaks reduce correctness credit.


# General recommendations

- Read the paper and the skeleton code carefully.  I'll ask questions on those in the exams.

- Read [the Rust book](https://doc.rust-lang.org/book/), especially the ["getting started"
  section](https://doc.rust-lang.org/book/ch01-00-getting-started.html) for learning how to build
  and test the development.

- Use [Visual Studio Code](https://code.visualstudio.com/) of
  [CLion](https://www.jetbrains.com/clion/) for interactive debugging.  The former is free of charge
  for everyone, and The latter is [free of charge for students](https://www.jetbrains.com/student/).
    + [Manual for debugging rust code in
      VSCode](https://www.forrestthewoods.com/blog/how-to-debug-rust-with-visual-studio-code/)
      (using [CodeLLDB](https://marketplace.visualstudio.com/items?itemName=vadimcn.vscode-lldb)
      plugin)
    + [Manual for debugging rust code in
      CLion](https://www.jetbrains.com/help/clion/rust-support.html)

- The following commands will help you in debugging your code:
    + Testing: `cargo test`
    + Stress testing: `cargo test stress`
    + Stress testing with address sanitizer enabled: `RUSTFLAGS="-Z sanitizer=address" cargo
      +nightly test stress --target x86_64-unknown-linux-gnu`
