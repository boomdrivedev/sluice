## MODIFIED Requirements

### Requirement: A refusal is recorded with the command and both revisions

A refused write whose cause does not stand SHALL be recorded in the
branch's log as `protected`, with the branch's ref, the value it held on
the host, the value the write would have set or none for a deletion, the
command that tried it as git ran it, and the host. A refused write whose
cause stands SHALL add no line and SHALL be counted with its cause in
the branch's records, as refused writes are kept (1, 124, 148).

#### Scenario: The log line of a refused move

- **WHEN** the host's `bolt/x` is at `10e4791` and `git branch -f bolt/x
  unit/a` is refused
- **THEN** the branch's log has a `protected` line with `ref`
  `refs/heads/bolt/x`, `from` `10e4791`, `to` `unit/a`'s revision, `by`
  naming `git branch -f bolt/x unit/a`, and `host` the host's name

#### Scenario: The same command refused again

- **WHEN** `git -C <repository> update-ref refs/heads/bolt/x <new>
  <old>` is refused, and then again with two other full revisions
- **THEN** the branch's log has one `protected` line, for the first, and
  the branch's records have one cause for it, counted twice

### Requirement: The protection reads only what guarding needs

Of the host's settings, the protection SHALL read only `[forge]`, how
sluice reaches a branch's remote. Of the policy it SHALL read only the
`[branches]` patterns, each one's `remote`, and whether `[signers]`
names a signer: which branches are guarded and which remote each is on.
It SHALL pass over every other table and field, known to it or not, so a
host whose settings a newer sluice wrote is guarded by an older hook as
before.

#### Scenario: A host setting the hook does not know changes nothing it guards

- **WHEN** the host's `~/.config/sluice/config.toml` holds `[runs] cores
  = 12` and a table `[later]` with `x = 1`, which no sluice yet reads,
  and someone runs `git update-ref refs/heads/bolt/x <unit/a's
  revision>`
- **THEN** git fails with sluice's refusal naming the command, `bolt/x`
  is where it was, its log has one `protected` line, and sluice prints
  no warning about the settings

#### Scenario: A move that changes nothing still passes under such settings

- **WHEN** the host's settings hold that same unknown table and someone
  runs `git reset --hard` in a worktree on `bolt/x`
- **THEN** the reset succeeds, `bolt/x` is where it was, and sluice
  prints nothing

#### Scenario: A policy field the hook does not know changes nothing it guards

- **WHEN** the policy at `bolt/x`'s revision gives `[branches."bolt/*"]`
  a field `later = true` and has a table `[later]`, neither of which any
  sluice yet reads, and someone runs `git branch -f bolt/x unit/a`
- **THEN** git fails with sluice's refusal, `bolt/x` is where it was,
  and its log has one `protected` line

#### Scenario: A branch on a remote is still judged as sluice's copy

- **WHEN** `bolt/x` names `remote = "origin"`, the policy and the host's
  settings each hold a field no sluice yet reads, the host's `bolt/x` is
  at `10e4791` and origin's at `8079db3`, and someone runs `git
  update-ref refs/heads/bolt/x 8079db3`
- **THEN** git fails, the refusal says sluice levels this host's
  `bolt/x` at each landing, and the host's `bolt/x` is still `10e4791`

### Requirement: Judging a write fetches nothing

The protection SHALL fetch nothing to judge a write, on any branch.
git's own packing SHALL pass before any of the branch's state is read,
and what still needs a branch SHALL be read from its state as the host
last fetched it (124, S64; record 0110).

#### Scenario: A fetch whose packing runs the protection ends

- **WHEN** `bolt/x` has signers and is on origin, the repository holds
  twenty more branches in loose files, and a round on `bolt/x` fetches
  it, so git's maintenance after the fetch packs the refs and prunes
  `bolt/x`'s loose file while sluice's fetch holds the repository's
  fetch lock
- **THEN** the round ends, `bolt/x` is packed at the revision it held,
  and the protection read none of the branch's state for the packing
