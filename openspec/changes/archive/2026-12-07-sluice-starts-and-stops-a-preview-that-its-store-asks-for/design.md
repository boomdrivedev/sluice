# Design

## Context

See proposal.md for why. What shapes the approach:

- sluice's store for each drive holds version 1, a branch's records, and
  version 2, a preview's start, up and end. `Previewed`, in
  `sluice-store`, wraps the checkout seam and commits each preview's act
  to the store of the preview's drive once the record took it
  (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`,
  `a-previews-drive-is-the-one-its-caller-names`, both proposed).
- `Stores` opens a drive's store at its first commit. A drive that an
  account's `host.toml` names syncs with the cloud
  (`a-store-syncs-with-its-object-while-host-toml-names-its-drive`,
  `a-drives-store-syncs-through-the-first-accounts-host-toml-that-names-it`),
  and `weir_attach::Attachment` gives the host's id, `hst-` and 32 hex
  digits, as the cloud names the host.
- boomdrive-cloud's change `a-bolts-drawer-offers-a-preview-launch`
  (design, decision 1) gives version 3: the ask and the stop that the
  drive writes under `boomdrive.preview.ask`, and the decline a host
  writes under `sluice.preview`
  (`a-previews-ask-and-stop-are-written-by-the-drive-alone`, proposed).
  The cloud leads each version (`the-cloud-leads-each-stores-schema`),
  so sluice writes these names and fields as given. The cloud's lease is
  two hours, and its page shows an ask as waiting, declined, starting,
  up, stopping or ended from these events and version 2's.
- flume's resident acts on the cloud's events in its own store by a
  watch of a query of its tables, `OpenStore::watch`, which wakes on each
  commit, local or synced, and each minute
  (`a-wait-follows-one-things-rows-and-wakes-on-its-commits-and-each-minute`,
  `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop`).
  It opens each drive that a `host.toml` names when it starts
  (`flume-host-serves-each-drive-an-attachment-or-a-held-place-names`).
  sluice takes weir at `184d9747`, whose `weir-resident` holds the same
  watch.
- A preview's record, one per revision on a host, is the checkout seam's.
  `sluice preview` runs in `sluice host`: it plans the preview, refuses
  what it cannot preview, makes the record, waits for room in the host's
  bound, starts the command, and gives back a preview whose command
  started. A pass of a repository asks its remote, then the release apart
  from the passes, `pass::release`, frees unusable previews and records
  ups.
- An idle host process that is no daemon ends
  (`an-idle-host-process-ends`), and a host has no runner: each tool
  syncs its own store (`a-host-has-no-runner`).

## Goals / Non-Goals

**Goals:**

- Each ask that names this host ends with one answer in the store that
  the cloud can show: a start and then an end, a decline, or an end
  alone for an ask stopped before it started. An ask whose lease ended
  before it was taken needs none: the cloud reads its lease.
- An ask's preview is a preview like any other: the same plan, refusals,
  bound, record, events and release.
- One pattern with flume for reading what the cloud writes into a tool's
  own store.

**Non-Goals:**

- No check that an ask came from the drive: the cloud's object takes it
  only from the drive's principal, and only `sluice host` opens the store
  on the host.
- No member kept on the host: the member is the cloud's, in the store's
  row alone.
- No renewal of a lease, and no second preview of one revision on one
  host.
- No change to `sluice preview`'s command line: an ask reaches the run
  from the store, never from a flag.

## Decisions

### 1. Version 3 holds the cloud's three events, as the cloud gives them

`schema/v3/` holds `PreviewAsked.schema.json`,
`PreviewStopAsked.schema.json`, `PreviewDeclined.schema.json` and
`shared.schema.json`. `shared.schema.json` copies `repository`, `branch`,
`revision` and `preview` from version 2, since an event refers only to
its own version's shared file, and adds:

- `host`: a host's id as the cloud names it, `^hst-[0-9a-f]{32}$`.
- `member`: a member's id as the cloud mints it, `mbr-` and a lowercase
  UUID, `^mbr-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$`.

The events, each closed:

- `v3.PreviewAsked`, `x-permission` `boomdrive.preview.ask`: `preview`,
  `repository`, `branch`, `revision`, `host`, `member`, `asked_at` and
  `expires_at`, the lease's end.
- `v3.PreviewStopAsked`, `boomdrive.preview.ask`: `preview`,
  `repository`, `member` and `asked_at`.
- `v3.PreviewDeclined`, `sluice.preview`: `preview`, `repository`,
  `lacks`, a text of 1 to 500 characters, and `declined_at`.

Each time is a `date-time`. No field is an integer. `schema/v1/` and
`schema/v2/` keep every byte.

Alternatives:

- The decline as a fifth `how` of `v2.PreviewEnded`. Not taken: the
  cloud chose an event of its own, since a decline names what the host
  lacks and an ask that never started has no record to end.
- Names of sluice's own. Not taken: the cloud leads the schema, and its
  task 1.1 stops short where a name or a field differs.

### 2. sluice host serves each attached drive's store from its start

`Stores` gains `served()`: each drive that an account's `host.toml`
names, by the rule that gives a drive its backend, with the host's id
from that `host.toml`. `sluice host` opens each such store when it
starts, and again whenever its file watch sees a file of the accounts
folder change, so a `host.toml` written while it runs takes effect
without a commit. A drive no longer named is left open with its backend
dropped at its next commit, as today. The drive `local` and a drive that
only a submission or a preview names still open at their first commit.

This is flume's rule for its own store
(`flume-host-serves-each-drive-an-attachment-or-a-held-place-names`),
held for sluice's: one design for both tools.

Alternatives: opening only at the first commit, which no ask ever
reaches; a poll of the cloud, which `a-store-syncs-only-through-boomdrive-cloud`
leaves to the store's sync.

### 3. The store's table of asks

`tables::schema()` adds `preview_asks`, keyed by `preview`: `repository`,
`branch`, `revision`, `host`, `member`, `asked_at` and `expires_at`, and
`stop_asked_at`, `declined_at`, `lacks`, `started_at` and `ended_at`,
each of the last five able to hold nothing. Each fact keeps its first
write, as the cloud's tables do:

| Event | Writes |
|---|---|
| `v3.PreviewAsked` | the row, where none has its key |
| `v3.PreviewStopAsked` | `stop_asked_at`, where it holds nothing |
| `v3.PreviewDeclined` | `declined_at` and `lacks`, where they hold nothing |
| `v2.PreviewStarted` | `started_at`, where the row exists and it holds nothing |
| `v2.PreviewEnded` | `ended_at`, where the row exists and it holds nothing |

An event of a preview with no ask's row writes no row of the asks, and
`previews` is written as before. An ask is **open** while its row holds
no `declined_at` and no `ended_at`.

Alternatives:

- The ask's columns in `previews`. Not taken: `previews` holds what
  sluice ran, and a caller's preview has no ask.
- A reader's saved position in the event log
  (`a-reader-keeps-its-own-position`). Not taken: that claim is for a
  reader of another tool's store; sluice reads its own store, whose rows
  already say what became of each ask, as flume's `moves` do.

### 4. A watch wakes the repository; its pass takes the ask

A new module of the host process, `host_process/asks.rs`, holds one task
for each served drive. Each watches its store's open asks whose `host`
is the host's id for that drive (`OpenStore::watch` of a query of
`preview_asks`), and wakes on each commit, synced or local, and each
minute. At each wake it:

- finds each open ask's repository in the host's index by its name as
  sluice names it, without regard to ASCII case, the first in the
  index's order where two share it;
- declines at once, committing `v3.PreviewDeclined`, an ask whose
  repository no repository of the index is, the words naming it;
- keeps, for each repository, the open asks that name it, and marks a
  reading of that repository's scheduler due, as a command's change
  does;
- sets a timer on tokio's clock at the earliest lease's end of a started
  preview not yet ended, which marks its repository's reading due.

The watch acts on nothing else. An open ask that names a repository is
work in play for it while it is still to be acted on: not taken, its
stop or its lease's end not yet acted on, and its record holding no
failed release. So a look becomes a pass, whose remote ask brings a
revision that another host landed
(`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute`). The in
play check reads the asks module's kept rows, and starts no process
(`an-idle-tick-starts-no-process`).

`pass::release`, after the pass's remote ask answered, acts on each of
the repository's open asks, given the asks module and the host's clock:

| The ask | The act |
|---|---|
| lease ended, never started | let go a record made for it with no run; no event |
| stop asked, record with a run | release it as `sluice release` does |
| stop asked, no record or one with no run | let go any record; commit `v2.PreviewEnded`, `released`, naming its id |
| lease ended, record with a run | release it as `sluice release` does |
| record holding a failed release | nothing; said once on the log |
| not taken | take it (decision 5) |

A release ends the preview through `Previewed`, so its `v2.PreviewEnded`
names `released`. The release takes the branch's lock with no wait, as
the release of unusable previews does, and leaves a preview whose branch
a round holds to a later pass. A remote ask that failed leaves every ask
of the repository to the next pass, so no ask is declined for a revision
the host could not fetch.

Alternatives:

- Taking the ask in the watch's task. Not taken: the repository's
  remote, its lock and its binding are its scheduler's
  (`each-repositorys-queues-move-apart`).
- An ask in play until its lease's end. Not taken: each idle repository
  would ask its remote at each tick for two hours.

### 5. An ask is taken as sluice preview is run

To take an ask, `pass::release` hands it to a call on the pool for
blocking work, made as `sluice host` makes a change: it binds the
repository as the host holds it, with `Previewed` over its stores, and
runs `preview::Ask::run` for the ask's branch and revision, with the
drive whose store holds the ask, without `--wait`, its words kept in a
buffer. `preview::Ask` gains `asked: Option<Asked>`, the ask's preview
id and lease's end, which `Sluice::make_preview` and `Checkout::preview`
take, so the record keeps the ask's id in place of one it makes, and a
new `lease`. The asks module keeps, in memory, the ids of the asks whose
call runs, so a second wake starts no second call; a host process that
stops loses that, and the next one finds the record by its id and takes
it up as `sluice preview` takes up a preview whose asker stopped
(`the-host-process-keeps-nothing-the-records-do-not-hold`).

The call's room is a preview's: it waits for room in the host's bound,
never in the reserve, in its turn with sessions' runs
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs`).
Its pause ends the wait where the host stops, a stop of the ask is in
the store, or its lease's end passes; the next pass then lets the record
go as decision 4 gives.

