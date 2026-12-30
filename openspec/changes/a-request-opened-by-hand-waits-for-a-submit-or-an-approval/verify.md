# Verify

Read at 592e8887e, against `bolt/sluice-next` at 7e81c1adf.

**Outcome: the work falls short in one requirement, so the change is not
archived.** The gate's checks did not run and are owed.

## Found

### The setup requirement names a command that the skill tells nobody to keep

`specs/plugin-setup/spec.md`, "The setup says requests opened by hand need
sluice running", says that the setup skill SHALL say that `sluice run` must be
kept going. Its scenario "Keeping sluice running" says that the skill "tells
the user to keep `sluice run` going, and that sluice starts no service itself".

The skill says neither. `plugins/sluice/skills/setting-up-sluice/SKILL.md`,
lines 343 to 346, says that sluice's host process takes the request in while it
runs, that any command of sluice's there starts it, and that `sluice step
<branch>` takes the requests in at once. `references/profiles/pull-requests.md`,
"Who notices them", says the same. The skill is right: fae16f091 made the skills
"tell no one to keep sluice run going (135; principle 11)". The main spec kept
the older text, and this change's delta restates it.

What to do: in the delta, state what the skill says, and leave the skill as it
is. The requirement keeps its heading, since a MODIFIED requirement is matched
by it, unless the delta renames it under `## RENAMED Requirements`.

## The checks

| Check | Outcome |
|---|---|
| `sluice exec bolt/sluice-next` | Not run. It was started once, waited for room on a full host, and was ended by its own process ID, exit 143, before any check started. An instruction of 30 December 2026 moved test runs to the Mac Studio. |
| Format, lint, type check and tests of the crates | Not run here. |

Owed, on the bolt's newest head: the whole gate, `#check-static` and
`#check-fast`, which holds each test that `tasks.md` names. No result below
rests on a test that ran in this stage.

## OpenSpec

Run with the version that `devenv.nix` pins, 1.14.3.

| Command | Outcome |
|---|---|
| `openspec instructions apply --change <change> --json` | `all_done`, 27 of 27 tasks |
| `openspec validate <change> --strict` | valid |
| `openspec archive` | not run, for what is found above |

## The specs, by reading

Judged from the code, the tests and the documents. Each test that `tasks.md`
names is in the tree.

| Spec | Read as |
|---|---|
| `pull-request-intake` | Met. `judge_ready`, `submitted_word`, `approved_word` and `why_left` in `pulls.rs` follow the design's decisions 3 and 4. |
| `pull-request-submit` | Met. `opening` asks `lacks_head` of every head before the first edit or push, and the push carries the request's head as its lease. |
| `group-submit` | Met. Each record is posted with `offers` false, then true once every condition holds, and is taken back where the act ends short. |
| `pull-request-status` | Met. `Way` gives the words of the check and of the comment. |
| `request-intake-host` | Met. |
| `forge-reads` | Met. One query reads the requests that wait for a word. |
| `worktrunk-submit` | Met. `standing` submits a request that waits for a word or was withdrawn. |
| `plugin-setup` | "The setup says what stays the same and who lands" is met. "The setup says requests opened by hand need sluice running" is not. |

`vale`, over the three pages of the site that tasks 6.1 and 6.2 name, gives no
error and no warning. The `BREAKING CHANGE:` footer that task 6.4 asks for is on
fdefb13fe.
