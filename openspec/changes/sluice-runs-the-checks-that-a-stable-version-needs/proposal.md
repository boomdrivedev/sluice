# Proposal

## Why

Some checks are too slow for a merge, such as a tool's end-to-end tests. They
are wanted for one landed revision, when someone asks. sluice has the machines,
the claims and the signers to run a check, and no act that runs one outside a
merge (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
The person, 2026-12-22: "so that we could run high-quality, slower, heavier
tests when we needed to (but only when we needed to ...)".

## What Changes

- **`sluice check <revision> --check <name or tag>...`** asks for the named
  checks at a revision that the branch holds, named by a commit or a tag. A
  name that no task of that revision has is refused.
- **The ask is written to the branch's records**, as a submission is. The host
  that leads the branch starts the runs. With no host to lead it, the ask
  waits, and the answer says so.
- **The runs go where the branch's policy lets each check run**, by the claims
  and signers that a merge uses. Each result is signed and recorded under that
  revision.
- **Nothing runs twice.** A check asked for or running at the revision is
  joined, and one with a trusted pass there is answered from the record. A
  failed one runs again when asked again.
- **No merge waits for these checks.** They take room after the queue, are in
  no gate, count nothing toward `parallel` and blame no submission.
- **A check that no machine may run now** is answered as waiting, with why.
- **`--branch`** names the branch, and left out it is the repository's default
  branch. A caller that asks for a version made on a bolt gives it.
- **`--wait`** follows the checks to their end and exits by them, **`--timeout`**
  bounds that wait, and **`--json`** prints one document, whose form this change
  fixes below for the tools that read it.

sluice asks no one why. It reads no version, channel or policy of another tool,
and holds no clock for these checks.

### The `--json` answer

One document, on one line, its keys sorted. `examples/` holds one for each
state, spread over lines: [passed](examples/passed.json),
[failed](examples/failed.json), [running](examples/running.json) and
[waiting](examples/waiting.json).

| Key | What it holds |
|---|---|
| `branch` | The branch that holds the revision. |
| `revision` | The commit, whole, whatever the caller named it by. |
| `checks` | One entry for each check asked for, in the order asked. |
| `checks[].check` | The name or tag, as asked. |
| `checks[].tasks` | The tasks it has at the revision, sorted. The signed records name these and never a tag. |
| `checks[].state` | `passed`, `failed`, `running` or `waiting`, over its runs. |
| `checks[].why` | Why it waits or failed, in words. There for those two states alone. |
| `checks[].cause` | How it failed, as a word: see below. There for `failed` alone. |
| `checks[].runs` | One entry for each system that the policy asks the check on, or one entry where it names none. |

Each entry of `runs` has its own `state`, and:

| Key | What it holds | When it is there |
|---|---|---|
| `system` | The system, by the policy's name. | The policy names one. |
| `why` | Why this run waits or failed, in words. | `waiting`, `failed` |
| `cause` | How this run failed, as a word. | `failed` |
| `asked_at` | When it was asked for. | `waiting`, `running` |
| `started_at` | When it started. | `running` |
| `ended_at` | When its result was recorded, or it ended with none. | `passed`, `failed` |
| `took_ms` | How long its tasks took together, in milliseconds. | The runner gave it. |
| `pool` or `host` | The pool, or else the host, that has it or ran it. | A machine took it. |
| `signer` | Who signed the result, by the policy's name. | The result is signed. |
| `failed` | Each task that failed: its `task`, and its own `log` where one is kept. | `failed`, where a task did |
| `log` | Where what the run printed is kept: a path on `host`, or the address of the job in `pool`. | `failed`, where it is kept |
| `flaky` | `true`: a pass and a fail stand for one key of it. It can stand beside `passed`, as the branch's `flaky` says. | They do. |
| `replayed` | `true`: every result is the runner's replay of a trusted pass, and signed as a replay. | It is. |

A check is `failed` where any of its runs failed, else `running` where any
runs, else `waiting` where any waits, else `passed`. Its `why` and `cause` are
those of the first of its runs in that state.

A `cause` is one of three. `failed`: a task failed, and a signed record under
the revision says so. `time_limit`: the branch's time limit ended the run.
`no_result`: the run gave no result as often as sluice tries one again. The
last two can leave no signed record, so only this answer tells of them, while
the ask is among the last 20 that ended.

`passed` is by the signers that the branch's policy trusts. A caller that trusts
fewer reads `signer`, since sluice does not run again a check that it reads as
passed. A reader takes a key it does not know as nothing, and a state it does
not know as not passed. A refusal prints sluice's error document instead, and
exits `2`.

### Exits

| Exit | Meaning |
|---|---|
| `0` | Asked or answered; with `--wait`, every check passed. |
| `1` | With `--wait`, every check ended and one or more failed. |
| `2` | Refused: the revision, a name or the branch. Nothing was written. |
| `3` | sluice itself failed. |
| `5` | `--timeout` ran out. The checks go on. |
| `64` | The command line could not be read. |

Out of scope, and what each waits on:

- **Which checks a version needs, when to ask, and what a pass allows.** These
  are the caller's. timber's own change calls this act
  (`timber-asks-for-the-checks-that-a-channel-requires-of-a-version@be1b45b9d4e4`).
- **Which checks run where.** `[place]` and `systems_for` put a tool's heavy
  checks on a pool: one configuration chore for each tool, after this change.
- **Taking an ask back**, and showing asked checks in `sluice status` and the
  overview, which wait for a change that a need for them brings.
- **Mending the tests that fail on their first run.** This change deletes and
  skips none.

## Capabilities

### New Capabilities

- `asked-checks`: how named checks are asked for at a landed revision, where
  and when they run, what they leave, what the answer says, and what never
  waits for them.

### Modified Capabilities

None.

## Impact

- `crates/sluice-seams`: which tasks a name has at a revision, and a kind of
  room that comes after the queue's.
- `crates/sluice-core`: the asked checks in the branch's records, and the
  round's last step, which starts, reads and ends their runs.
- `crates/sluice`: `sluice check`, its request to `sluice host`, the host's
  room, and `sluice job`, which finds a claim on an asked run too.
- `crates/sluice-fakes`, `crates/sluice-conformance`: the fakes and scenarios.
- The site's commands, state and pools pages, and the two sluice skills.
- No new key of `.config/sluice.toml`, no new crate dependency, and no change
  to the form of a signed record. A branch's records gain one field.
