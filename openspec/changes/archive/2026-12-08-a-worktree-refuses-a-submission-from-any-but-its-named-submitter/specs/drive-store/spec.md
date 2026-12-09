# Spec Delta

## ADDED Requirements

### Requirement: Version 5 of the store's schema holds a claim and its release

The folder `schema/v5/` SHALL hold `v5.WorktreeClaimed` and
`v5.WorktreeReleased`, each naming the permission `sluice.claim`, each
closed. Every earlier version SHALL keep every file of its folder as it
is.

#### Scenario: weir reads the five versions

- **WHEN** `weir schema gen schema --rust <folder>` runs at the root of sluice's repository, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions 1 to 4 as before, and it holds `v5.WorktreeClaimed` and `v5.WorktreeReleased`

#### Scenario: Each claim event's examples read as its schema gives them

- **WHEN** a test reads each example that a file of `schema/v5/` gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: A claim's fields

- **WHEN** the files of `schema/v5/` are read
- **THEN** `v5.WorktreeClaimed` requires `worktree`, `branch`, `socket` and `claimed_at`, and `v5.WorktreeReleased` requires `worktree`, `socket`, `why` and `released_at`, where `why` is `released` or `removed`

### Requirement: The store keeps each worktree's claim

The store of the drive `local` SHALL keep one row for each worktree a
claim named: its branch, its socket and its claim's time, and, once the
claim ends, its end's time and why. A new claim of the worktree SHALL
replace the row. A release SHALL end only a claim for the socket it
names.

#### Scenario: Claimed and released

- **WHEN** the store holds a claim of `W` for `S`, then a release of `W` for `S`
- **THEN** the row of `W` names `S`, its branch and its claim's time, and holds the release's time and `released`

#### Scenario: A release for another socket

- **WHEN** the store holds a claim of `W` for `S`, then a release of `W` for `T`
- **THEN** the row of `W` names `S`, and holds no end

#### Scenario: Claimed again

- **WHEN** the store holds a claim of `W` for `S`, its release, and a later claim of `W` for `S` on another branch
- **THEN** the row of `W` names the later branch and holds no end
