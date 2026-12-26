# Proposal

## Why

Today a round of sluice locks a branch, reads its record, decides, and calls Git and the forge, all in one. So a slow push holds the queue, a stop in the middle leaves a state that the next round has to guess at, and the record lives in files, in Git refs and in a store at once. The person decided on 25 December 2026 that one agent builds the whole rework on one branch, beside Flume's, with one review and one merge.

## What Changes

The brief is `sluice-fixes/rebuild/one-agent-brief.md`, and the design is `sluice-fixes/whole-design/`, both under the trackers folder that design.md names. The parts keep the brief's letters.

- **A. One function decides.** Each request to a branch, and each result that comes back, goes through one queue of that branch and one function, which gives a change or a refusal. Merges, tests, pushes and posts run beside it as acts, each with a limit, a begin and an end. The part also answers three cases of a fault in a branch's own settings, and says a signal of telemetry that cannot be sent.
- **B. A pool's signed result comes as its workflow run's artifact.** **BREAKING**: a pool's jobs no longer read or write a branch's record, and each repository runs `sluice init actions` again.
- **C2. Listeners are told of every change**, so Flume asks nothing at a settle.
- **E. Each decision is an event in the store.** **BREAKING**: the record leaves the files and refs that hold it today.
- **L. A ref on the remote stops a late push** of a host that lost the lead.
- **K. Each landing goes into the branches that follow**, by the host that leads each.
- **N. A taken name** is freed by moving the old branch aside.
- **Z. No record in files or refs.** **BREAKING**: this version starts with no state, and several hosts share a queue only through a drive that syncs, no longer through a forge alone.

The change also takes in two pieces of finished work: `bolt/sluice-reads-its-own-settings-in-each-tree` at 5bf992bb0, and the push of a head or a combination only when another computer needs it, at 7cbcb0436. Its first commit of code gives each crate one program of integration tests.

Each point of the parts is a requirement here, and each requirement that a part replaces is changed or removed here.

### Out of scope

Each of these is a later piece of its own, and nothing here waits on it:

- Approvals and gates in the store, quarantine, tiers, the push that ends a run, the plain names of settings, the signed test result, and archives by place.
- Keeping a check from its host's keys and credentials (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`), which waits on the unit `a-check-never-reaches-its-hosts-credentials`. It holds point PRF-25 and the two points on a provider's machine and on the user that a check runs as.
- A host that signs no pass because it cannot confine a check, which waits on the same unit: Timber and weir name no executor yet.
- The saving of a place's unfinished commits on the remote, and their fetch by another host, at flume's asking.
- A change that is refused only for a fault that it brings to its branch's settings.
- A rule over a branch and its base decided in the base's queue, by an ask and an answer (`sluice-host-decides-each-branchs-events-in-turn@32835848068d`), which waits on events that version 8 of the store does not have. It is point DEC-13.
- An ask to a branch's queue that a member makes on the page, which is point DEC-10. The asks for a preview are another thing, and work as they do today.
- Flume's half of the subscription.
- The proof on two computers of one drive, and on one computer with GitHub Actions and no account, which comes after the merge and before a computer takes the version.
- Timber's reading of a version's results from the new place, which waits on the form of the answer that part C2 fixes.
- sluice-action's side of the hand-over, which waits on the file that part B writes.

This change waits on the published set of the store's new version before its merge.

## Capabilities

### New Capabilities

- `branch-decisions`: decides each request to a branch, and each result that comes back, in one queue for that branch and by one function, so that every change of the branch has one place that made it and one reason.
- `outside-acts`: runs each merge, test, push and post beside the branch's queue, with a time limit and a recorded begin and end, so that no slow call holds a queue and no crash repeats an effect or loses one.
- `landing-proof`: states what proves a required check at a landing, so that a branch moves only on results its gate trusts and missing proof never reads as a pass.
- `submission-end`: says when a submission is finished and what its submitter can still do with it, so that finished work leaves the queue and unfinished work never gets lost there.
- `gate-mend`: lets a branch whose own settings hold a fault get its mend, and says the way out where no queue can land one.
- `signer-trust`: says whose results a branch's gate trusts, with a remote and without one, so that a name or a row in a store never stands for a signature.
- `pool-hand-over`: brings the signed result of a pool's run to the host that leads the branch as an artifact of its workflow run, with no job that both runs code of the branch and holds a credential that writes.
- `pool-choice`: chooses which host or pool takes each run, so that a team's own hosts are used first and a pool costs only what they cannot take.
- `owed-deliveries`: keeps each outcome owed to the work that it is about until its reader confirms it, through a stopped host and a failed commit.
- `listener-feed`: tells each listener the whole state of what it names and then every change, so that no listener asks again on a clock.
- `branch-reads`: answers each read from the host's own copy at once and says how old it is, so that no read waits for a run, a remote or another host.
- `decision-events`: keeps each decision of a branch as one event in the store of the drive, with what it was decided on, so that two decisions from one state never both stand.
- `run-records`: says when a run is claimed, by whom, and which results of it stand, so that a run's result counts once and never after its claim lapsed.
- `submission-numbers`: gives each submission a number that a person can say, from one count for each repository in a drive, and refuses a number that names two.
- `failed-check-output`: keeps what a failed check printed where its submitter can read it through sluice, for as long as someone may still mend the failure.
- `branch-lead`: has one host at a time advance a branch, and lets the remote refuse the late push of a host that lost the lead.
- `landing-takes`: takes each landing into the branches that follow the landed one, by the host that leads each of them and with as few calls to the remote as it can.
- `taken-branch-names`: frees the name of a branch that an ended piece of work still holds, with every commit of it kept.
- `record-start`: starts the record of a repository in its drive's store with nothing carried over, and keeps an older sluice from writing beside it.

### Modified Capabilities

- `telemetry`: a signal whose exporter cannot be built is said in one line on stderr.

## Impact

- **Code**: `sluice-core` gains `machine/` and loses the deciding code of `step.rs`, `ops.rs`, `takes.rs` and `owed.rs`. sluice host runs weir's queues in place of its passes. The profiles that keep records in files and refs go. `sluice-store` takes the new version of the store.
- **Dependencies**: a newer weir, with `weir-decide` and the queues of `weir-resident`; the new version of sluice's store in the published schemas.
- **Other tools**: Flume (the subscription, a taken name), sluice-action (the hand-over), timber (the results of a version), Boomdrive Cloud (the store's new version).
- **People**: the reset by hand that the version's notes give, `sluice init actions` in each repository with a pool, and new pages, help and skills.
