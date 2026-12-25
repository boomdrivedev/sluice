# Design

## Context

See proposal.md for why. The ruling this builds is boomdrive-design's of 2026-12-23, `trackers/sluice-fixes/ruling-the-settings-check-refuses-only-what-a-change-brings.md`, with its addition of 2026-12-25 on a pool's workflow. What shapes the approach:

- `settings::read` (`crates/sluice-core/src/settings.rs`) reads one tree. `Sluice::settings_at` (`lib.rs`) keeps each reading by revision and branch. It is asked by the submit (`check_settings` in `ops.rs`, which `pulls.rs` calls too), by each round (`read_gate`, `refusals_at` and `refused_dispatch` in `step/settings_check.rs`), by the work beside the queue (`read_beside`) and by the start of a run (`start_run`), a pool's job among them.
- Each of those has the branch's current revision at hand: the submit's `tip`, the records' `doc.base`, `StartFrom::base`.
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
- To soften a tree with no readable gate, or a check that no task gives. They stay as they are.

## Decisions

### D1. The reading is given what has landed

`settings::read` takes the landed trees beside the tree: the branch's own revision, then the followed branch's. It reads each one's policy by the same `Policy::read`; one that is missing or does not parse has no pools and no gaps. The check seam gets them in the same form as the tree:

```rust
pub struct WorkflowsOf<'a> {
    pub tree: TreeRead<'a>,
    pub landed: &'a [TreeRead<'a>],
}
pub struct TreeRead<'a> {
    pub pools: Vec<PoolRead>,
    pub tree: &'a dyn Tree,
}
```

`Tree` keeps `file` alone. `Tree::names`, `Branch::names_in` and `WorkflowsOf::tests` go with what read by them.

`settings_at(branch, rev, own)` takes the branch's current revision, `None` where the branch has none, and finds the followed branch's by `follows` and the branch seam's `held`. An error of either is a followed branch that cannot be read: logged at debug, and passed. The kept readings are keyed by the tree's revision, the branch and both landed revisions, so none outlives a move of either.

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

The refusals of `of_a_pool`, a missing file and one that is not YAML are passed for a pool where a landed revision has a GitHub pool that names the same path, and the file is the same (D2). A pool whose table names no workflow that sluice can read is passed where a landed revision has the same table under the same name.

The addition to the ruling speaks of the branch's own revision. The followed branch's counts here too. A bolt cut before `main` took in a pool with an older `sluice.yml` would otherwise refuse each take of `main` once its host runs a newer sluice, and a newer sluice must stop no repository that merges today. A submission that breaks the file, or changes it and leaves it broken, still fails, since neither revision holds that text.

A submission so passed lands by its hosts. Where only that pool may run its checks, the run could not start, which blames no one, as today.

### D5. A gap is a gate, a check and a system

`untrusted` becomes two steps. `gaps(policy)` gives each check that no trusted signer can give, as its gate's pattern, the check as `require` names it and the system or none, with the signers that could. The refusals are made from the tree's gaps less those of each landed policy, grouped as now by system and signers. So a comment, another table or another check's gap brings no old gap back.

The search over `policy.pools` for a pool that the gate does not trust goes, with the `told` signers that kept the second refusal quiet. A check sent only to such a pool is a gap, and its refusal names the signers that could give it.

### D6. The steps' reading leaves whole

`profiles/github/steps.rs`, `Moon::starts`, `starts` in `checks.rs`, the `shlex` dependency and the guide's section and table go. `timber` takes the list and the reading of a script from this repository's `3f182c19f`, so nothing is kept here for it.

### D7. A pool's job

`past_rules` stays: a job passes over each refusal that has a rule. What else it reads, it compares with `StartFrom::base`, the branch's own revision, and with the followed branch's where its clone holds it.

### D8. The words

Each refusal of the form ends by naming the command, and `SettingsRefusal`'s `Display` adds the version already. Three of them do not name `--force` today:

| Refused for | It ends with |
|---|---|
| a missing file | `sluice init actions writes it`, as now |
| a line that differs | `sluice init actions --force writes it again and keeps your own steps`, as now |
| a file that is not YAML | the same |
| own steps that leave their job | `move it between that job's # sluice: lines; sluice init actions --force then writes the rest again` |
| a policy the command refuses | the command's words, then `once that is mended, sluice init actions --force writes it again` |

## Risks / Trade-offs

- [An older host refuses a file that a newer one wrote, until it has landed] → A repository writes its workflows again only once every host of the branch runs the newer sluice. Nothing waits on that. The guide says so.
- [A submission puts back the text that the branch's current revision holds, behind one that rewrites it, and passes] → It is what the branch runs already. The ruling accepts it.
- [Two hosts hold different revisions of the followed branch, and one refuses a take that the other passes] → The next take brings the newer file. The branch's own revision is the same for both.
- [A take of `main` at an older revision than the host holds brings a file that neither landed revision has] → It is judged by what sluice writes, and the take of `main`'s newer revision passes.
- [A pool's job whose clone lacks the followed branch refuses another pool's broken workflow] → The leading host reads otherwise, so the run is one that could not start and nobody is blamed.
- [A stale workflow stays for good, since nothing asks for it] → `sluice forge check` reports it.

## Migration Plan

Hosts take this version one at a time, in any order, and no repository changes a file for it. Going back is running the older version; no record changes its form.
