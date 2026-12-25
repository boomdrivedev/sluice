# Design

## Context

See proposal.md for why. The ruling this builds is boomdrive-design's of 2026-12-23, `trackers/sluice-fixes/ruling-the-settings-check-refuses-only-what-a-change-brings.md`, with its addition of 2026-12-25 on a pool's workflow. What shapes the approach:

- `settings::read` (`crates/sluice-core/src/settings.rs`) reads one tree. `Sluice::settings_at` (`lib.rs`) keeps each reading by revision and branch. It is asked by the submit (`check_settings` in `ops.rs`, which `pulls.rs` calls too), by each round (`read_gate`, `refusals_at` and `refused_dispatch` in `step/settings_check.rs`), by the work beside the queue (`read_beside`) and by the start of a run (`start_run`), a pool's job among them.
- Each of those has the branch's current revision at hand: the submit's `tip`, the records' `doc.base`, `StartFrom::base`.
- The submit reads the head as it stands in its worktree. Each other reads a tree that holds the branch's landings already, since it was formed on them. So a head cut before a landing holds files that the branch held then and holds no more.
- `Sluice::follows` (`takes.rs`) names the branch that a branch follows, from the records and revisions as the host holds them, and asks no remote.
- `part_refusals` parts a check nothing gives, and a setup sluice does not know, from the tree's own faults. Such a fault makes the branch wait. A fault of this change makes nothing wait, so it does not pass through there.
- `workflows::read(had, wants)` compares a file with a text, each room's lines and `packages: write` aside, and tells a room whose lines leave their job.
- An older sluice named the run job `run`, installed itself with no action, and named what it needs otherwise: `crates/sluice/tests/profiles/github/earlier-sluice.yml` is such a file, and `earlier-sluice-pr.yml` its companion.

## Goals / Non-Goals

**Goals:**

- One comparison, with one answer to "has this landed", for each refusal that a newer sluice could bring to an unchanged tree.
- A refusal that is passed over leaves no trace: no wait, no warning and no word in a report.

**Non-Goals:**

- To tell a repository that its workflows are older than its sluice. `sluice forge check` and `sluice init actions` say so already.
- To soften a tree with no readable gate, a check that no task gives, or a policy, or a key of one, that this sluice cannot read. They are no rules of a release, and stay as they are (D10).

## Decisions

### D1. The reading is given what has landed

`settings::read` takes the landed trees beside the tree: the branch's own current revision, at a submit the revision the head was cut from (D9), then the followed branch's current one. It reads each one's policy by the same `Policy::read`; one that is missing or does not parse has no pools and no gaps. The check seam gets them in the same form as the tree:

```rust
pub struct WorkflowsOf<'a> {
    pub tree: TreeRead<'a>,
    /// The branch's own current revision, where it has one.
    pub own: Option<TreeRead<'a>>,
    /// The branch's own revision that a submitted head was cut from.
    pub cut_from: Option<TreeRead<'a>>,
    /// That of the branch it follows, where the host can read it.
    pub followed: Option<TreeRead<'a>>,
}
pub struct TreeRead<'a> {
    pub pools: Vec<PoolRead>,
    pub tree: &'a dyn Tree,
}
```

`Tree` keeps `file` alone. `Tree::names`, `Branch::names_in` and `WorkflowsOf::tests` go with what read by them.

`settings_at(branch, rev, own, cut_from)` takes the branch's current revision, `None` where the branch has none, and the one of D9, `None` but at a submit. It finds the followed branch's by `follows` and the branch seam's `held`. An error of either is a followed branch that cannot be read: logged at debug, and passed. The kept readings are keyed by the tree's revision, the branch and each landed revision, so none outlives a move of one, and a round never takes a submit's reading for its own.

Alternative: part the refusals afterwards, as `part_refusals` does. A refusal holds words and a line, which say too little to tell one fault from another. Alternative: compare with the revision that the combination was formed on. In a chain that is a combination that has not landed.

### D2. What "the same file" is

One function in `workflows.rs`, over `own_steps`, says whether `had` is `landed` but for the repository's own:

- equal bytes are the same, whatever they hold, and so are two files that are both missing;
- else `had` is read by `own_steps::read` against `landed` with its rooms emptied and its own line taken out, and is the same where that says `AsWritten`;
- the layout is made from `landed`: the run job is the job that holds its room, by the name it has there. `job_of`, which reads `run` as `checks`, is for carrying steps over and does not serve here;
- a landed file with no room, or one that is not YAML, is the same by its bytes alone.

`Leaves` is no sameness, so a step that leaves its job in an older file is refused, by that line.

### D3. The form of the two workflows

For each of the two files that the tree holds to the form, as `readable.rs` decides it today (a GitHub pool names `sluice.yml`, else the file names the action), it is passed where some landed revision:

1. holds that file to the form too, by the same test;
2. has the same file (D2);
3. has the same text for it from `pool_of(policy).files()`, or the same words where `pool_of` refuses.

Else it is read as now, against what this sluice writes from the tree's policy. Point 1 is this design's own: without it, a pool added to a policy that had none would pass with no `sluice-pr.yml`, since both trees lack it and the text for `[systems]` can be the same. Such a submission edits the settings that the file is written from.

A file that is not YAML and is not passed is refused once, by the form, with the line it breaks at. Where a pool names it, that refusal takes the place of the pool's.

### D4. A pool's workflow

