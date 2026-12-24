# Proposal

## Why

`sluice check` is the only way to learn where a named check stands at a landed
revision, and it asks for the check as it answers: one that never ran starts,
and one that failed runs again. A tool or a person that only wants to know has
no command to use.

## What Changes

- **`sluice check <revision> --check <name>... --status`** says where each named
  check stands at that revision: passed, failed, running, waiting and why, or
  not asked.
- **It is a read** (`a-read-of-sluice-changes-nothing@0da3064ddbf7`). It asks for
  no check, writes nothing, opens no run, starts no host process and asks no
  remote. Where no `sluice host` answers, it says so and exits `3`.
- **It answers from the records alone**, and runs no task runner. A task with a
  trusted pass or fail at the revision reads passed or failed, though nobody
  asked for it. The tasks of a tag are known only once the tag was asked for
  there, so a tag that never was reads as not asked.
- **`--branch` and `--json`** go with it as they go with `sluice check`.
  `--wait` and `--timeout` do not.

`sluice check` without `--status` does what it does today
(`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).

### The `--json` answer

The document is that of `sluice check --json`, key for key, with one more value
of `state`, for a check and for each entry of its `runs`:

| `state` | What it says |
|---|---|
| `not_asked` | No result of the check counts at the revision, and no ask for it stands. |

A check is `failed` where any of its runs failed, else `running`, else
`waiting`, else `not_asked` where any run is, else `passed`. An entry that is
`not_asked` holds its `state`, and its `system` where the policy names one. It
has no `why`. `tasks` is empty for a tag that was never asked for there. The
example, spread over lines:

```json
{
  "branch": "main",
  "checks": [
    {
      "check": "#check-e2e",
      "runs": [
        {
          "state": "not_asked",
          "system": "linux-x64"
        }
      ],
      "state": "not_asked",
      "tasks": []
    }
  ],
  "revision": "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018"
}
```

### Exits

| Exit | Meaning |
|---|---|
| `0` | Answered, wherever the checks stand. |
| `2` | Refused: the branch does not hold the revision, or sluice runs no check for the branch. |
| `3` | No `sluice host` answers, or sluice itself failed. |
| `64` | `--wait` or `--timeout` beside `--status`, no `--check`, or a line sluice cannot read. |

Out of scope, and what each waits on:

- **A tool that shows these states**, such as timber's status. That is the
  tool's own change, which waits for a release of sluice with this one.
- **Asked checks in `sluice status` and the overview**, and taking an ask back.
  Each waits for a change that a need for it brings.
- **Telling a name that no task has from a check not asked for.** Only the
  runner knows, and a status does not ask it. `sluice check` refuses such a name.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `asked-checks`: a status of named checks, which asks for none; the state
  `not_asked`; and a revision read on the host alone for a status.
- `host-clients`: `sluice check --status` is one of the reads that start no
  `sluice host`.

## Impact

- `crates/sluice-core`: where a check stands, read with no ask behind it.
- `crates/sluice-seams` and its implementations: the commit that a revision
  names, read on the host with no fetch.
- `crates/sluice`: the flag, and a read request of its own to `sluice host`.
- `crates/sluice-fakes`, `crates/sluice-conformance`: the fakes and scenarios.
- The site's commands page and the `using-sluice` skill.
- No new key of `.config/sluice.toml`, no new dependency, and no change to a
  record.
