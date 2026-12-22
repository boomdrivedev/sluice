# Design

## Context

See proposal.md for why, and `specs/version-checks` for what. What shapes the
approach, read on 2026-12-22:

- **timber already names the checks.** `[channels.stable] require` in
  `.config/timber.toml` lists claims, a verdict naming its `check`. `timber
  policy --json` answers it at
  `value.channels.value.in_force[]`: `channel` (`component`, `name`),
  `bound_to`, and `required.value.claims[]` (`kind`, `check`), as timber main
  07e8f5594 has it in `crates/timber-core/src/in_force.rs` and
  `crates/timber-seams/src/policy.rs`.
- **timber already knows the versions.** `timber status --json` answers each
  channel's head at `value.channels.value.channels[].at.value.head.to`
  (`version`, `index`) and each publish at
  `value.published.value.components[].versions[]` (`version`, `tag`,
  `revision`, `index`). Its fixtures are under `plugins/herdr/tests/docs`.
- Both are answers in timber's one form: `answer` is `ok`, `absent`,
  `refused` or `unreadable`, with the words in `said`, at every level.
- **A run belongs to a combination today.** Claims, polling, dispatch, release
  and `sluice job` all walk `BranchDoc.candidates[].runs`. A combination holds
  submissions and lands; a version does neither.