The refusals of `of_a_pool`, a missing file and one that is not YAML are passed for a pool where a revision of the branch's own, `own` or `cut_from`, has a GitHub pool that names the same path, and the file is the same (D2). A pool whose table names no workflow that sluice can read is passed where such a revision has the same table under the same name. `WorkflowsOf` so tells the branch's own trees from the followed one's.

The followed branch counts for nothing here, as the ruling has it: a take that brings a broken workflow into a branch that holds a working one makes it unreadable there, and is refused.

A submission so passed lands by its hosts. Where only that pool may run its checks, the run could not start, which blames no one, as today.

### D5. A gap is a gate, a check and a system

`untrusted` becomes two steps. `gaps(policy)` gives each check that no trusted signer can give, as its gate's pattern, the check as `require` names it and the system or none, with the signers that could. The refusals are made from the tree's gaps less those of each landed policy, grouped as now by system and signers. So a comment, another table or another check's gap brings no old gap back.

The search over `policy.pools` for a pool that the gate does not trust goes, with the `told` signers that kept the second refusal quiet. A check sent only to such a pool is a gap, and its refusal names the signers that could give it.

### D6. The steps' reading leaves whole

`profiles/github/steps.rs`, `Moon::starts`, `starts` in `checks.rs`, the `shlex` dependency and the guide's section and table go. `timber` takes the list and the reading of a script from this repository's `3f182c19f`, so nothing is kept here for it.

### D7. A pool's job

`past_rules` stays: a job passes over each refusal that has a rule. A pool's workflow it compares with `StartFrom::base`, the branch's own revision, as the hosts do.

### D8. The words

Each refusal of the form ends by naming the command, and `SettingsRefusal`'s `Display` adds the version already. Three of them do not name `--force` today:

| Refused for | It ends with |
|---|---|
| a missing file | `sluice init actions writes it`, as now |
| a line that differs | `sluice init actions --force writes it again and keeps your own steps`, as now |
| a file that is not YAML | the same |
| own steps that leave their job | `move it between that job's # sluice: lines; sluice init actions --force then writes the rest again` |
| a policy the command refuses | the command's words, then `once that is mended, sluice init actions --force writes it again` |

### D9. A submit counts where its head was cut

`check_settings` alone, which `pulls.rs` calls too, gives `settings_at` a `cut_from`: the branch seam's `merge_base(head, tip)`. It is `None` where that is the tip itself, where the two share no commit, and where the seam errors, which is logged at debug and passed, so no submit that is taken today fails for it. D3, D4 and D5 treat it as they treat `own`: D3 and D5 as one more landed tree, D4 as one more of the branch's own.

The combination that the queue forms holds the branch's file wherever the head left it alone, and a round judges that with the current revisions. So the submit passes nothing that a round does not read again.

`cut_from` covers the branch that the work lands on, and not the followed one. A head that took an older `main` in brings that file into the combination, where a round refuses it.

Alternative: read the combination of the head and the tip, formed at the submit. Its lines and files are not those of the worktree that the refusal tells an agent to mend, the task runner lists the worktree's tasks and not the combination's, and a head that conflicts has none. Alternative: leave the refusal, since taking the branch in mends it. Then a repository that merged under an older sluice has its open work refused for a file that no one of it touched, which the brief rules out.

### D10. Only the branch's own current revision makes work wait

A required check that no task gives, and a setup that this sluice does not know, are parted by `part_refusals`, which reads the branch's tip alone. `cut_from` and the followed branch never reach it. So a head brings such a fault in wherever the tip does not hold it, and is refused at the submit or blamed in the queue (Boom `a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check@61672927766c`). A head cut while the branch held a fault that has been mended since is refused too, and told to take the branch in.

A policy of the branch's own that does not parse, or that sluice refuses whole, stops that branch alone (Boom `a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`). No round runs, so nothing in its queue is blamed; the submit and `sluice status` are refused with the fault. No work can mend it through the queue, whose gate is read from that policy, so a push past the queue ends it.

Read in the code and its tests, the build does all of this already. `a_submission_that_cannot_be_checked_is_taken_with_a_warning`, `a_setup_the_branch_itself_names_unknown_blames_no_one_and_is_mended` and their neighbours hold most of it. No test holds a head cut before the mend, or queued work under a policy that stops parsing. One test holds both sides of each fault, and what it finds otherwise is mended.

## Risks / Trade-offs

- [An older host refuses a file that a newer one wrote, until it has landed] → A repository writes its workflows again only once every host of the branch runs the newer sluice. Nothing waits on that. The guide says so.
- [A submission puts back the text that the branch's current revision holds, behind one that rewrites it, and passes] → It is what the branch runs already. The ruling accepts it.
- [Two hosts hold different revisions of the followed branch, and one refuses a take that the other passes] → The next take brings the newer file. The branch's own revision is the same for both.
- [Work on a bolt took `main` at one text, an older sluice wrote it, and `main` has another since] → It is judged by what sluice writes, and refused. Taking `main` again mends it. The ruling accepts it.
- [`main` holds a pool's workflow that cannot take a run, and each take of it is refused by a branch that does not hold it so] → The refusal names the file. The branch takes `main` once work that mends the file lands on `main`.
- [Work passes the submit by the revision it was cut from, and its combination fails] → The round blames it with the same words. That takes an edit of its own that meets the branch's newer file or policy.
- [Two histories part at more than one revision, and the seam names one] → The other can refuse at the submit, and taking the branch in mends it. The round judges either way.
- [A stale workflow stays for good, since nothing asks for it] → `sluice forge check` reports it.

## Migration Plan

Hosts take this version one at a time, in any order, and no repository changes a file for it. Going back is running the older version; no record changes its form.
