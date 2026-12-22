# Design

## Context

`crates/sluice-core/src/text.rs` writes both landing messages:
`landing_message` for a landing through the queue, `beside_message` for
one beside it. `step.rs` calls each once, in `choose_landing` and
`choose_beside`, and those two calls make every landing commit sluice
writes; a take of a base into a branch that follows it is a submission
of that branch and lands by the same two.

Both functions hold the revision the claim asks for. `choose_landing`
reads `base` from `line.doc.base`, reads the landing's rules and
`[landing]` table there, and writes it as the intent's `from`.
`choose_beside` takes `base` and does the same. The branch then moves
from `from` or not at all
(`a-branch-moves-only-from-the-revision-it-expects@015722c9094d`), so a
commit that names `base` is never on the branch above another revision.

That `base`'s gate judged each submission holds as the code stands: a
candidate formed before a landing that changed the gate gets a run of
each check the new gate requires before it lands
(`a_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands`),
and a landing beside keeps the policy.

timber's reader (timber, `084353bd9`,
`crates/timber/src/profiles/landing/sluice/commit.rs`) takes the values
of the trailer `Sluice-Judged-At` by `%(trailers:key=…,valueonly,unfold)`.
Each must be the full id of a commit on the first-parent line below the
landing commit. Two values that differ, or one off that line, make the
landing unreadable.

## Goals / Non-Goals

**Goals:**

- The one name and form timber reads, on every landing commit.
- Nothing outside sluice can put a second value beside sluice's own.

**Non-Goals:**

- A field for the judging revision in the branch's records or a JSON
  document. The log's `landing` event and the intent hold it as `from`.

## Decisions

### 1. The trailer is `Sluice-Judged-At: <full commit id>`

It is the key timber's change names and reads, and its value is the
revision as `Rev` holds it, in full, as the covering result's revision is
written already. Alternatives: `Sluice-Gate` reads as a gate's name, and
`Sluice-Judged-By` says that a revision judges.

### 2. The caller passes `base`, never a commit's parent or a candidate's `on`

Both functions gain a parameter, `judged_at: &Rev`, and both callers
pass `base`. In a push of several, `parent` and `tip` are commits of the
push itself, which the claim names as a breach. A candidate's `on` is
the revision it is named on now, and equals `base` for each candidate of
the chain that lands; `base` is what the rules were read at and what the
branch is moved from, so it is the value that cannot drift from either.

### 3. It is the message's last line, after `Sluice-Result`

Git reads trailers from the last paragraph alone, which holds only
sluice's lines. The order of the lines there were stays, so a reader of
them by line reads what it read. It is also the place timber's own rig
writes it.

### 4. `Sluice-From` writes the agent's name on one line

The agent's name is `SLUICE_AGENT`'s value where it is set, which can
hold a line break. In `Sluice-From` such a name opens a line of the last
paragraph, and git 2.54 reads `Sluice-Judged-At: beef (unit/u)` from it
beside sluice's own, which timber then reads as unreadable. Both
functions write the name through `text::shown`, which makes each run of
control characters one space and which a person's lines use already. The
record keeps the name as given. A git branch's name holds no control
character, and a subject stands in an earlier paragraph, so neither
needs it, and a subject is still carried as written.

Alternative: refuse such a name at the submit. A submission recorded
before the refusal would still land with it, so the message must hold
either way.

### 5. The second of two landings beside names the first

Two docs submissions that land beside in two pushes, `D1` then `D2`: the
second push moves the branch from `D1`, so `D2` names `D1` as its judging
revision, and its `Sluice-Result` still names the covering result at the
last landing through the queue. The scenario "Two landings beside in a
row" and the assertion in
`two_landings_beside_in_a_row_both_land_with_the_combination` say that
`D2`'s whole message names no revision of `D1`; both are narrowed to
`Sluice-Result`, which is what they are about. In one push, an act's
docs, both name the revision before the push.

### 6. What proves it, and where

- What each message says: unit tests in `text.rs`.
- Which revision each landing names: `sluice-conformance`, over the
  fakes, whose revisions have parents and messages.
- That git reads it so: `the_local_refs_against_real_git` in
  `crates/sluice/tests/end_to_end/git.rs`, where the real git runs. It
  commits the messages that the two functions write, in place of the
  message typed in the test, and reads them with `git
  interpret-trailers --parse --no-divider`. Without `--no-divider`, that
  command takes a first line such as `--- x` as the end of the message;
  `git log`'s trailers, which timber reads, never do. The test is in the
  check-tools tier, which no gate runs, so its task runs it by name.

## Risks / Trade-offs

- [A reader that counts sluice's trailers or matches a whole message]
  → None in this repository but the tests the tasks name. crew reads
  `Sluice-Result`, and the e2e walk reads `Sluice-Submission`, each by
  key.
- [timber publishes under the judging revision as soon as a landing
  names one] → That is what its change is for, and it reads a landing
  that names none as before, so either may land first.
- [An intent written by an older sluice is landed by a newer one] → Its
  commit is made already and names no judging revision, which timber
  reads as naming none. No commit is written again for it.

## Migration Plan

None: the next landing after the host takes the new sluice carries the
trailer, and a return to an older sluice writes landings without it.
