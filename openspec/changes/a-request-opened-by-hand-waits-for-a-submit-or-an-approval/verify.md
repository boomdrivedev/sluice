# Verify

Read at 8a20d15ea, against `bolt/sluice-next` at 7e81c1adf.

**Outcome: the work falls short of `worktrunk-submit` and, through
`wt submit`, of `pull-request-submit`, so the change is not archived.** The
gate and every test are owed: none ran in this stage.

## Found

All three are in how `sluice submit --status --json` says whether a pull
request has a word, which `wt submit` reads before it submits or follows.
They were found by reading the code, not by a test that ran.

### 1. An offered request does not stand while sluice's check is out of date

The delta of `worktrunk-submit` says that a request stands "on every host",
"offered or approved", "taken in yet or not". `pull_once` in
`crates/sluice/src/lib.rs`, lines 7786 to 7806, asks `unoffered` only where
the title does not begin `waiting: needs a submit`. Where it does, it takes
the title's word, and `standing` in
`crates/sluice/src/profiles/worktrunk/mod.rs`, line 468, answers `Nothing`.

The title is sluice's check as the host that leads the branch last posted it.
So: host `b` leads `main` and posted `waiting: needs a submit or an approval`
on a request opened by hand; an agent on host `a` runs
`wt submit main --no-wait`, which offers the head; it runs again before `b`'s
next pass. The run submits again, where it must follow. Run again without
`--priority`, it also writes the record at priority 0 over the one named. An
approval given since `b`'s last pass is missed in the same way.

`a_request_with_no_word_does_not_stand` in
`crates/sluice/tests/in_process/requests.rs` asserts the right answer at line
3145. By reading, it fails there in its case of `b` leading with no `reviews`:
`b`'s step posted that title, and nothing changes it before the assertion.

What to do: read whether the head has a word also where the title says that it
has none, and take the missing word out of the state where it has one.

### 2. `wt submit` fails on a head that this host lacks, in place of the refusal

`unoffered` in `crates/sluice/src/profiles/github/pulls.rs`, line 4595, reads
the policy at the request's head with `rules_in_force` and does not fetch that
head first. `lands_on`, which intake uses, fetches it. Where the host lacks the
commit, the read is an error, `sluice submit --status --json` fails, and
`wt submit` exits with an internal error, saying that it could not read
whether a submission stands.

So in the scenario "Another's commit on the branch", where another person
pushed `Fix the lock`, `wt submit main --no-wait` does not exit 2 naming that
commit. It happens on a host that does not lead the branch, for a request out
of draft whose check is not posted yet, or reads `waiting: needs 1 review`,
which lasts until somebody approves. `sluice submit` itself refuses as it must.

`a_submit_that_lacks_the_requests_head_is_refused_and_pushes_nothing` runs
`sluice submit` alone, on the host that leads, so it does not show this.

What to do: fetch the head before its policy is read, or read no word for a
request whose head is not the one a submit would send. A test reads the status
on a host that lacks the head.

### 3. A held request that is out of draft stands on the host that leads

The delta says that one sent back "SHALL be submitted", and the main spec's
"A pull request sent back stands nowhere on any host" says the same of one
held for the next submit. `UNOFFERED` in `worktrunk/mod.rs`, line 411, does not
hold `waiting: the next submit`. A withdrawn request that sluice's app opened
reads so while it is out of draft where GitHub refused the draft mark, or where
a person marked it ready and no pass has read it since. `wt submit` then
follows it, and nothing takes it in. One blamed or in conflict is not affected:
its outcome answers first.

What to do: a state that begins `waiting: the next submit` does not stand. The
other host's `waiting to be taken in by <host>` keeps standing.

## The checks

| Check | Outcome |
|---|---|
| `sluice exec bolt/sluice-next`, the gate | Not run. An instruction of 30 December 2026 moved every test run to the Mac Studio. |
| `sluice exec bolt/sluice-next -- moon run root:lint`, clippy over every target, tests among them | Pass, answered from an earlier pass over the same inputs. `root:fence`, which it depends on, too. |
| `treefmt --ci` | Pass, no file changed |
| `sh check-changes.sh` | Pass: each open change is valid and archives to valid specs |
| `vale` over the three pages that tasks 6.1 and 6.2 name | No error and no warning |

Owed, on the bolt's newest head: the whole gate, `#check-static` and
`#check-fast`, which holds each test that `tasks.md` names.

## OpenSpec

Run with the version that `devenv.nix` pins, 1.14.3.

| Command | Outcome |
|---|---|
| `openspec instructions apply --change <change> --json` | `all_done`, 28 of 28 tasks |
| `openspec validate <change> --strict` | valid |
| `openspec archive` | not run, for what is found above |

## The specs, by reading

Each test that `tasks.md` names is in the tree.

| Spec | Read as |
|---|---|
| `pull-request-intake` | Met |
| `pull-request-submit` | Met by `sluice submit`. "Another's commit on the branch" is not met by `wt submit` in the case of 2. |
| `group-submit` | Met |
| `pull-request-status` | Met |
| `request-intake-host` | Met |
| `forge-reads` | Met |
| `worktrunk-submit` | Not met, by 1 and 3 |
| `plugin-setup` | Met. The skill says what the delta says of the host process, and tells nobody to keep `sluice run` going. |

The `BREAKING CHANGE:` footer that task 6.4 asks for is on fdefb13fe.
