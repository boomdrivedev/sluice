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

**Specs.** A fix or a chore that changes what a spec in
`openspec/specs/` states edits that spec's text in the same commit as
the fix. It writes no OpenSpec change: no proposal, no design, no tasks
and no archive. The person, 2026-12-18: "It just seems ridiculous to
write an OpenSpec change for what amounts to one tiny config version
fix".

An OpenSpec change stays the way a change, new behaviour designed as
one, alters the specs: a proposal, a delta spec, and tasks, validated
with `openspec validate --strict` and archived with `openspec archive`,
so the spec reconciles.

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

## Builds are the scarce thing

When to run tests:

- Not after each edit. Finish a piece that can work, then test it once.
- Before you end, run the quick checks of each project you changed, and
  of no other: its format, its lint and its type check, and the tests of
  what you changed, each as
  `sluice exec <branch> -- moon run <project>:<task>`. A formatter runs by
  itself. The merge queue runs every check that the merge requires, so
  never run `sluice exec <branch>` with no command after it, unless your
  task is to verify a change.
- After a failure, run the failed test alone until it passes.
- Start tests through Moon, not `cargo test`: a run past Moon reuses
  nothing and saves nothing. One test while you debug is the exception.

## Running checks

Run suites through sluice, so the agents on this host take turns under
its bound instead of all running at once, and so sluice is tested on
itself. Run them against your place's base, the branch your work lands
on (flume 15), so they are that branch's gate (S66): `main` for a place
cut from main, its bolt for a place cut from a bolt. Every branch's gate
is `#check-static`, each project's format, lint and typecheck,
`root:licenses`, cargo-deny's read of each dependency's license against
`deny.toml`, and `root:commits`, the commits' messages; and
`#check-fast`, each crate's tests over the fakes and the tree's fast
checks (`.config/sluice.toml`). No workflow runs them. The tasks that
run on GitHub alone, the `cli:dist-*` archives and `site:archive`, are
off in every gate since 28 December 2026, until a Sluice that gives the
new address of moon's plugins runs in GitHub's jobs. The slow
tiers, `#check-tools` and `#check-e2e`, are in no gate and run nowhere
but by hand, outside `sluice exec`, since a run of sluice's reaches no
container engine. While iterating, with `<base>` that branch, run a
crate's tests or a slow test:
`sluice exec <base> -- cargo nextest run -p sluice --test in_process a_key`.

Every build, check or test you run, a quick, narrow one such as
`cargo check` or one unit test among them, runs as
`sluice exec <base> -- <command>`, so sluice counts it in the host's one
count of cores and memory
(every-build-and-test-of-an-agent-counts-in-its-hosts-room). When
`sluice exec` misbehaves, find the cause and fix it or report it; don't
route around it.

## Commits

Stage by pathspec and commit the paths you wrote: `git add <paths>`,
then `git commit -m "<subject>" -- <paths>`. Never `-a`, never `add .`.
Conventional Commits subjects, scope the part of the tree touched.
