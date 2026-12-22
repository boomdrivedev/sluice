# Design

## Context

See proposal.md for why. What shapes the approach:

- `Policy::parse` and `Policy::rules_for` (`crates/sluice-core/src/policy.rs`) are the round's reading of a policy. `rules_for` finds a tie between two patterns only for the branch it is asked for.
- A round judges a combination by the gate at the branch's current revision (Boom `a-branchs-gate-is-read-from-its-current-revision@c1940f81ac81`). It never reads the combination's own policy.
- The verdict (`verdict.rs`) skips a given tag that no task answers for, since a tag whose tasks the work does not affect looks the same. That is the hole: a tag no task carries reads as passed.
- `tasks_of` in the moon profile returns a named task as itself, without checking that it exists.
- `start_run` in `step.rs` starts a combination's run both for a host and for a pool's job, which reaches it through `start_claimed`. The checkout is equipped and moon is first asked inside `Tests::start`, in the check profile.
- A pool's run job holds no key. The sign job runs none of the combination's code, and the leading host records the run's end. A run counts only through a signer the gate trusts (Boom `a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`).
- The hold on a key (`key_held`, spec `key-hold`) already leaves entries queued out of the chain, blames nobody and forms the other entries.
- The core names no forge and no runner; each seam is bound to a profile by name.

## Goals / Non-Goals

**Goals:**

- One function reads the policy for the check and for a round, so a policy the check passes is one the round reads.
- A tree is refused for what the tree holds, never for what the host lacks.
- A combination with a policy or a workflow sluice cannot read costs no checkout and no pool's job.

**Non-Goals:**

- Reading a workflow against what `sluice init actions` writes. `sluice forge check` does that for `main`, and the later change named in the proposal owns it in the gate. This repository's own `sluice.yml` differs from the template on purpose and passes this check.
- Checking the names in `[costs]`, `[place]` and `systems_for` against the task list. No gate rests on them.
- Checking what only a host can answer: a signer's key file, a remote, a credential, room.

## Decisions

### D1. The check has two readings, and each is made where it is cheapest

1. **The settings reading** needs only files of a revision: the policy and the workflows. It reads them with `Branch::read_file`, so it needs no checkout, no runner, no key and no network. The round makes it before it opens a combination's runs.
2. **The list reading** needs the task runner. It is made in the run's own checkout, once that is equipped for reading and before the runner plans or starts a task.

A combination passes the settings check when both pass. A user sees one check with one list of refusals.

Alternative: make both in the run. A policy that does not parse would then cost a pool's job, and the refusal would come from a job that holds no key. Alternative: make both on the leading host before the runs open. That would enter the repository's toolchain on the leader for every combination, and the leader may have no room, or be another system than the checks need.

### D2. `sluice-core` gets a module `settings`

`settings::read(branch, file, tests) -> SettingsRead`, where `file` gives a file of the tree and `tests` is the check seam for the workflows. The result is either the refusals, or the parsed policy with every gate's entries.

```rust
pub struct SettingsRefusal {
    pub file: String,           // ".config/sluice.toml", a workflow's path, or empty for the runner's words
    pub line: Option<usize>,
    pub gate: Option<String>,   // the [branches] pattern
    pub entry: Option<String>,  // the required check, or the key
    pub why: String,
}
```

The order of reading: the file is there; `Policy::parse` takes it; `rules_for(branch)` gives a table; each other table gives rules for a branch it governs (D3); then the workflows (D4). A failure to parse ends the reading, since nothing after it can be read. Every other refusal is gathered, so one refusal tells the sender everything.

The round's own `gate`, `policy_at` and `rules_at` call the same `Policy::parse` and `rules_for`. A test holds the two together: each policy text the tests of `policy.rs` refuse, the settings reading refuses in the same words.

### D3. One walk over all patterns finds ties and a branch for each table

`Policy::governed()` walks every `[branches]` pattern at once over the names they could match. A state is, for each pattern, the set of places reached in it; a step is one character: each literal character of any pattern, `/`, or one other character that stands for the rest, since `*` never crosses `/`. The walk is breadth first, so the first name it reaches in a state is a shortest one.

At each state it applies `table_for`'s own order: an exact name first, then the most literal characters. It gives:

- for each table, a shortest branch that the table governs, which `rules_for` is then asked for;
- for each two patterns that tie as the closest of some branch, those patterns and a shortest such branch.

A table that governs no branch has no gate to read. The walk stops at 100,000 states and refuses the policy, saying that its patterns are too many to compare, so no policy can hang a host.

Alternative: compare patterns two at a time. It refuses `release/a*` beside `release/*b` even where `release/a*b` settles every branch both match, which no round would refuse.

### D4. The workflows are read by the profile that launches into them

