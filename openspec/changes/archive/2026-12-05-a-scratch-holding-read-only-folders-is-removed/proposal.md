# Proposal

## Why

`a-release-ends-everything-started-in-its-place@982f76710ebc`: a
release removes the place, its scratch and its ports. On deneb, a
worktree's checkout could not be released: its scratch held 985
directories that bun's install cache leaves read-only
(`site-install.*/cache/<package>@@@1`), and sluice removed the scratch
with a removal that stops at the first directory it cannot write.
`sluice release` failed 589 times with `Permission denied (os error 13)`,
naming no path, `sluice release --accept-failure` failed the same way, and
the checkout kept its port until the scratch was made writable by hand.

sluice already removes what is left of a checkout's folder that git no
longer lists by making each directory in it writable first (the
place-release spec's "sluice removes what is left of a checkout git no
longer lists"). Its scratch went by another removal.

## What Changes

- Every removal of a checkout's scratch directory, at a release, at the
  acceptance of a failed release, when a checkout or a preview is made
  again, and in the sweep of scratch no record names, goes by the removal
  sluice gives what is left of a checkout's folder: each directory in it
  that its owner cannot write is made writable first, then the scratch is
  removed.
- A scratch that still cannot be removed fails the release with the
  scratch named and, within it, the path that refused the removal and
  why. The checkout is held with it, as
  `a-failed-release-holds-its-place-and-never-its-branch@93765c6b99be`
  has it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `place-scratch`: a checkout's scratch holding directories its owner
  cannot write is removed, and one that cannot be removed is named with
  the path that refused it.

## Impact

- `crates/sluice/src/profiles/places.rs`: one removal, `remove_tree`, for
  what is left of a checkout's folder and for each removal of a scratch.
- `crates/sluice/src/profiles/places/checkout_tests.rs`: a scratch
  holding a read-only directory is removed at a worktree's release, at
  its acceptance and at a combination's release, and by the sweep; a
  scratch that cannot be removed is named.

## Out of scope

flume removes a place's folder the same way, in its git worktree
profile's `clear`, which makes each folder writable after a removal is
refused and names only the place's folder when it still fails. The two
tools do one thing in two pieces of code. Giving that removal one owner
that both tools call is a change across both repositories, and waits on
the planner's word.
