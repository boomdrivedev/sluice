# Verify: a-worktree-refuses-a-submission-from-any-but-its-named-submitter

The verify stage's report on
`change/a-worktree-refuses-a-submission-from-any-but-its-named-submitter`
at `922eb79`, whose base is
`bolt/a-worktree-takes-submissions-only-from-its-submitter` (`cf68047`).
Written 2026-12-08.

**Verdict: the work holds. The change is archived.** The gate passes,
OpenSpec passes, every test the tasks name passes, and each requirement
and scenario of the change's three specs is met by the work.

## The whole checks

`sluice exec bolt/a-worktree-takes-submissions-only-from-its-submitter`,
run once from the place's root: **passed**, exit 0.

```
running the checks the worktree's own changes affect since cf68047 on bolt/a-worktree-takes-submissions-only-from-its-submitter
▮▮▮▮ nix:typecheck (4s 406ms, 414fd6a7)
▮▮▮▮ root:format (5s 465ms, 96a723b7)
▮▮▮▮ root:lint (24s 65ms, c317e89a)
Tasks: 3 completed
passed: 3 tasks
recorded 3 results under their keys for 922eb79
```

The gate is `#check-static` (`.config/sluice.toml`). `plugin-sluice` and
`site` tag no task `check-static`, so the plugin's and the site's
changes are checked by hand below.

## OpenSpec

- `openspec instructions apply --change a-worktree-refuses-a-submission-from-any-but-its-named-submitter --json`:
  state `all_done`, 17 of 17 tasks complete, "All tracked tasks are
  complete."
- `openspec validate a-worktree-refuses-a-submission-from-any-but-its-named-submitter --strict`:
  "Change 'a-worktree-refuses-a-submission-from-any-but-its-named-submitter'
  is valid", exit 0.

## The tests the tasks name

Each run went through
`sluice exec bolt/a-worktree-takes-submissions-only-from-its-submitter -- …`,
except `vale` and `boom`.

| Run | Tasks | Result |
|---|---|---|
| `cargo test -p sluice-store` | 1.1, 1.2, 2.1, 2.2, 2.3 | every suite passed: lib 65, `lives` 4, `previews` 11, `schema` 11; `cloud.rs`'s one test ignored by design. Among them `the_generated_rust_is_what_weir_writes`, `each_claim_events_examples_read_back`, `a_claims_fields`, `each_claim_event_has_its_name_and_input`, `a_claim_and_its_release_make_one_row`, `a_release_for_another_socket_ends_no_claim`, `a_new_claim_clears_its_end`, `a_store_of_versions_1_to_4_opens_with_the_claims_table` |
| `cargo test -p sluice --lib -- host_process::claims host_process::protocol::tests::a_claim host_process::protocol::tests::a_release_of_a_claim told:: host_process::pass::tests::the_release_drops_the_claim_of_a_gone_worktree` | 3.1, 3.2, 4.1, 4.2, 4.3, 5.1 | **25 passed**, 0 failed: every test of tasks 3.1, 3.2, 4.1, 4.2, 4.3 and 5.1 by its name |
| `cargo test -p sluice --features tools --test end_to_end -- the_kernel_names_the_process_serving_a_socket a_claim_the_store_does_not_speak_records_nothing` | 3.3, 4.4 | **2 passed** |
| `moon run plugin-sluice:hooks plugin-sluice:validate` | 5.2, 5.3 | both passed (replayed); `hooks` printed "ok    in a claimed worktree the note names its submitter, keeps the protected branches, sluice inbox and sluice exec, and names no submit or wait", 0 failed |
| `vale site/src/content/docs/reference/commands.md site/src/content/docs/reference/state.md`, in the dev environment | 4.5 | 0 errors, 0 warnings, 60 suggestions |
| `boom show` of each claim that task 6.1 names | 6.1 | each has a proposed version that waits, with cause `a-worktree-names-its-one-submitter@e3f949d727a0` and origin this change's `design.md`: `a-claim-is-an-event-of-the-local-drives-store@292907102db8`, `a-worktree-claimed-for-one-socket-refuses-another-sockets-claim@e426028e39e2`, `a-refused-submission-of-a-claimed-worktree-exits-7@c99edbe09a6f` |

No file of `schema/v1/` to `schema/v4/` and no line of `v1.rs` to `v4.rs`
differs from the base. `SPOKEN` still names versions 1 to 4.

The lib run's first try never reached sluice host. The client said
"sluice's host process answers on no socket at
/private/tmp/sluice-501/host-a14228014e.sock". The host's log shows the
host was running but wrote nothing from 04:27:14Z to 04:27:30Z. Then it
logged two "a connection: Broken pipe (os error 32)" lines, while other
places' runs held the host at its bound. The second try ran and passed.
This change doesn't cause the stall, so the stall is reported here for
whoever owns sluice host's accept loop, not for this change's code stage.

## Requirements and scenarios

### worktree-claims