The check seam gains `workflows(pools, file) -> Vec<SettingsRefusal>`, with an answer of none by default. The check profile asks the launcher of each pool's kind; the GitHub launcher answers from a new function beside `run_inputs`, `run_of` and `job` in `profiles/github`, which hold what a round relies on:

| What the reading needs | What a round does with it |
|---|---|
| the file, as YAML, with `on.workflow_dispatch` | dispatches it |
| the inputs `claim`, `branch`, `combination`, `system`, `runner`, and no other required one | sends exactly these; GitHub refuses a dispatch that lacks a required input or names an unknown one |
| `run-name` that holds `inputs.claim` after `sluice ` | finds the run by that title |
| a step whose `uses` is sluice's action, at any ref | makes the claimed run |
| the sign job, by `workflows::sign_job()`, which needs the job with that step | reads the run as recorded only where that job succeeded |

The names come from the constants and functions the launcher uses, so a change to one changes both. The run job's name is not required: the launcher reads only the run's start time from it, and reads the job as queued without it. This repository's workflow names it `run` until each host runs a sluice that looks for `checks`.

`sluice.yml` and `sluice-pr.yml` in `.github/workflows` are read, where they are there and name the action, for YAML and a step that runs it. A pool on CodeBuild names no file of the tree and is not asked. The YAML is parsed by `yaml-rust2`, which the crate has.

### D5. The seam says which entries nothing gives

`Tests` gains one question, which each reading carries:

```rust
pub struct Listing { pub entries: Vec<String>, pub tests: Settings }
pub enum Listed {
    Given { missing: Vec<String> }, // entries no task gives
    Refused(String),                // the runner ran and refused to list, in its words
    NotAsked,                       // a command runner
}
```

- `RunRequest.listing: Option<Listing>`: the run's list reading. `Tests::start` fails with a typed `SettingsRefused { missing | refused }` when it does not pass, with nothing started.
- `Reading.listing: Option<Listing>`: read at the first pair's second revision, so landing beside enters one checkout, not two.
- `Tests::listed(at, listing)`: at a revision, in the same scratch checkout `tasks_of` makes. The leading host uses it in D7, D8 and D9.
- `Tests::listed_in(worktree, listing)`: in a worktree, as `kept_out` asks, for a submit.

The moon profile answers from `moon query tasks` with no filter: a tag is given where some task has it, a named task where its target is in the list. A task that moon keeps out of CI gives its check; `kept_out` refuses that case with its own words. `Refused` is moon exiting with a failure of its own on that query. A moon that cannot be started, is too old or is ended by a signal is a start that failed, as today.

The entries are those of **every** gate of the tree's policy, and `tests` is the tree's own `[tests]`. Where that equals the branch's, the list is read in the checkout as it is equipped for the run. Where it differs, the reading is entered by the tree's own first, and the run goes on under the branch's. A pool's `Entering` wrapper replaces the toolchain in both.

A new method on a trait with a default can be missed by a wrapper. `Entering` and the test host's `Roomed` forward each of them, and the task that adds them says so.

### D6. A refused combination is a failed candidate

- **From the settings reading**, before any run opens, the round writes the candidate `Failed` with one `FailedTask`: `task` is `settings check`, and a new optional field `settings` holds the refusals. The round then arranges the chain again, which blames through `blame` as for any failed candidate.
- **From the list reading**, `start_run` gets `SettingsRefused`, ends the run with the outcome `settings check` failed and `Ended.settings` holding the refusals, and releases the checkout. `judge` reads that as failed.

Neither writes a result under a check's key, so nothing is recorded that a later run could replay. `FailedTask.hash` is empty, so no set-aside or run again is offered.

The name `settings check` holds a space, which no runner's task or tag of a policy does, so it cannot be taken for a required check.

A refusal in a candidate that is not the first says nothing until each one ahead has a verdict, as now. `Failed` before a run is a state that no code wrote before; `judge` returns early for a candidate with no runs, and leaves it.

### D7. A pool's refusal is a report that the leading host confirms

The run job writes the refusals to `settings.json` in the directory it hands over, beside `why`. The sign job finds no report and signs nothing. Whoever records the run, the leading host or an older workflow's record step, ends it with `Ended.settings` and its outcomes undecided.

At its next round the leading host asks `Tests::listed` at the combination's revision. Where it reads a refusal too, it writes its own refusals and the run reads failed. Where it does not, or cannot, the run ends as a lost one does, so it counts toward the runs in a row and the bound ends it (Boom `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).

Why not take the pool's word: the run job holds no key, so its word is unsigned, and it would blame a sender. Why not have the sign job confirm: it runs none of the combination's code, and entering a toolchain does. The CodeBuild pool's `sign` and `record` read the same file.

### D8. The leading host reads which dropped checks to leave out

Before it opens a combination's runs, or the runs it lacks after a landing changed the gate, the leading host compares the branch's `require` with the one the combination's own policy gives the branch. For entries the tree drops, and only then, it asks `Tests::listed` at the combination's revision. Those that nothing gives go on the candidate as `not_asked`, and in the branch's log as a `not_asked` line, which the report reads once the candidate is gone.

