# Design

## Context

sluice's host process holds the host's room (`Room`, in
`crates/sluice/src/host_process/room.rs`). `Room::ask` decides each start
on the host: a combination's run, a `sluice exec` and a preview's command,
of every repository. A run held but not started is a part the room counts;
a started one is an entry of the host's registry (`HostCount`, in
`crates/sluice/src/host_count.rs`), which names its repository, branch,
place, kind and start.

The host process ends its runs when it stops. It passes them on when it
hands over, which starts the next image in the same process with the same
pid. A service manager's stop is a signal, so it ends the runs.

These claims bind the change:

- `a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22`, which it
  builds;
- `sluices-runs-end-with-its-host-process@8c04415934c9`: a stop still ends
  the runs, so the drain comes before the stop;
- `a-newer-command-replaces-an-older-host-process@5e573174d214`: a
  hand-over waits for no drain;
- `the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9`:
  the drained state is a file;
- `an-idle-host-process-ends@fc53c0340243`: a drained host process with
  nothing in play still ends;
- `the-service-manager-starts-each-resident@9df5246047d7`: a command starts
  no host process where the service manager keeps the daemon;
- `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`;
- `sluices-pages-and-output-name-nothing-of-ours@5cb8e278e144`.

## Goals / Non-Goals

**Goals:** an operator of any host can close it to new checks, know when
its checks have ended, restart it and lose no check and no ask.

**Non-Goals:** a time limit, a drain that ends checks, a drain that the
nix modules run by themselves, and a wait for work that is no check
(`sluice equip`, a release command, a landing).

## Decisions

### 1. Two commands, `sluice drain` and `sluice undrain`

`sluice drain` closes the host and waits. `--no-wait` closes, prints and
returns. `--json` prints one document: `drained` (when it was drained),
`waiting_for` (each check's `repository`, `branch`, `place`, `kind`,
`started`) and `previews`. Without `--no-wait`, that document is printed
once the wait ends.

| exit | `sluice drain` |
|---|---|
| `0` | no check is left; with `--no-wait`, the host is drained |
| `1` | `sluice undrain` opened the host while it waited |
| `3` | the state could not be written, no host process answered, or it ended meanwhile |
| `130` | stopped with Ctrl-C; the host stays drained |

There is no `--timeout`: a caller that wants to stop waiting stops the
command. Alternatives: `sluice host --drain`, which hides a command an
operator needs beside flags of the hidden host process; and `sluice host
--stop --drain`, which joins two acts that a service manager keeps apart.

### 2. The room refuses while drained

`Room` holds `drained: Option<time>`. While set, `Room::ask` records the
wait as it does for a full host, takes no turn, and answers
`Refused(Why::Drained)`, whose words are `waiting: the host is drained;
sluice undrain opens it`. All three kinds of run pass there, the cloud's
preview asks among them, so no caller can start one by another way. A
part held before stays held, and its start takes it. `owed` and `freed`
name no repository while drained. Setting or clearing the state says that
the room changed, which wakes each waiting command and each scheduler.

`Told` says each reason once, so a check that waited for a full host says
the drain too.

### 3. The drained state is `host/drained`

The file holds `{"since": <time>, "kept": <boot or null>}`. `sluice drain`
writes it whole, by a temporary file and a rename, before the room is
closed and before anything is answered; a failed write changes nothing.
`sluice undrain` removes it, then opens the room.

One rule decides whether the next image starts drained:

- An image that passes the host on writes the machine's boot in `kept`. It
  does so when it starts afresh in place (a hand-over, a settings change),
  when it ends for being idle, and when it ends because a `sluice daemon`
  takes its place. A `HandOver` with `ends` names the daemon's program;
  `sluice host --stop` names none.
- Any other end leaves `kept` null: a signal, `sluice host --stop`, a kill,
  a power loss.
- An image that starts reads the file before its socket answers. Where
  `kept` is this boot it starts drained and writes `kept` null again.
  Otherwise it removes the file and takes checks.
- A start afresh that fails writes `kept` null again and stays drained.

