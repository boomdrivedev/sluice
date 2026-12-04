## RENAMED Requirements

- FROM: `### Requirement: Any other method is refused`
- TO: `### Requirement: A named method is refused`

## MODIFIED Requirements

### Requirement: A named method is refused

A policy whose `[checkout]` names a `method`, `"git-worktree"` among
them, SHALL be refused before anything is made, with a message naming
the method and saying a checkout is a git worktree and `[checkout]`
names no method (ADR 0013;
`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`). A
`method` that is not a string SHALL be refused.

#### Scenario: Another method

- **WHEN** a checkout is asked for with `method` `"worktrunk"`,
  `"archive"` or `"rsync"`
- **THEN** it is refused and no checkout directory is made
  (`an_unknown_method_is_refused` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

#### Scenario: The one method named

- **WHEN** a checkout is asked for with `method = "git-worktree"`
- **THEN** it is refused, the message names `git-worktree`, and no
  checkout directory is made (`an_unknown_method_is_refused`)

## ADDED Requirements

### Requirement: A policy that declares no checkout cache keeps its ports

A policy whose `[checkout]` declares no `cache`, or that has no
`[checkout]` table, SHALL be read exactly as before: its `ports` and
`ports_from` reach the places profile unchanged, and nothing is refused
or warned of for the cache.

#### Scenario: Ports with no cache

- **WHEN** a policy whose `[checkout]` holds `ports` and `ports_from`,
  and no `cache`, is read
- **THEN** it is read with no error and no warning, and its `[checkout]`
  holds those two settings (`refuses_a_checkout_cache` in
  `crates/sluice-core/src/policy.rs`)

## REMOVED Requirements

### Requirement: An older policy's method is read as before

**Reason**: `method = "git-worktree"` is a setting of an earlier release,
and `an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a` has
sluice read no earlier release's shape. No branch's policy names it.

**Migration**: Remove `method` from `[checkout]` in `.config/sluice.toml`.
A policy that names no method makes the same checkout. See "A named
method is refused".

### Requirement: A policy that declares no checkout cache reads as before

**Reason**: It read an earlier release's `method = "git-worktree"` as
before, which `an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`
has sluice no longer do.

**Migration**: None. See "A policy that declares no checkout cache keeps
its ports" and "A named method is refused".
