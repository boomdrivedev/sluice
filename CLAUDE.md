# sluice

A merge queue for agents in worktrees. The design is the statement of
invariants in agentplot/blueprints, `design/sluice/requirements.md`;
this repository cites its clauses by number and never restates them.

## The family

**The family.** This tool works with the others of the Boomdrive
family: sluice (the merge queue), Flume (places and their agents),
Boomdrive (the runner), timber, weir and boom. Each tool's statement is
in agentplot/blueprints, `design/<tool>/requirements.md`. Before
designing or fixing a behavior here, look at how the related tools do
the same thing, in their code and their statements: readiness,
configuration, credentials, retries, what a place is. Where two tools do
one thing, reconcile them into one design with one owner the others call
or cite, and say so in the design. Never fix one tool alone when the
cause is that the tools differ.

## Specs

**Specs.** `openspec/specs/` changes only through an OpenSpec change: a
proposal, a delta spec, and tasks, validated with
`openspec validate --strict` and archived with `openspec archive`, so
the spec reconciles. This holds for a fix or a chore too. Where the work
changes a requirement, it carries that change in the same branch. Never
edit a spec file directly.

## Rules and decisions

sluice's rules and decisions are claims in Boom, and nowhere else. Read
the claims that stand with `boom query --repository sluice`, and the
claims that bind a file with `boom query --path sluice:<file>`. Only an
accepted version binds work. A design or a commit that relies on a claim
names it. One that departs from a claim says which claim and why. Where
a claim and any other document disagree, the claim wins.

A new rule or decision that guides other work in its scope (the whole
system, a context or this repository) is proposed to Boom as a claim,
with `boom propose` and its provenance, or as a new version of the claim
that covers it. What one change builds stays in its OpenSpec change (the
decision
`boom-holds-an-invariant-or-a-decision-only-where-it-guides-other-work`).
This repository keeps no decision records and no rule pages.

## Running checks

Run suites through sluice, so the agents on this host take turns under
its bound instead of all running at once, and so sluice is tested on
itself. Run them against your place's base, the branch your work lands
on (flume 15), so they are that branch's gate (S66): `main` for a place
cut from main, its bolt for a place cut from a bolt. Every branch's gate
is `#check-static`, each project's format, lint and typecheck, and
`root:licenses`, cargo-deny's read of each dependency's license against
`deny.toml` (`.config/sluice.toml`); the tiers `#check-fast`,
`#check-tools` and `#check-e2e` are for agents and people to run by
hand. With `<base>` that branch:

- once your work is committed and before it is submitted to `<base>`,
  the gate's checks: `sluice exec <base>`;
- while iterating, a crate's tests or a slow test:
  `sluice exec <base> -- cargo test -p sluice --test moon a_key`.

A quick, narrow call, such as `cargo check` or one unit test, is fine to
run directly. When `sluice exec` misbehaves, find the cause and fix it
or report it; don't route around it.

## Commits

Stage by pathspec and commit the paths you wrote: `git add <paths>`,
then `git commit -m "<subject>" -- <paths>`. Never `-a`, never `add .`.
Conventional Commits subjects, scope the part of the tree touched.
