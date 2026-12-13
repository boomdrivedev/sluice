# Design

## Context

The claims this change rests on:

- `each-tool-is-licensed-mit-or-apache-2-0@8a2fd4e35b19`: the two
  license files, each manifest's `MIT OR Apache-2.0`, the README's
  license section.
- `each-tools-copyright-line-names-madswan-llc@f5f6a713e4c7`: the line
  `Copyright (c) <year> MadSwan LLC` in `LICENSE-MIT`, with the year of
  the repository's first commit, 2026-10-08's `470e7b453`.
- `a-contribution-comes-in-with-a-dco-sign-off@5e27eb48c1c2`:
  `CONTRIBUTING.md`.
- `a-tools-dependencies-leave-its-license-free@76620f367e51` and
  `the-gates-use-cargo-deny-ast-grep-and-gitleaks@d190027a7162`: the
  gate reads each dependency's license with cargo-deny.
- `one-task-per-check@1c550fb50c1d`,
  `tools-at-their-pinned-versions@274efe1244ff` and
  `each-tracked-file-has-a-formatter@7bd720a7a6c1`: where the check
  runs, which cargo-deny it runs, and the license files' place in
  treefmt.

The gate of every branch requires `#check-static` alone
(`.config/sluice.toml`, the user's word of 2026-12-03).

## Goals / Non-Goals

**Goals:**

- The tree and every manifest say MIT OR Apache-2.0, and the copyright
  line names MadSwan LLC.
- Each branch's gate fails a crate of sluice's build that has no license,
  or only a license that would bind sluice's.

**Non-Goals:**

- The licenses of the site's packages and of the flake's inputs
  (proposal.md, Out of scope).

## Decisions

### D1. A task of its own, `root:licenses`

`root:lint` runs clippy over the workspace. A second command in it would
make one task of two checks, which `one-task-per-check` forbids. So the
license check is a root task of its own, `root:licenses`, as in
boomdrive, headwater, millpond and rollway. It reads the root's
`Cargo.toml`, `Cargo.lock` and `deny.toml` and each crate's manifest,
and those are its inputs, so a candidate that changes one runs it. It
builds nothing, so `check-static` holds it, and it is tagged
`check-fast` too, as every check-static task is.

Not taken: flume's `root:lint`, which flume chose because its root
`lint` ran nothing and its `root:layers` lets only a task named `format`,
`lint`, `typecheck` or `schema-generated` carry `check-static`. sluice
has no such rule, and its root `lint` is clippy.

### D2. cargo reads the crates the lock names, from the host's cache

`root:licenses` runs `cargo deny --locked --workspace check licenses`, as
boomdrive's, headwater's and rollway's do. `--locked` keeps it from
writing `Cargo.lock`. It reads the manifest of each crate the lock names
for every target, Windows' crates among them, which no build on the host
takes. Where the host's cargo cache lacks one, cargo fetches it, as each
other cargo task does. The gate's sandbox reaches only localhost, so on
a cold cache the task fails naming the crate; `cargo fetch` outside the
sandbox fills it.

### D3. The list is boom's, with CC0-1.0

boom's list passes every crate of sluice's graph but two. `notify` 8.2.2,
which `notify-debouncer-full` takes, is under CC0-1.0, a dedication to
the public domain that asks nothing of a binary that links it. flume's
list adds CC0-1.0 for the same crate, and sluice's does too.
`unused-allowed-license = "allow"` stays, as in boom's: the list is the
family's, and sluice's graph need not hold each license on it.

### D4. MPL-2.0 for `uluru` alone

The other crate is `uluru` 3.1.0, which `gix-pack` takes for the pack
cache that gix's `max-performance-safe` feature turns on. Its only
license is MPL-2.0. MPL-2.0 is a copyleft on each of its own files: a
larger work that holds them carries its own license (its section 3.3),
and a binary's recipients are told where those files' source is (section
3.2). It binds no file it does not cover, so it leaves sluice free to be
MIT OR Apache-2.0, and the invariant lets it through. `deny.toml` allows
it for `uluru` by name, in `[[licenses.exceptions]]`, so a second crate
under MPL-2.0 fails the gate until a change names it. headwater makes
the same choice for `version-ranges` (its record 0009).

Not taken: MPL-2.0 on the list for every crate, which lets each later
MPL-2.0 crate in unseen; and gix without its static pack cache, which
changes how sluice reads packs, for a license that does not bind sluice.

The choice is proposed to Boom as
`sluices-license-check-allows-mpl-2-0-only-for-a-crate-it-names@a35f8d7d8fab`.

### D5. LiveStore's crates are clarified as boom clarifies them

At the revision `Cargo.lock` names, the crates of
`afterthought/livestore-contrib` name no license in their manifests, and
the repository's `LICENSE` is Apache-2.0. `deny.toml` clarifies each to
Apache-2.0 by that file, with its hash, as boom's and flume's do.

### D6. The cases prove the list against crates off it

Each scenario of `dependency-licenses` is one a task proves.
`root:licenses-cases` (`check-licenses-cases.sh`, flume's) runs
cargo-deny, with the tree's `deny.toml`, over scratch workspaces whose
crate takes a path crate: under MIT, under MIT OR GPL-3.0, under
GPL-3.0, with no license, under MPL-2.0 by a name other than `uluru`,
under LGPL-2.1 by a feature alone, and under AGPL-3.0 for another
platform alone. It takes no crate from a registry, so it needs no
network.

## Risks / Trade-offs

- A dependency that a new version adds under a license off the list
  fails the gate of the change that takes it in. That is the check's
  point: the change adds the license to the list with its reason, or
  drops the crate.
- A clarification holds while LiveStore's `LICENSE` is there:
  cargo-deny 0.20.2 compares no hash.
