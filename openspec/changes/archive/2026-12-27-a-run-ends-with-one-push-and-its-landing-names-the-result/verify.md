# Verify

By reading, the work meets the change. **No test and no gate check has run on
it**: they are owed on the Mac Studio, on the bolt's newest head, and the list
is below. Written on 27 December 2026, at `cb22a6822`, against
`bolt/sluice-27-december` at `fa16314f5`.

## The checks

`sluice exec bolt/sluice-27-december` was started once and ended by this stage
while it still said "waiting: the host is full". Its last words are "stopped:
nothing ran", with exit 130. No check passed and none failed. It was ended by
the person's word, passed on by boomdrive-ops, that no test and no whole gate
runs on this computer and that a stage which verifies judges by reading.

## OpenSpec

- `openspec instructions apply --json`: `all_done`, 54 of 54 tasks complete. A
  tick says that the code and its test are written, not that the test passed.
- `openspec validate --strict`: the change is valid.

## The requirements, by reading

Each test that a task names stands in the tree. What was read for each spec:

| Spec | Where it is met |
|---|---|
| `cache-push` | `run_push.rs` lays out the folder, holds each digest, and bounds the push at 15 minutes and 2 GiB. `step.rs`, `seal`, takes the command and the checkout from the branch's current revision. `checks.rs`, `end`, starts the worker, so no round waits, and does the steps again where `pushed.json` is not there. `How::PushFailed` counts and blames nobody. `unpushing_pools` keeps a run from a pool that does not push, with why. |
| `landing-signed-results` | `landing/signed.rs`: `names`, `missing` and `asked`. A copy is taken from the branch's revision alone, for a check in `unchanged`, and never where an earlier commit of the push names another result. `Sluice::unchanged` makes the landing host's reading of the two trees; one that fails, or that cannot narrow the change, copies nothing, and the check runs for the combination. A combination left standing behind a landing extends the new revision (`machine/record.rs`), so the reading holds in one push and in two. `Asked::places` counts a tag's check by the places of its tag. `repairs` finds the passes by `--again` of the same check, system and key. |
| `run-signing` | `says_no_push` refuses `pushed` in an envelope, a bundle and a pool's statement. `stored` and `name` give the one form. `split` puts the results that name files first. |
| `pool-hand-over`, `actions-pool` | `job.rs`: `sign` pushes nothing and holds each file's key by the policy at `GITHUB_SHA` too. `hand_over` checks the bundle and the files, then pushes. `record_ended` reads `files_pushed` from the policy at `head_sha`. |
| `landing-proof` | `verdict::answers`, asked by the run's end and by the landing. `prove` opens one follow-up run and blames nobody. |
| `landing-beside`, `run-life` | `next_beside` gives nothing while a trailer is missing. `with_always` hands the missing checks to a host's run and to a pool's, and `Unaffected` holds none of them. |
| `asked-checks` | `asks.rs` and `asked.rs`: each `--again` is an entry of its own with no replay. `ResultAsk::takes` leaves its results out of every other read. |
| `moon-runner` | `makes_files` from moon's listing and from the manifest. `OWN_ARCHIVES` replaces a link before moon starts, and the sandbox opens nothing for it. |
| `settings-check` | `names_no_push`, on a submission from a worktree and on that of a pull request. |
| `drive-store` | `write.rs` and `read.rs` hold `files_pushed`, `run_again` and `push_failed`. The pin names the schemas' commit `798835a0f`. |

The changes to the site's pages, `docs/pool-hand-over.md` and the two skills
agree with the code.

## Met by the code, with no test found that shows it

None of these keeps the change back.

- A pull request's own run pushes nothing: it runs by `--head`, has no claim
  and is never signed, so no command that pushes takes it. Task 4.4 names the
  case, and its test covers a session's own run alone.
- The submission of a pull request says the warning of a branch with no push.
  The test covers a submission from a worktree.
- The reading of a landing host that fails: the table of `names` shows that no
  trailer is copied without a reading, and no test has the runner fail there.
- The bound of 2 GiB is tested in `run_push::folder` with a bound of a few
  bytes, and not through a host's whole run.

Design D15 asks the apply stage for the time of the package tests before and
after. No commit message or file of the change says it.

## The runs that are owed

On the Mac Studio, on the bolt's newest head:

1. The bolt's whole gate, `#check-static` and `#check-fast`, among them the
   tests of each crate that the change touches: `sluice`, `sluice-core`,
   `sluice-conformance`, `sluice-events`, `sluice-fakes`, `sluice-seams` and
   `sluice-store`.
2. `the_generated_rust_is_what_weir_writes`, within the devenv shell, which
   shows that the committed Rust is that of the new pin.
3. `cargo nextest run -p sluice --features tools --test end_to_end a_landings_signed_results_are_trailers_to_git`.
   It needs the feature `tools`, whose tier is in no gate.
4. `vale` on the site's `guides/pools.md`, `guides/upgrade-to-the-store.md`,
   `reference/configuration.md`, `reference/commands.md` and
   `reference/state.md`, and `moon run plugin-sluice:validate`.
