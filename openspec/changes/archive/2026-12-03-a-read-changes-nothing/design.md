# Design

## Context

See proposal.md for why. The ruling is boomdrive-design's, after the punch list of afterthought-design: a read never starts a host or rewrites hooks. The brief of this fix states it for sluice: status, overview, inbox listings and every other read change nothing. They start no host process, install or rewrite no hook, write no record or ref, and fetch nothing that moves a branch's state. Where no host process runs, a read answers from what it can read and says that no host process runs. Writing commands keep what they do.

The accepted claims that bind it are `reads-go-through-the-resident@69134e5825d7` (the resident answers a read from the state that it keeps), `clients-never-fetch-or-start-a-tool@8aa9c57f19b2` (a client does its work only through the resident's socket), `the-service-manager-starts-each-resident@d0e66e466414`, `the-hook-runs-the-sluice-that-installed-it@10c9c99ccc85`, `a-forecast-forms-what-a-submit-would-and-changes-nothing@d4928ce8b735` and `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`.

What main holds now:

- `asks::asked_read` sends each read with `Client::host().output(...)`. `Client::output` calls `Client::reach`, which starts `sluice host` where none answers. `Client::host` makes the host's state folder. A watch, `subscriber::watch` and `watch_input`, subscribes through `Client::subscribe`, which calls `reach` too. `sluice forge check` and `sluice pool check` go through `asked_change`, which reaches the same way.
- `host_process::answer` calls `protection::put` before every read and change. `protection::asked` gives a read `Put::Back`, which rewrites a hook that stands for another sluice, and gives a submit, `sluice submit --status` among them, `Put::Install`.
- `reads::answer` calls `note`, which writes the repository into the host's index and sends `Control::Noted`. It then calls `Tasks::read`, which makes the repository's task where none is and sends `Job::Read`, which makes a reading due. A reading is a look, or a pass where a worker holds the repository. A reading asks the remote where none has asked yet, where work is in play, a minute after the last ask, or where something called for an ask (`Marks::asks`).
- `Answering::read` with `afresh`, a forecast's second ask, calls `Tasks::read` with `afresh`, which calls for an ask of the remote at once.
- `Subscribed::serve` notes the folder's repository and opens a follower. `TaskHandle::following` calls for an ask at once for a watch and a wait. `Job::Follow` has the scheduler bind a worker, whose binding calls for an ask and takes passes.
- `lib::inbox` records each hand-over (`owed.hand`), which keeps the round from pushing an outcome the reader got (`the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`).

## Decisions

### D1. Which commands are reads

A read is a command that asks how things stand: the home view, `sluice status`, `sluice overview` with or without `--watch` or `--stdin`, `sluice submit --check`, `sluice submit --status`, `sluice inbox`, `sluice protect --list`, `sluice forge check` and `sluice pool check`.

Every other command changes something, and keeps what it does. `wt submit` is a change: before it reads what stands with `sluice submit --status`, it reaches `sluice host` as a change does, starting one where none answers, and holds that connection while it reads, so the host does not end for being idle between the two. `sluice previews` is a change: listing the previews frees each one whose checkout is gone, as the command reference says. `sluice wait` is a change: `sluice host` takes each step of its submission, a round among them. The git hook and the Claude Code guard each judge a write that git or a session makes, so each is part of that write: they keep starting `sluice host`, and neither has a hook put back (`protection::asked` gives them nothing).

Options: a read is any command that writes no record, which takes in the guard and leaves out the inbox; or a read is the list the brief names with each command that asks how things stand. The second is taken: it is the brief's, and a person can check it against each command's help.

### D2. A read reaches only a host that answers

`Client::reach_running` is `Client::reach` with no start: where none answers, it gives `None`. An older host process that answers still hands over once, as `a-newer-command-replaces-an-older-host-process@0bd99319aba5` has each command do; where that host ends instead of handing over, the read gives `None` rather than starting its own. `Client::found` gives the way to the host without making its state folder, and `None` where no host has run.

Each read in `asks.rs` uses `Client::found` and `reach_running`. `Client::subscribe` starts no host for a subscription whose every folder is a watch, `sluice overview --json --watch --stdin` among them; one that follows a wait or `sluice run` reaches as now. A watch's `Reached` asks a pass only on a subscription that is open, so no ask of a pass starts a host.

Options: a read that finds none starts one and leaves the repository alone; or a read that finds none starts none. The first is what started the host on 2026-12-02, and the ruling refuses it.

### D3. What a read says where no host answers

A client reads nothing of a repository itself (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`), so where no host answers it can read only that none answers. The read says, on standard error:

```
sluice: no sluice host runs, and a read starts none: `sluice daemon` keeps one running, and a command that changes something starts one
```

Where the host's settings say `[daemon] managed`, it gives the managed refusal's words in place of the advice. It exits 3, as a read that no host answers does (resident-reads, "A read past its bound is answered from the last state"). With `--json`, the one document on its output is the error document, kind `internal`, its `next` `sluice daemon`. The board and the herdr plugin already read exit 3 and the error document, and start a watch again after a wait that grows to a minute.

Options: exit 0 with an empty answer, as a release that no host answers does; or exit 3. A release with no host has nothing to free, and its exit 0 lets `wt submit` go on. A read with no host has not read the state, and an empty answer would say that nothing is queued. Exit 3 is taken.

### D4. sluice host does nothing for a read

`protection::asked` gives a read nothing: the home view, status, overview, forecast, inbox, `sluice submit --status`, and a subscription's watch folders. A change keeps what it has: a submit, a wait, a step and `sluice run` install the hook, and every other change puts it back.

`reads::answer` calls no `note`, and takes its reading with `Tasks::kept`, which makes no task and sends no job. Where the repository has a task, `kept` waits, within the read's bound, only for a reading that began after a command's last change; where none is owed, it answers the reading the task last kept at once. A kept reading is current where it began after the last change and ended within the minute's backstop and a tick. Where the host holds no task of the repository, the read renders the repository as the host can read it, and says that the host has not read it yet.

`Answering::read` with `afresh` answers the kept reading too. So a forecast forms from what the host keeps, and where it lacks a revision it says what it could not read, and exits 3.

Options: keep the read's own reading, with no remote asked; or take none. A reading of a repository that work holds is a pass, a round that can land. Taking none is the only way that a read runs no round.

### D5. A watch of a repository that no change noted takes looks alone

`TaskHandle::following` calls for an ask at once for a wait, and no longer for a watch. `Subscribed::serve` notes the repository for a wait and for `sluice run` as now; for a watch it calls `Tasks::watched`, which makes the task where none is and marks it unserved, and sends `Control::Noted`, so the host's file watch takes the repository in.

An unserved repository's scheduler binds no worker for a watch, and binds none where a look finds work in play. Each of its readings is a look, and a look of it asks no remote (`Marks::asks` under `unserved`). `note`, a command's `told` and the minute's scan of the index mark the repository served, and from then its readings are as now. The minute's scan keeps each followed repository in the file watch beside the index's.

A watch of a repository that a change noted keeps following its passes as now: `sluice host` serves that repository, and moves its queues whether or not a watch follows.

### D6. The inbox hands over where a host answers

`sluice inbox` is a read for D2 and D4: it starts no host, and has no hook put back. Where a host answers, it hands over each outcome owed and records the hand-over, as `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25` says: "`sluice inbox` hands over every outcome that is still owed, each time it runs", and the round pushes an outcome only while it has no hand-over. Without the record, the round pushes a notice for an outcome the reader already got.

This departs from the brief's "write no record" for the inbox, because the accepted claim wins over the brief. Where no host answers, the inbox hands over nothing, and each outcome stays owed (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@7aafe19c8a43`).

### D7. The session note where no host runs

`plugins/sluice/scripts/session-context.sh` reads the patterns from `sluice protect --list --json`. Where that exits 3 with the words `no sluice host runs`, and the repository holds `.config/sluice.toml`, the note says that the repository lands work through sluice, that no sluice host runs to read which branches it protects, and that the session submits with `sluice submit` and never merges or pushes onto a branch that sluice lands on. Otherwise the plugin keeps what it does.

### D8. The claims

- A new invariant `a-read-of-sluice-changes-nothing`, binding sluice: a read starts no host process, has no hook installed or rewritten, writes no record or ref, takes no pass and calls for no ask of a remote; where no `sluice host` answers, it says so and reads nothing else. Its body names the inbox's hand-over as the one record a read writes, from `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`.
- A new version of `the-service-manager-starts-each-resident@d0e66e466414`, binding boomdrive, flume and sluice: on a bare install, the first command that changes something starts the resident, and a read starts none. flume's and boomdrive's reads take it up in their own changes.
- A new version of `the-hook-runs-the-sluice-that-installed-it@10c9c99ccc85`: each command of sluice that changes something installs the hook again where it stands for another sluice; a read leaves it as it stands.

## Risks / Trade-offs

- On a bare install, a read between two changes, after the host ended for being idle, says that no sluice host runs. `sluice daemon`, or the service manager, keeps one running. → The words name `sluice daemon`.
- An upgraded host whose hook names the older sluice keeps it until a change runs in the repository. The older sluice still judges. → The next submit, step, wait or exec puts it back.
- A status in an idle repository answers from a reading up to a minute old. File events of the refs and the records start a reading, so a change on this host shows at once; a branch that only another host moves shows up to a minute late, as it does now.
- A forecast of another host's submission whose work the host has not fetched says what it could not read, where before it read afresh. → The next reading of the host brings it; the forecast says so.
