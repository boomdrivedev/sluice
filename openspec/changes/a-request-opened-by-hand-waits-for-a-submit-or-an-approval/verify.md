# Verify

Read at 627704bed, against `bolt/sluice-next` at 7e81c1adf.

**Outcome: by reading, the work meets the change's specs, and nothing was found
to fall short. No test has a result from this stage: every test is owed.**

An instruction of 30 December 2026 moved every test run to the Mac Studio, on
the bolt's newest head, and has a verify stage judge by reading. What is red
there comes back as a fix.

## The checks

`sluice exec bolt/sluice-next` was started once, and this stage ended it by its
process ID before it finished, on that instruction. It has no verdict.

| Check | Outcome |
|---|---|
| `root:format`, `root:lint`, `root:specs`, `root:commits`, `root:changes`, `root:fence`, `nix:typecheck`, `plugin-sluice:validate` | Pass, before the run was ended; `root:lint`, `root:specs`, `root:fence` and `plugin-sluice:validate` from the cache |
| `core:test`, `fakes:test`, `forge:test`, `forge-fake:test` | Started, no result |
| Every other task of the gate, `root:licenses` among them | No result |
| `vale` over the guide, `commands.md` and `configuration.md` | No error and no warning |

Owed, on the Mac Studio:

- the whole gate, `#check-static` and `#check-fast`, which holds every test that
  `tasks.md` names but one;
- `a_branch_held_the_heads_its_reflog_names`, in the slow tiers, which no gate
  runs: `cargo nextest run -p sluice --features tools --test end_to_end
  a_branch_held_the_heads_its_reflog_names`.

## OpenSpec

Run with the version that `devenv.nix` pins, 1.14.3.

| Command | Outcome |
|---|---|
| `openspec instructions apply --change <change> --json` | `all_done`, 45 of 45 tasks |
| `openspec validate <change> --strict` | valid |

## The specs, by reading

Read whole: the change since the last report, 373315baa, and in `pulls.rs` the
word, intake, the group's taking, the read before a landing and the submit. The
reads of GitHub in `rest.rs` and the tests written before that report were not
read again. A function of each name that `tasks.md` gives is in the tree.

| Spec | Read as |
|---|---|
| `pull-request-intake` | Met |
| `pull-request-submit` | Met |
| `group-submit` | Met |
| `pull-request-status` | Met |
| `request-intake-host` | Met |
| `forge-reads` | Met |
| `worktrunk-submit` | Met |
| `plugin-setup` | Met |

What the last report found, and what came after it:

- **A held request out of draft, on a host that does not lead.** `pull_once`
  asks `unoffered` where the state is `waiting to be taken in by <host>`, and
  gives `waiting: the next submit` where the head has no word, which
  `standing` takes as not standing. The new test covers the three ways there,
  each before and after a submit.
- **One request that GitHub does not answer for.** `decide` goes on without
  what `withheld` names, and stops with nothing written where nothing else is
  queued, so the passes stand.
- **A landing written in an earlier round.** `perform_landing` asks before each
  push of it, and drops it where one of it may not land.
- **A submit with no request open.** `opening` compares the head with the
  remote's branch, and leases the push on what it read, or on the branch's
  absence.

The `BREAKING CHANGE:` footers that tasks 6.4, 6.6 and 6.7 ask for are on
fdefb13fe, dbb11df86 and 627704bed.
