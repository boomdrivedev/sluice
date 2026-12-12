## Why

Since `sluice-host-fetches-a-repository-only-when-an-act-asks`, sluice
host fetches a repository only for an act of its own, and
`sluice-host-gives-the-age-of-its-copy-of-each-repository` gives the age
of its copy. Two acts of the decision
`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c` still
have no way to ask it. flume cuts a place, moves a checkout to its base,
submits and takes a base from the branch as the remote holds it now, so
it fetches for itself (item 10). A person or an agent who wants the copy
brought up runs `git fetch`, which flume's guard is to refuse in a place
(item 15, `an-agent-in-a-place-calls-no-git-remote-where-sluice-runs@c9153521cad9`).
Item 7 has sluice host answer "the head of `<branch>` as the remote
holds it now" on its socket, and item 2 counts a refresh that a command
of sluice asks among the acts that fetch. With both, flume and every
person and agent stop calling a remote themselves, and the remote is
asked within the one fetcher's floor and backoff.

## What Changes

- **`sluice refresh` and the `refresh` ask.** A new command,
  `sluice refresh [<branch>] [--remote <name>] [--json]`, and the ask on
  sluice host's socket that it sends, `{"ask": "refresh", "folder": …}`.
  It is an act: sluice host asks the remote through the repository's one
  fetcher, so an ask joins the fetch in flight or the fetch that began
  within the floor before it, and otherwise makes a fetch. During a
  refusal's wait it makes none, and answers with the copy, its age and
  the remote's words.
- **The head of a branch as the remote holds it now.** Naming a branch,
  the refresh asks the remote that the branch's policy names, or the one
  `--remote` names, and answers the branch's revision there, or that the
  remote lacks the branch, with when the fetch it read began and ended
  and the words of a refusal that stands. A branch that its policy keeps
  in this host's own refs is answered from them, with nothing fetched.
  This is the head ask that flume asks (item 7).
- **A refresh of the repository.** Naming no branch, the refresh asks
  each of the repository's remotes, or the one `--remote` names, and
  answers each one's copy as the overview gives it in `copies`.
- **The ask waits on no round.** sluice host answers a refresh with no
  wait for the repository's pass in flight or for the changes asked
  before it. It sends a line every ten seconds until it answers. It
  writes no record, puts back no hook and wakes no pass.
- **The guides name the refresh.** Where the site and the plugin's
  setup skill tell a reader to `git fetch` the host's copy up, they name
  `sluice refresh`.

## Capabilities

### New Capabilities

- `remote-refresh`: what a person, an agent or a resident asks sluice
  host of a remote's state now: the refresh of a repository's copy, and
  the head of a branch as its remote holds it now.

### Modified Capabilities

- `reader-tick`: the acts that ask a remote include a refresh that a
  command or a resident asks.

## Out of scope

- flume's head ask at a launch, a move of a checkout, a submit and a
  take, and flume's guard and guides naming `sluice refresh`: flume's
  change that moves its acts to sluice host's head ask (unit 7 of
  `flume-reads-the-copy-and-gives-its-age-in-every-read`'s design),
  which waits on this one.
- The refresh of the copies on a schedule, and the early check for
  conflicts, each a setting of the host: change
  `sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on`.
- Events in place of a round's fetch while it waits on another host or
  system: change `sluice-host-learns-what-a-round-waits-on-from-events`.
- The floor as a setting of the host. The floor stays 10 seconds.

## Impact

- `crates/sluice/src/lib.rs`: `Command::Refresh`, its usage and help.
- `crates/sluice/src/asks.rs`: the command sent to sluice host as
  `Request::Refresh`.
- `crates/sluice/src/host_process/protocol.rs`: `Request::Refresh`.
- `crates/sluice/src/host_process/refresh.rs` (new): sluice host's
  answer, bound as a change binds and with no wait for a pass.
- `crates/sluice/src/host_process/mod.rs`, `protection.rs`: the ask
  dispatched, and no hook put back for it.
- `crates/sluice/src/refresh.rs` (new): the act, its document and its
  text.
- `crates/sluice/src/profiles/branches.rs`: the profile of a named
  remote, for an ask of it.
- `crates/sluice/tests/end_to_end/remote.rs`: the refresh through
  sluice host against a remote the test makes.
- `site/src/content/docs/reference/commands.md`,
  `site/src/content/docs/guides/github.md` and
  `plugins/sluice/skills/setting-up-sluice/references/profiles/remote-branches.md`.