The boot is the kernel's own name for it: `/proc/sys/kernel/random/boot_id`
on Linux, `kern.bootsessionuuid` by `libc::sysctlbyname` on macOS. Where it
cannot be read, `kept` stays null, so the host opens at the next start. A
boot time was the alternative; a corrected clock moves it.

Keeping a drained host process alive instead would need no `kept` for the
idle end, but breaks `an-idle-host-process-ends`.

### 4. The host process answers the wait with lines

`Request::Drain { close, wait, json }` and `Request::Undrain { json }` need
no repository. The host process answers a drain with the lines that change,
as it answers a command, and then its `output`. It reads the room again at
each change of the room, so a check that ends is said at once.

The list is the registry's entries and the parts held and not yet started.
Each line gives the repository's name, the branch, the place, whose check
it is and how long it has run. "None is left" is said only when both are
empty, read under the room's lock. A preview's command is an entry until
it ends; a preview that is up is none, and is listed apart from the
previews that each repository the host process holds keeps.

The client asks once with `close: true`. A hand-over closes the
connection, so the client reaches the host process again and asks with
`close: false`, which drains nothing. An answer from the same pid goes on
with the wait. Another pid, or none within the hand-over's wait, means the
process ended and its checks with it: the client says so and exits `3`. So
it never says "none is left" of checks that were cut, and never drains
again a host that a restart opened.

An open connection keeps an idle host process running, so a waiting drain
does too.

### 5. A drained host shows no free room

`HostRoom` gains `drained`, and `HostRoom::free` is nothing while it is
set. So the host that runs the queue counts no room of its own, and asks a
pool after the wait it has for any full host.

The sign of life of a drained host gives `drained: true`, leaves out
`allocation`, `holds` and `share`, and gives `bound` equal to `held`. An
older sluice already reads a sign of life with no `allocation` as a host
with no room, so no host waits for a newer version. The host still shows
its sign of life, still runs its rounds and still lands: only starts stop.

### 6. A waiting check asks the next host process

A `sluice exec` that waits for room fails today when the host process
stops. After a drain that is each agent that asked meanwhile, at the very
restart the drain was for. So when the host process stops while a
command's run waits for room, it answers `Answer::NotStarted` in place of
closing the connection. The client then reads `[daemon] managed`:

- where it is true, it says once `sluice: the host process restarts; this
  check waits for the next one`, tries to connect for three minutes, and
  sends the same request again. Three minutes covers the module's 75
  seconds to stop and 30 seconds to start. Past it, it fails with the words
  of a command that finds none;
- otherwise it fails as today, since a stop with no service is on purpose,
  and a new start would undo it.

An exec whose second run waits, the one for replays sluice holds no pass
for, starts over: its first run's checks replay from the runner's cache. A
command whose run has started ends with the host process, as before.

### 7. Where a person reads it

The room in `sluice overview --json` gives `drained`, the time, and the
host line ends with ` · drained`, printed then even with nothing running.
`hosts[]` gives `drained` from the sign of life.

### 8. The tests

The decisions are units: the room's, the file's rule at a start, the
drain's lines over a fake room, the client's answer to each end, the
lead's reading of a drained host. One end-to-end test runs the real
service's life: a check runs, the host is drained, the service is stopped
and started, and the check passed once. It stands in
`crates/sluice/tests/end_to_end/resident.rs` beside the resident's other
tests, in the `check-tools` tier, which no gate runs; its task runs it by
name.

No claim is proposed. The rule is in Boom already, and the rest is what
this change builds.

## Risks / Trade-offs

- **A drained host that nobody opens.** Its work waits. → Each waiting
  check, the host line and Ctrl-C's words name `sluice undrain`, and a
  restart opens the host.
- **`sluice drain` run inside `sluice exec` waits for itself.** → The page
  says to run it outside one.
- **A check that never ends holds the drain.** → Its own time limit ends
  it, as on any host; a `sluice exec -- <command>` has the branch's limit
  too.
- **A deploy that stops the service at once after the drain's exit.** A
  round may be landing. → A stop lets each round finish, as today.

## Migration Plan

A host process that has no `host/drained` takes checks, so nothing moves.
An older sluice's host process refuses `Request::Drain` as it refuses any
ask it does not know, but a newer command has it hand over first.