Its answer:

- The preview's command started, or it waits: nothing more. `Previewed`
  commits its start, and its up comes as any preview's.
- A refusal of `sluice preview`: the asks module commits one
  `v3.PreviewDeclined` with the refusal's words, those after
  `refused: `, cut to 500 characters at a character's end. The refusals
  are `sluice preview`'s own: no revision of that id, no branch, no
  `[branches]` table naming it, a revision the branch has not landed, no
  `[preview]` table, and an address that names a port the checkout does
  not take. A new one joins them for an ask: a preview of the revision
  stands under another id, whatever its state, its words naming that
  preview.
- Any other failure: said on the host's log with the ask's id, and the
  ask taken again at the next pass.

`Ask::run` gives its refusal to its caller as a value, `PreviewRefusal`
and its words, so the asks module reads no printed text.

Alternatives:

- Taking the ask inside the pass. Not taken: a wait for room would hold
  the repository's round.
- Adopting a preview that stands under another id. Not taken: its id is
  in its events already, in another drive's store maybe, and a stop of
  the ask would end a preview that the cloud did not ask for.

### 6. A stop ends only a preview made for its ask

A stop is acted on only for a record that holds the stop's id and a
lease: one made for an ask. A record that a caller's `sluice preview`
made holds no lease, so no stop ends it
(`sluice-starts-a-preview-only-at-the-clouds-asking`: it stops only a
preview the cloud asked for). A caller's `sluice release` of an ask's
preview still ends it, as `released`: the host's operator may let go
what runs on the host.

