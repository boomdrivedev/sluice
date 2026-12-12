## Why

Since `sluice-host-fetches-a-repository-only-when-an-act-asks`, sluice
host fetches a repository only for an act, and every read reads its copy.
A reader that cannot tell how old that copy is fetches for itself to be
sure, as flume and the runner did. The decision
`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`, item
6, has sluice host keep, for each repository and remote, when its last
answered fetch began and ended, and the words of a refusal that stands,
in its own state, and give them in the overview and on its socket.
flume's change `flume-reads-the-copy-and-gives-its-age-in-every-read`
reads them from the socket and shows the age beside each base.

## What Changes

- **The fetcher keeps the age of its copy.** After each call, the
  repository's fetcher writes to `<common>/sluice-fetched/<remote>.json`
  when its last answered call began and ended, and the remote's words
  while a refusal of a later call stands. A refused call leaves the times
  as they were; an answered call replaces them and ends the refusal. A
  fetcher made afresh, as after a restart, reads them back.
- **The overview gives them.** `sluice overview --json`, and the same
  document on sluice host's socket for `{"ask": "overview", "json":
  true}`, carries `copies`: one entry for each of the repository's
  remotes, `remote`, `began`, `ended` and `refused`, the times in RFC
  3339 to the second and `null` where no answered fetch is kept. The age
  of the copy is the time since `began`. The schema stays
  `sluice/overview@1`: a field is added.
- **The text says them.** `sluice overview` says each remote's copy on a
  line: when its last answered fetch began, or that none was, and the
  first line of a refusal that stands.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `overview`: the document gives the age of this host's copy of each of
  the repository's remotes.

## Out of scope

- The head ask on the socket, and a command that asks a refresh: change
  `sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now`.
- flume's reading of `copies`, and the age beside each base in flume's
  status: flume's change
  `flume-reads-the-copy-and-gives-its-age-in-every-read`.
- `sluice status`'s own words of the copy's age.

## Impact

- `crates/sluice/src/profiles/fetches.rs`: `CopyAge`, `copies`, and the
  fetcher's kept file.
- `crates/sluice/src/exec.rs`, `crates/sluice/src/profiles/mod.rs`:
  `Host::copies`.
- `crates/sluice/src/overview.rs`: `copies` in the document and a line
  for each remote in the text.
- `site/src/content/docs/reference/commands.md`: `copies[]` in the
  overview's fields.
