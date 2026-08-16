# Homework 1: Adaptive Radix Tree Design

## Goal

`Art<V>` implements the sequential map interface for string keys. The implementation stores keys as bytes and appends `0xff` as an end marker. This makes a key and its proper prefix distinct, so `"ab"` and `"abc"` can both be represented without a special terminal-value field on internal nodes.

## Scope Relative to the Paper

This implementation covers the ART subset required by Homework 1, rather than every feature and optimization presented in the ART paper. It implements the adaptive Node4/16/48/256 layouts, pessimistic path compression, and sequential map operations.

The following paper-level features are intentionally outside the homework scope:

- **Node shrinking and compression after deletion**: the assignment explicitly says that an underfull node does not need to shrink. Deletion removes a leaf but leaves its internal ancestors at their existing representation.
- **Concurrent ART synchronization**: this is a sequential data structure. It has no locks, optimistic validation, or concurrent memory-reclamation protocol.
- **Microarchitectural search optimizations**: the paper discusses highly tuned key searches, including architecture-specific techniques. This implementation uses straightforward lookup logic appropriate to the skeleton's node bodies.
- **Full production prefix representation**: compressed fragments are limited to 23 bytes. Longer paths are represented as multiple linked compressed fragments instead of using a separate full-prefix storage mechanism.
- **Database integration and benchmarking**: the implementation is a standalone map and does not include database record identifiers, persistence, workload benchmarking, or memory-layout tuning beyond the supplied node representation.

## Data Structure

Each node has a compressed key fragment in `NodeHeader` and is either:

- a leaf containing `V`; or
- an internal node containing children.

The internal-node representations are selected by fan-out:

| Representation | Capacity | Lookup strategy |
| --- | ---: | --- |
| Node4 | 4 | Linear search over key bytes |
| Node16 | 16 | Linear search over key bytes |
| Node48 | 48 | 256-entry byte-to-slot index table |
| Node256 | 256 | Direct array indexed by byte |

When an internal node reaches capacity, its children are extracted and rebuilt in the next larger representation. The assignment does not require shrinking, so deletions leave an underfull internal node at its current size.

Long compressed paths are split into fragments of at most 23 bytes. `NodeBox` uses pointer tagging to select the concrete node representation while retaining one owning pointer type for the tree.

## Algorithms

### Traversal and lookup

`Art::cursor` walks a compressed fragment byte by byte. It stops when:

1. a byte differs within a compressed fragment;
2. the query has no matching child; or
3. the whole encoded key reaches a leaf.

`Entry::lookup` succeeds only if the entire compressed fragment matched and the encoded key is exhausted. This prevents a prefix from incorrectly matching a longer key.

### Insertion and pessimistic path compression

Insertion distinguishes three cases:

1. **Existing key**: return the existing value and do not evaluate the insertion closure.
2. **Partial compressed-prefix match**: split the current node. The shared bytes become a new parent fragment; the old node drops that prefix; the old and new branches become children of the new parent.
3. **Full node-fragment match, missing child**: create a compressed path for the remaining bytes and attach it as a new child. If the current node is full, rebuild it at the next ART capacity.

This is the paper's pessimistic path-compression strategy: the implementation stores and compares the complete compressed fragment rather than relying on an optimistic prefix guess.

### Deletion

Deletion first confirms that traversal consumed the full encoded key and reached a leaf. A non-root leaf is removed from its parent using the child slot recorded by the cursor. If the root itself is a leaf, it is replaced by an empty internal root. The implementation does not shrink or merge internal nodes after removal, as permitted by the specification.

## Main Challenges and Resolutions

### Prefix keys

A normal byte trie needs a separate marker to distinguish a key from a prefix. Appending the `0xff` end marker means both forms use the same child-edge mechanism. The shared-prefix tests exercise `"ab"`, `"abc"`, and `"abd"` together.

### Splitting an existing compressed path

The difficult insert case is when a key differs in the middle of a node fragment. The implementation copies the matched prefix, shortens the old fragment with `shrink_key`, and builds a two-child parent. This preserves every previously reachable key while adding the new branch.

### Adaptive growth without losing children

A full node cannot be mutated in place to a larger concrete representation. The solution consumes the existing node into `(header, children)`, appends the new child, and constructs a node large enough for the resulting fan-out.

### Ownership and leaf removal

`NodeBox` is manually tagged and owns its allocation. Deletion removes the child exactly once from the parent before calling `into_value`; a null removal is treated as failure rather than being unboxed.

## Validation

Run the focused suite:

```bash
cargo test --test art_test
```

Run all tests:

```bash
cargo test
```

The ART tests cover smoke behavior, long keys, prefix keys, node growth through Node4/16/48/256, randomized comparison against `HashMap`, and a sequential stress test.
