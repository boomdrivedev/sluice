# Verify

Read at dbb11df86, against `bolt/sluice-next` at 7e81c1adf.

**Outcome: the work falls short of `worktrunk-submit` on a host that does not
lead the branch, so the change is not archived.** The gate and every test are
owed: none finished in this stage.

## Found

Found by reading the code, not by a test that ran.

### A held request that is out of draft stands on a host that does not lead

The delta of `worktrunk-submit` says "on every host" that a submission stands
while its request is "offered or approved", and that "one with no word, or one
sent back SHALL be submitted". The main spec's "A pull request sent back stands
nowhere on any host" says the same of one held for the next submit.

Host `b` leads `main`, and its check on `<n>`, a request that `wt submit`
opened, reads `waiting: the next submit`. `<n>` is out of draft with no word,
in one of these ways:

- it was withdrawn, or a commit that no submit pushed reached it, and a person
  marked it ready, which is no word for it, and `b` has made no pass since;
- it was withdrawn and GitHub refuses the draft mark, for as long as it does.

The agent runs `wt submit main --no-wait` on host `a` with nothing committed
since. It exits 0 with `waiting to be taken in by b`, and offers nothing. `b`
does not take the request in.

The path, on `a`:

1. `as_its_check_says` in `crates/sluice/src/profiles/github/pulls.rs`, line
   5198, reads `Told::Held` out of draft as `waiting to be taken in by b`. Its
   comment gives the reason: a ready mark, "the next submit's or a person's",
   was the submitter's act. This change ends that for a person's mark on a
   withdrawn request or on a new head.
2. `pull_once` in `crates/sluice/src/lib.rs`, line 7904 and on, asks
   `unoffered` or `offered_again` only where the title is `waiting`, or begins
   `waiting: needs `, `waiting: withdrawn by ` or `waiting: the next submit`.
   This title is none of them, so no word is read.
3. `standing` in `crates/sluice/src/profiles/worktrunk/mod.rs` takes
   `waiting to be taken in by b` as standing, so the run follows it.

`a_request_held_out_of_draft_does_not_stand` covers the host that leads alone.
`an_offer_the_lead_has_not_read_stands` covers another host, but for requests
that a person opened, whose check never reads `waiting: the next submit`.

What to do: under `--status --json`, read whether such a request has a word
now, and where it has none give a state that does not stand, such as
`waiting: the next submit`. One that a submit marked ready, or that was
approved or marked ready where that brings it back, goes on reading
`waiting to be taken in by b`, as "Run again before the other host takes it in
again" asks. A held request can have no submission at its present head, where
its head moved: `offered_again` answers `false` there, also after a submit, so
`unoffered` is the read for that one. A test has `b` lead and `a` ask, for a
withdrawn request with the draft refused, for a withdrawn one that a person
marked ready, and for a moved head that a person marked ready, each before and
after a submit on `a`.

## The three findings of the reading before

| Finding | Now |
|---|---|
| An offered request does not stand while sluice's check is out of date | Mended by a3f94ca29, by reading |
| `wt submit` fails on a head that this host lacks | Mended: `unoffered` fetches the head first |
| A held request out of draft stands on the host that leads | Mended there; on another host, see above |

## The checks

`sluice exec bolt/sluice-next` was started once and ended by this stage before
it finished: an instruction of 30 December 2026 moved every test run to the Mac
Studio, on the bolt's newest head.

| Check | Outcome |
|---|---|
| `root:format`, `root:specs`, `root:commits`, `root:changes`, `root:fence`, `nix:typecheck`, `plugin-sluice:validate` | Pass, before the run was ended |
| `root:lint`, `root:licenses`, the Rust type checks and every other task of the gate | No result |
| Every test that `tasks.md` names, and the rest of `#check-fast` | Not run |
| `a_branch_held_the_heads_its_reflog_names`, in the slow tiers, which no gate runs | Not run |
| `vale` over the three pages that tasks 6.1 and 6.2 name | No error and no warning |

Owed: the whole gate, `#check-static` and `#check-fast`, and the one slow test.

## OpenSpec

Run with the version that `devenv.nix` pins, 1.14.3.

| Command | Outcome |
|---|---|
| `openspec instructions apply --change <change> --json` | `all_done`, 40 of 40 tasks |
| `openspec validate <change> --strict` | valid |
| `openspec archive` | not run, for what is found above |

## The specs, by reading

Each test that `tasks.md` names is in the tree.

| Spec | Read as |
|---|---|
| `pull-request-intake` | Met |
| `pull-request-submit` | Met |
| `group-submit` | Met |
| `pull-request-status` | Met |
| `request-intake-host` | Met |
| `forge-reads` | Met |
| `worktrunk-submit` | Each scenario met; the requirement not met, by what is found above |
| `plugin-setup` | Met |

The `BREAKING CHANGE:` footers that tasks 6.4 and 6.6 ask for are on fdefb13fe
and dbb11df86.