| Requirement | Met by |
|---|---|
| A submitter claims a worktree by its socket | `Claims::claim` compares the sender's pid, read with `peer_cred()` on the accepted connection (`Connection::of`, before the split), with the pid that `peer_cred()` gives for a connection opened to the socket within 2 s (`serving`). It commits `v5.WorktreeClaimed` only on a match. Scenarios: `a_claim_by_the_process_serving_its_socket_is_taken`; `a_claim_by_another_process_is_refused` ("the process that sent it does not serve S", nothing recorded); `a_claim_of_a_socket_no_process_serves_is_refused` ("no process serves S", nothing recorded). The real kernel read is `the_kernel_names_the_process_serving_a_socket`. |
| A claim is kept in sluice's store and nowhere in the worktree | The claim is an event of the store of the drive `local`, read back through `Stores::rows` on each check, with no copy kept (`claims::standing`). *A store that does not speak version 5* and *The worktree holds nothing of it*: `a_claim_the_store_does_not_speak_records_nothing`, through the real `sluice host`. *The host starts again*: the check reads the store and keeps nothing in memory, and the store survives a reopen (`a_store_of_versions_1_to_4_opens_with_the_claims_table`). Tasks 4.4 and design decision 2 assign the run through the binary, with a claim recorded across a restart, to `every-host-records-each-worktrees-claim`, since no claim records while `SPOKEN` doesn't name 5. |
| A claimed worktree takes a submission only from its submitter | `changes::answer` checks each `Request::Submit` that is no `--status`, with the accepted connection's sender, before the command runs. A refusal runs nothing and answers `Submitted` with no wait, and the client exits with its code. `sluice submit`, `wt submit` (its child) and a script all reach this one check. Scenarios: `a_submit_by_the_submitter_is_taken`, `a_submit_refused_names_the_worktree_branch_and_socket`, `a_submit_refused_where_no_process_serves_says_so`. |
| A submission naming a claimed worktree or branch is checked alike | `claims::gathered` takes the folder's worktree, each `--worktree`, and each claim of the `--head` branch in the same repository (gix's common dir). Scenarios: `a_submit_naming_a_claimed_worktree_gathers_its_claim`, `a_submit_of_a_head_gathers_the_claim_of_that_branch_in_its_repository_alone`, `a_submit_of_several_worktrees_refused_names_each_claim`. Nothing is queued, because the refusal comes before the command runs. |
| The refusal says who submits the branch | `claims::refusal`: the text of design decision 4, exit `CLAIMED` = 7, and under `--json` kind `claimed`, an empty `next` and `submitter` {socket, worktree, branch}. Scenarios: `a_submit_refused_names_the_worktree_branch_and_socket`, `a_submit_refused_under_json_is_of_kind_claimed`, `a_claimed_refusal_has_no_next_step`. |
| A read stays open in a claimed worktree | `--check` is `Request::Forecast`, which the check never sees. `--status` gathers nothing (`a_submit_from_an_unclaimed_worktree_gathers_nothing`). |
| A worktree claimed for another socket is refused | `a_claim_of_a_worktree_another_socket_holds_is_refused`, `a_claim_by_the_same_socket_takes_its_new_branch`. A claim is decided under one lock, so two claims of one worktree are never both taken. |
| Only the submitter releases its claim | `Claims::release`: `a_release_by_its_submitter_ends_the_claim` (`v5.WorktreeReleased`, `released`), `a_release_by_another_process_is_refused`. An ended row isn't standing, so the worktree submits as an unclaimed one. |
| A claim whose worktree is gone is dropped | `pass::release` calls `Claims::drop_gone` after the places whose worktree is gone. The host's repository workers pass it their claims. `the_release_drops_the_claim_of_a_gone_worktree` holds `removed` and the kept claim. A later worktree at the path finds no standing row. |
| A worktree that no submitter claimed submits as before | `gathered` gives nothing, so `refusal` gives none and the submit runs as before. `a_submit_from_an_unclaimed_worktree_gathers_nothing`. Through the binary: `a_claim_the_store_does_not_speak_records_nothing` queues `sluice submit main --no-wait` in `W`. |

### drive-store

| Requirement | Met by |
|---|---|
| Version 5 of the store's schema holds a claim and its release | `schema/v5/` holds the two closed events, each with `x-permission` `sluice.claim` and two examples, and `shared.schema.json`, whose `branch` is version 3's. `events/v5.rs` and `mod.rs` are weir's output (`the_generated_rust_is_what_weir_writes`). Scenarios: `each_claim_events_examples_read_back`, `a_claims_fields`. |
| The store keeps each worktree's claim | The `claims` table keyed by `worktree`. A claim replaces the row, and a release ends only the row whose socket it names. Scenarios: `a_claim_and_its_release_make_one_row`, `a_release_for_another_socket_ends_no_claim`, `a_new_claim_clears_its_end`. |

### plugin-guard

| Requirement | Met by |
|---|---|
| A session is told which branches are protected | `session-context.sh` says the note as before where the document holds no `submitter`. The hooks case "the session note names the protected branches, …" passes. |
| The session start reads the protected branches through sluice host | Unchanged: one `sluice protect --list --json`, no git. The hooks cases for outside a worktree, an older sluice and no sluice host pass. |
| With no sluice host, the note says how work lands | Unchanged. The hooks case "with no sluice host, the note says so and has work land through sluice" passes. |
| In a claimed worktree the note names its submitter | The `Protected` read adds `submitter` {socket, branch} from the folder's standing claim (`the_protected_document_names_its_submitter`, `an_unclaimed_worktrees_protected_document_has_no_submitter`). In a claimed worktree the script says the note of design decision 6 and exits. The hooks case checks the protected branches, `sluice inbox` and `sluice exec`, and that no `sluice submit`, `wt submit` or `sluice wait` appears. |