### 7. A stop and a lease's end end as released

A stop and a lease's end each end the preview as `released`, the `how`
of a release at its asker's asking: the lease is the ask's own. The
store's stop and the ask's lease's end tell the cloud which it was.
Version 2 keeps its tree.

Alternative: new `how`s, `stopped` and `expired`. Not taken: version 2
would change for what the store already says.

### 8. A host.toml that attaches the host keeps the host process

`idle()` in `host_process/mod.rs` is false while `Stores::served()`
names a drive, so a host process that is no daemon does not end while a
`host.toml` attaches it to a drive. An ask reaches only a host process
that runs, and a lease's end must find the process to end the preview
on time. A host with no `host.toml` ends idle as today. This is a new
version of `an-idle-host-process-ends`: "A host process that is no
daemon ends once no queue that it holds has work in play, nothing
follows it and no `host.toml` attaches it to a drive."

Alternatives:

- Leaving it to the service manager to run `sluice daemon`
  (`the-service-manager-starts-each-resident`). Not taken: a host
  attached by `flume host attach` on a bare install would then miss
  each ask, and `a-host-has-no-runner` has each tool sync its own store.
- Keeping the process only while a leased preview stands. Not taken: an
  ask would still find no process to take it.

### 9. sluice previews lists the lease

`sluice previews --json` gives an ask's preview `lease`, its lease's
end, and leaves it out for a caller's. The text prints `until <time>`
after the state. `sluice preview` prints the same for an ask's preview
asked again by a caller.