- Commands start no tool and fetch nothing
  (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`), so `sluice host` asks
  timber.

## Goals / Non-Goals

**Goals:** one reading of stable's gate, timber's; the run machinery reused
whole; the merge path unchanged where no version is under test.

**Non-Goals:** other channels than `stable`; checks that need a running
installation, which are timber's `test` claims; choosing the night's hour in a
setting; a delivery to an agent's inbox.

## Decisions

**1. One new seam, `Versions`, with one real profile, `timber`.** It answers
two questions of a branch: the gate of each component's `stable` (the checks,
and the channel it is bound to), and the versions (each component's published
versions with revision and index, and each channel's head). The profile runs
`timber policy --json --branch <branch>` and `timber status --json --branch
<branch>` through the host's child call, in the repository's folder, with
`TIMBER_DRIVE` in their environment naming the drive that registers the
repository, else `local`, as the quarantine's events choose theirs. The
variable is used and not `--drive`, which an older `timber policy` refuses. It starts nothing where the branch's
revision has no `.config/timber.toml`. The core names no outside tool.

A version is matched to its revision by its component and its index, never by
parsing a tag, since each component sets its own prefix.

*Not taken:* reading `.config/timber.toml` in sluice. timber lays its givens
beneath that file, so sluice would read the gate differently from the move.
*Not taken:* a list of the checks in `.config/sluice.toml`. The same gate would
be written twice, and the two would drift.

This departs from words of two claims that bind timber:
`timber-reads-sluice-and-moon-and-neither-knows-timber@2fee66bb54b3` and point
4 of `timber-carries-sluices-signed-results-into-its-store@cd5f2140e0a6`,
"sluice knows nothing of timber". What they protect stands: sluice publishes
nothing, has no hook after a landing, writes nothing of timber's, and timber
works with no sluice. But one profile of sluice now reads two of timber's
answers, because stable's gate is timber's and the checks are sluice's to run.
Task 6.1 proposes new versions of both that say so.

**2. A version's test is a record of its own in the branch's records.**
`BranchDoc` gains `versions: Vec<VersionTest>`, absent where empty:

```rust
pub struct VersionTest {
    pub id: String,            // "v<n>", from the branch's place counter
    pub component: String,
    pub version: String,
    pub revision: Rev,
    pub by: AskedBy,           // Person | Night
    pub at: String,
    pub checks: Vec<String>,   // every check stable's gate named
    pub runs: Vec<SystemRun>,  // the ones not passed yet
    pub logs: Vec<RunLog>,
    pub no_outcome: u32,       // runs in a row with no result
}
```

`BranchDoc.night` holds the last night's time and timber's words where it could
not answer. The runs are `SystemRun`s, so their states, claims, follow-ups and
ends are the ones `run-life` and `run-claims` state. The record names its
revision as a combination does, so a signed record's form does not change.

*Not taken:* a `Candidate` with no submissions. `newest()`, blame, the chain,
landing, `parallel` and the overview each assume at least one, and each would
need a guard that a later change could forget.

**3. Whoever looks for a run finds a version's too.** `Line` gains one way to
walk every run with its owner (the id, the revision, the runs) and one to reach
a run by owner id and index. The walks that are about runs and not about the
queue move to it: a claim's holder in `job.rs`, `perform_dispatches`,
`execute`, `perform_starts`, `release_round`, `untried`, `left_in_play`,
`left_places`, `waits_on`, and the places profile's reading of which checkouts
are claimed. Missing `left_places` would release a version's checkout under its
run, so a test holds each one. Forming, blaming, judging and landing keep
walking `candidates`.

**4. The version step comes last in a round, and its failure is its own.**
After the queue's decide and perform, the lead's round reads the ended runs of
`versions`, opens what is missing, and claims or dispatches. It also runs on a
round the queue ends early (a branch held, a landing the forge refused, an
approval not readable). Its error is logged and kept with the test, never
returned. It takes room only after the queue has taken its own, by the same
`hold`, and does not read `window`.

A version's run on a host does occupy that host while it runs, as a session's
does. Keeping heavy checks on a pool is what `[place]` is for.

**5. Which checks to run.** At an ask, the core takes stable's checks less those
with a counted pass at the revision. A pass is read from the branch's log: each
run of a version that ends logs `version_checked` with the component, version,
revision, check, outcome, system and signer, written only from results that
count. The log outlives the record, so `versions` needs to keep only live tests
and each component's last ended one. For a tag, the outcome is the tag's as a
combination's run reads it, except that a tag no task carries is no result:
nothing was tested, and stable must not move on it.

**6. Waiting is a state, not an end.** `poll` ends a combination's run that no
machine may take at the branch's time limit. A version's stays `open` with
`no_executor` set, and the reason is worked out when it is shown: the system
and places, the pools with no runner or no trusted signer, the hosts that
turned it down, or the `[place]` keys that leave none. A started run keeps the
branch's `timeout`.

**7. The night.** Due when the last 02:00 of the leading host's clock is later
than `night.at`, on a branch whose revision has `.config/timber.toml` and that
this host leads. A due night counts as work in play, so the host process's look
at an idle repository, once a minute, becomes a pass. The worker asks timber
off the round's lock, then a round writes `night` and the tests in one write, so
a stop between the two asks again and never doubles a test. The night reads the
host's copy. Opening a test is an act and asks the remote as a round that opens
a run does; a night that opens none asks nothing. Where timber cannot answer,
the words are kept and the next night asks again.

A host that never kept a night (`night` absent) waits for its first 02:00, so
turning this on does not start every tool's heavy tests at once.

The night leaves a failed check alone: the version has not changed, and the
page of 2026-12-22 bounds the heavy tests to once a night at most. A fix lands
as a new version, and a person can ask again.

**8. The command.** `sluice versions check` and `sluice versions` are requests
to `sluice host`, as `sluice refresh` is. `--wait` follows the branch's records
as `sluice wait` does, and starts no round of its own.

**9. What timber finds.** Under every signer's `refs/sluice/runs/<signer>`, the
records at `<revision>/…`, the revision being the commit the version's tag
names. It is not the combination that the landing commit's `Sluice-Tested`
names, which is where timber's landing seam looks today: work landed beside it
can make its files differ from the version's.

## Risks / Trade-offs

- [timber counts no verdict signed after the publish] → proposal.md names the
  timber change. No tool's stable gate names a heavy check before it lands, so
  nothing is refused meanwhile, and nothing runs either.
- [A pool runs the sluice its action installs, and one from before this change
  finds no version's run under its claim] → the job fails naming the claim, and
  the run ends with no result. A tool names its heavy checks only once its
  action installs a sluice with this change.
- [An older sluice that leads the branch drops `versions` when it writes] → the
  test is asked for again; its results are in the log and the signed records.
- [The installed timber is older than a policy file, as on this host on
  2026-12-22] → its words are shown and nothing is read as passed.
- [timber changes its JSON] → the profile's tests read documents copied from
  timber, naming their commit, and an answer without the fields it needs is
  unreadable, never empty.
- [Two hosts change lead across time zones in one night] → at most one more
  night's test, which opens nothing where the version was tested.

## Migration Plan

Nothing changes in a repository until its stable gate names a check. The order
for each tool: this change on the hosts and in the pool's action, timber's
change, then the tool's own configuration chore. To go back, take the checks
out of stable's gate; live tests then end as they are and no new one starts.
