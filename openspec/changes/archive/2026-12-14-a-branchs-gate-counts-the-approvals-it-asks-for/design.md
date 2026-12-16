# Design

## Context

A branch's gate is read by `Policy::parse` in
`crates/sluice-core/src/policy.rs` into `Rules`, whose `policy` is
`Promotion::Auto` or `Promotion::Manual` and whose `approvers` are member
ids, empty for any member of the drive. `awaiting_of` in
`crates/sluice-core/src/approvals.rs` asks `Approvals::approvers` for the
member ids that approved each queued head and holds a submission while
none of them counts. It gives a set of submission numbers, which the
round (`step.rs`), the forecast (`ops.rs`) and `Sluice::status` take.
`AwaitingApproval` in `ops.rs` carries a waiting submission to
`sluice status`, whose line `words::awaiting_approval` writes.

The decision this change builds is
`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`;
the requirements are in `specs/branch-gate/spec.md`. The seam already
gives every verified approver of an artifact, so the count needs no
change to `sluice-seams` or to the host's binding, which stays
`NoApprovals`.

## Goals / Non-Goals

**Goals:**

- One reading of a head's approvals serves the round, the forecast and
  the status, so the three never disagree on what waits.
- A file that reads today reads the same after the change.

**Non-Goals:**

- A bolt's own number of approvals, kept by Rollway. It waits on the
  same reader of Rollway's store as a bolt's own policy.

## Decisions

### D1. `approvals` is read into `Rules` and refused in three cases

`RulesForm` reads `approvals: Option<i64>`, and `Rules` gains
`approvals: usize`, 1 in `Rules::default()` and wherever a table writes
none. `Policy::parse` refuses, in this order, with `at` the table's
`[branches."<pattern>"]`:

1. `approvals` written under `Promotion::Auto`, written or by default:
   `{at} approvals is {n}, but its policy is "auto", which asks for no
   approval; set policy = "manual" or remove approvals`.
2. `approvals` less than 1: `{at} approvals is {n}; it must be at least 1`.
3. `approvers` not empty and `approvals` larger than the number of
   distinct member ids it names: `{at} approvals is {n}, more than the
   {k} approvers it names` (`approver` where `k` is 1).

`Policy::guarding` reads only `remote` and is unchanged.

- The auto refusal comes first, so a table under auto hears what is
  wrong with it, not that its number is too low.
- The bound counts distinct member ids rather than refusing an id named
  twice: a file that names an approver twice reads today, and a new
  refusal of it would stop that branch's landings on a host's update
  (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`).
  Not taken: refusing a repeated id, which is cleaner but breaks such a
  file.
- Not taken: reading `approvals` under auto with no warning, as
  `approvers` is read there. `approvers` under auto names who approves a
  bolt whose own policy is manual; the decision refuses a number on an
  auto gate.

### D2. One count gives each waiting submission and the approvers it has

`awaiting_of` and `awaiting_approval` return
`BTreeMap<u64, Vec<String>>`: each queued submission of a manual branch
that waits, with the approvers the gate counted for its head, distinct
and sorted. A submission leaves the map once its counted approvers
number `rules.approvals`. An auto branch gives an empty map, and a read
that fails is returned as its words, as today.

The round and the forecast take the map's keys as the set that
`order::order` and `Line::order` take; neither changes otherwise.
`Sluice::status` takes the map whole for D4.

- Counting distinct ids makes "one from each approver" hold whatever
  the seam returns: a reader that gives an approver's two approvals of a
  head as two entries still counts one.
- Not taken: a second function that counts for the status alone. Two
  readings of the approvals in one status could disagree with the round
  on what waits.

### D3. A landing that changes the number is read at the next round

The number is part of the gate read from the branch's current revision,
so a round counts against the revision it reads. Once a landing raises
the number, the next round's map holds a submission under test that has
fewer approvals, and the round drops its combination as it drops one
whose approver is no longer named. Nothing new is needed in `step.rs`:
`drop_withdrawn` and `choose_beside` already read the set.

### D4. The status gives the number and the approvers counted

`AwaitingApproval` gains `approvals: usize`, the number the gate asks
for, and `approved_by: Vec<String>`, the approvers counted so far. Where
the approvals cannot be read, every queued submission waits with
`approved_by` empty, and `approvals_unread` says why, as today. The
JSON gains the two fields beside `approvers`; no field is renamed.

`words::awaiting_approval` writes:

- where `approvals` is 1, the line of today:
  `#4 waits for an approval of abc1234 by one of member-7f3a, member-91c2`;
- otherwise `#4 waits for 2 approvals of abc1234 and has 1, by
  member-7f3a: 1 more from member-91c2, member-c044`. With no approval
  counted it says `and has none:`. The approvers still to come are the
  branch's approvers that `approved_by` does not hold, in the order the
  table names them, each once. Where the branch names none, it says
  `from any member of the drive`, or `from any other member of the
  drive` once one is counted.

Not taken: the new form for one approval too. The line of today needs
no count, and the site and the setup skill show it.

### D5. The draft documentation

The configuration reference gains this section after `### approvers`,
as written here. It is the setting's draft documentation, which the
person reads before the change is built, and that reading settles the
key's name, its values and its words
(`a-settings-names-are-settled-on-its-draft-documentation@0a38fb85ae53`).
The `policy` table's `"manual"` row says `once the approvals it asks
for name its head and its required checks pass`.

> ### `approvals`
>
> How many approvals a manual branch asks for before a submission is
> tested and lands: an integer of at least 1. The default is 1.
>
> | value | a submission is tested and lands once |
> |---|---|
> | none, or `1` | one approval of its head counts. |
> | `2` or more | that many approvals of its head count, each by a different approver. |
>
> ```toml
> [branches.main]
> require   = ["#check-static"]
> policy    = "manual"
> approvers = ["member-7f3a", "member-91c2", "member-c044"]
> approvals = 2
> ```
>
> Here each submission to `main` waits, untested, until two of the
> three approvers approve its head. An approver who approves the same
> head twice counts once. Without `approvers`, any members of the drive
> may give the approvals.
>
> sluice refuses:
>
> - `approvals` larger than the number of approvers the branch names,
>   each member ID counted once;
> - `approvals` less than 1;
> - `approvals` on a branch whose `policy` is `"auto"` or that writes no
>   `policy`: that branch asks for no approval.
>
> The number is read from the branch, as `policy` is, so a submission
> that changes `approvals` waits under the number it changes. When a
> landing raises the number, a submission under test with fewer
> approvals waits again, untested.
>
> `approvals` counts approvals in the drive. GitHub's approving reviews
> of a pull request are counted apart, by
> [`reviews`](#branchespatternpull_requests).

The status section of `commands.md`, `A submission waiting for an
approval`, gains the line of D4 for a branch that asks for two, and its
JSON fields `approvals` and `approved_by`.

## Risks / Trade-offs

- [A host on an earlier sluice refuses `approvals`, since `RulesForm`
  denies unknown keys, and refuses the branch alone.] → A repository
  writes `approvals` only once every host that lands on it runs a sluice
  that reads it, as it moved from `required` to `require`.
- [A landing that removes an approver can leave fewer approvers than
  `approvals`.] → The policy it writes is refused as any refused policy
  is, so the change that removes an approver lowers `approvals` with it.
- [Every submission to a manual branch still waits, since the host
  binds `NoApprovals`.] → The count is proved against `FakeApprovals`
  in the conformance suite, and holds once a reader of Rollway's store
  is bound.
- [Approvers named as teams change the bound from member ids to the
  members of teams.] → The change that names approvers as teams owns
  that bound; this change's bound is over the member ids a table names.