### 10. Claims relied on and changed

Relied on: `sluice-starts-a-preview-only-at-the-clouds-asking`,
`a-preview-starts-from-the-drawer-of-landed-work-or-a-bolt`,
`a-preview-is-made-only-at-a-landed-revision-and-decides-nothing`,
`the-cloud-leads-each-stores-schema`,
`each-tool-keeps-its-own-store-for-each-drive`,
`a-store-syncs-with-its-object-while-host-toml-names-its-drive`,
`a-drives-store-syncs-through-the-first-accounts-host-toml-that-names-it`,
`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop`,
`a-wait-follows-one-things-rows-and-wakes-on-its-commits-and-each-minute`,
`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute`,
`an-idle-tick-starts-no-process`,
`each-repositorys-queues-move-apart`,
`the-host-process-keeps-nothing-the-records-do-not-hold`,
`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs`,
`a-refused-push-waits-on-its-copy-and-is-shown` and
`a-host-has-no-runner`. The proposed
`a-previews-ask-and-stop-are-written-by-the-drive-alone` and
`a-previews-drive-is-the-one-its-caller-names` are followed: the ask is
the caller, and its drive is the store's.

Proposed with this change:

- The decision `sluice-host-takes-a-previews-ask-from-its-drives-store`:
  sluice host takes each ask in a drive's store that names its host as
  `sluice preview` of its branch and revision under the ask's id and
  lease, declines one it cannot run with what it lacks, and ends one at
  its stop or its lease's end. Decisions 4 to 7 hold it.
- A new version of `an-idle-host-process-ends`, decision 8.
- A new version of
  `sluices-store-records-a-preview-by-its-start-its-up-and-its-end`: an
  ask stopped before its preview started has an end and no start.

The stand-in sign-in of a control plane's preview
(`preview-the-control-plane-locally-with-a-stand-in-sign-in-and-the-hosts-own-tools`)
is the previewed repository's `[preview] command`'s; sluice adds nothing
for it.

## Risks / Trade-offs

- [A host commits `v3.PreviewDeclined` to a store that syncs before the
  cloud's main speaks version 3; the object refuses it] → An ask comes
  only from a cloud that speaks version 3, and a decline only answers an
  ask; a refused push waits on the copy
  (`a-refused-push-waits-on-its-copy-and-is-shown`).
- [The cloud's version 3 lands with other names] → The cloud's task 1.1
  compares sluice's `schema/v3/` with its design and stops short naming
  each difference.
- [The cloud's clock and the host's differ, so a lease ends early or
  late on the host] → The host's clock decides; the cloud shows the
  lease's end it wrote, and the end comes as an event.
- [Two repositories on a host share a name] → The first in the index's
  order takes the ask; the other is never asked.
- [An attached host process no longer ends idle] → Its idle tick starts
  no process; a host that is no longer attached ends idle at its next
  tick.
- [A stop and the ask's call race] → The call's pause reads the stop and
  ends its wait; a command already started is released by the next
  pass, which finds its record with a run.
- [A release that fails at a stop or a lease's end leaves the preview
  up] → `sluice previews` shows the failed release, the host's log says
  it, and `sluice release --accept-failure` ends it `accepted`.

## Migration Plan

The new table changes the store's schema, so LiveStore materializes an
existing store's state again from its event log: a test opens a store
that versions 1 and 2 made with the new schema and reads its rows. A
preview record that an earlier sluice wrote reads with no lease. A
rollback to a sluice before this change leaves asks unanswered in the
store; removing `host/stores/` loses nothing sluice reads, and a synced
store takes its events again from the cloud.
