---
title: "a11y-perception"
description: "Snapshot, reading order and the difference between two snapshots. Computes, does not collect."
order: 13
---

What of a page is **perceivable**: a snapshot, its reading order and
the difference between two snapshots. The package computes, it does not collect.

## Status

On [crates.io](https://crates.io/crates/a11y-perception), used by auditmysite and Relief.
Extracted from auditmysite
(`accessibility/{tree,diff,snapshot}.rs`, `screen_reader/{linearizer,types}.rs`)
after the rework that was measured on 133 pages with 692 journey instances.
27 tests came along and run without a browser.

The **announcement structure** (`announce`) is the part of the screen reader output that is
the same in every host. The renderer from
auditmysite's `announcer.rs` could not be separated from it, because it handled structure and
words in one go: which parts an announcement has, in which
order, and which state adds nothing — and right next to it, what that is called
in German. The first half is the same everywhere and now lives here;
the second stays with the host, which brings its own localization.

## Structure

```mermaid
flowchart LR
  host["Host: CDP, collector, parser\n(not in this package)"] --> tree["AXTree · AXNode"]
  host --> focus["FocusSnapshot"]
  tree & focus --> snap["AXSnapshot\nlabel · URL · title · time"]
  snap --> lin["linearize()"]
  lin --> ri["ReadingItem sequence"]
  lin --> ign["IgnoredReadingNode\nwith reason"]
  ri --> ann["announce()"]
  ann --> parts["Announcement\nname · role · states"]
  parts -.-> words["Words: host's localization\n(not in this package)"]
  snap -- before --> diff["AXTreeDiff"]
  snap2["AXSnapshot after"] --> diff
  diff --> fm["focus movement"]
  diff --> add["became perceivable / disappeared"]
  diff --> chg["changed properties per node"]
  diff --> unk["unclear identity\n(missing backend ID, frame, navigation)"]
```

## Public surface

| Entry | Purpose |
|---|---|
| `AXTree`, `AXNode`, `AXValue`, `AXProperty` | the tree and its nodes; `node_by_backend_id`, `is_within` for containment |
| `AXSnapshot`, `FocusSnapshot`, `FocusIndicatorStatus`, `Rect` | one captured point in time including focus position |
| `AXTreeDiff` | the difference between two snapshots |
| `linearize`, `ReadingItem`, `IgnoredReadingNode` | the projection into reading order, with what it skips |
| `reading_landmarks`, `Landmark` | the nearest landmark above each reading item, keyed by its node id; items outside every landmark have no entry, a landmark belongs to the one around it, `form` and `region` count only with a name |
| `announce`, `Announcement`, `AnnouncedRole`, `AnnouncedState` | what the announcement of a reading unit consists of — named parts, not a string |

## Dependencies

Downward: only `serde`. Upward: auditmysite, Relief.
Deliberately **not** `a11y-report`: this package produces no findings.

## Mutations

`tests/mutations/{tree,diff,linearizer,announcement}.toml` list targeted mutations of the
tree queries and node predicates, the diff (identity key, perceivable added/removed,
tracked properties, sort order, `is_empty`), the reading-order projection (depth, layout
roles, state forms) and the announcement structure (role and state mapping, focusable
rule); the crate's unit tests must kill each. There is no corpus, so entries name their
test in `killed_by = "lib:<filter>"` and `xtask/mutate.py crates/a11y-perception` runs it.
Not part of CI; run it before changing any of these boundaries.

## Limits

Three things the measurement taught, which apply here as rules:

1. **"Added" means became perceivable.** Chrome does not remove a hidden
   node — it stays with the same backend ID as `ignored`
   with reason `notRendered`. Defined by presence, the diff missed the
   most common way of opening up content.
2. **Identity via the backend ID, not via position.** Comparing positions
   across two arrays was one of the three reasons why 44% of the high findings
   of a JavaScript probe were wrong.
3. **Unclear identity is reported, not guessed.** Missing backend ID,
   node replacement, frame change, navigation.

And the limit of the method itself: the diff does not prove an announcement. Transient
changes between two snapshots need an event trace from a host — in the
originating project that is `interaction::live_regions`, and that is collection, so
not here.