Every reader of what a combination needs reads the gate less `not_asked`: `open_runs`, `lacking_runs`, `given_checks`, the report's NO_OUTCOME rows in `finish_run`, and `unsigned_checks` at the landing. One function gives that list, so none can differ. A run that holds no checks of its own means the whole gate today; it must mean the gate less `not_asked`.

A pool never decides it, since leaving a check out lets work land. Where the runner refuses the list, the candidate fails the settings check with its words. Where the runner cannot be started, the candidate opens no run this round and is read again at the next, and the host's failure to start is kept as any other.

### D9. A branch that already names a check nothing gives holds

When a list reading's only refusals are missing entries, the round takes the ones that some gate of the policy at the branch's revision also requires under the same pattern, and asks `Tests::listed` there. Where the branch's tree gives none of them either, and nothing else is refused, the combination blames nobody. A runner that refuses to list the branch's own tasks counts as giving none.

The branch's record keeps `gate_held { entries: [{gate, entry, line}], at, ids, since }`, modelled on `key_held`:

- the candidate is `NotPassed`, and `arrange` leaves `ids`, and what comes after them, out of the chain beside those `key_held` holds;
- each other entry is formed and read once. One that fails the same way joins `ids`; one whose tree gives the check or drops the entry passes the check, and lands;
- at each round where the branch's revision differs from `at`, the round reads the branch's policy and list again. The hold ends when no entry of it is left ungiven, or when `ids` empties. Where only some are left, the hold keeps those;
- the log gets `gate_held` and `gate_hold_ended`, and `sluice status` one line and the JSON field.

A mending entry that sits behind a held one is formed without it, so it lands first.

Only a check nothing gives holds a branch. Any other fault the branch already has, such as two patterns that tie, blames the first submission that leaves it so. Its sender is told the file and why, and can mend it in the same work; the claim allows no other failure to hold a branch.

Alternative: hold as soon as the branch's own revision is so, with nothing queued. It would read the task list at each revision of each branch to say what no submission has yet met.

### D10. A submit checks the head it submits

`check_settings(session, head, branch, tip)` stands beside `check_kept_out` and is called where that is: `submit_group`, and `submit_pull` and `submit_pull_group` through `pulls.rs`, before anything is pushed. It makes the settings reading at the head, then `listed_in` in the worktree. A submit refuses a worktree with uncommitted work before this, so the two read one tree.

It returns `SubmitRefusal::Settings`, exit 2, with each refusal and whether the head lacks the branch's revision. Missing entries that the branch's own revision lacks too are D9's: the submission is taken with a warning. `Tests::listed` at the tip is asked only then. A session with no worktree, or whose worktree is not at the head it submits, as one on a branch sluice lands on that is behind its remote, gets the settings reading alone. The check runs before `check_kept_out`, whose reading needs a policy.

The worktree's head may be older than the branch, so a tree can fail for a table or a task that has landed since. The words then say to take the branch in.

### D11. Beside the queue

`read_beside` makes the settings reading on `on_tip`, the tree the work makes on the branch, and gives `listing` to `Tests::reads`. A refusal of either returns `Read::Chain`. The work is then blamed or held by its combination, so there is one path that blames.

The trees of the combinations under test that will carry the work are not read again: no required check reads the work there, and the work passed on the branch.

## Risks / Trade-offs

- [The list reading adds one `moon query tasks` to each run] → It is made in the checkout that is equipped already, and where the run's plan asks for all tasks the profile reads one answer for both.
- [A host's sluice and a pool's sluice differ in version, so one passes a tree the other refuses] → The host makes the settings reading for every combination, and confirms a pool's refusal. A pool too old to make the list reading leaves the hole open there until its action moves.
- [A repository that takes this version up has a required tag with no task today] → Its branch holds and names the entry; nobody is blamed. Each `require` entry in the moon repositories of the family matches a task today.
- [A hand-written workflow does what a round needs in a way the reading does not know] → The reading asks only for what the launcher itself looks up, and it is tested on this repository's own `sluice.yml`.
- [`moon query tasks` fails on a host for a cause the tree does not hold, such as a plugin moon could not download] → moon exits as it does for a bad project file, so the submission is blamed with moon's words. The words name the cause, and the same head can be submitted again.
- [Tests of the engine whose worlds require a check no task gives] → They now hold. The fake runner's list is its world's tasks, and each such test gives its world the task it names.

## Migration Plan

1. Hosts take the release up as any other. The new record fields are optional: an older sluice reading the records ignores them and re-forms a held entry as a waiting one.
2. A pool takes it up when its action's release moves. No repository changes a file.
3. Going back is running the older release. A `gate_held` left in a record holds nothing there.
