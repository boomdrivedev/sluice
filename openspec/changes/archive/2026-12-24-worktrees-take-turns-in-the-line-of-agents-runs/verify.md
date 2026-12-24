# Verify: worktrees-take-turns-in-the-line-of-agents-runs

Branch `change/worktrees-take-turns-in-the-line-of-agents-runs` at
`e4e764d29`, cut from `bolt/work-takes-turns-on-a-busy-computer`.
Verified 2026-12-24.

**Outcome: the checks pass and every requirement is met.**

## The gate's checks

`sluice exec bolt/work-takes-turns-on-a-busy-computer`, run once in the
place with no command, exited 0: 38 tasks passed, 37 of them replayed from
the cache. `cli:test` gave 1767 tests passed and none skipped, `cli:count`
31 passed and `cli:aws` 2 passed.

## OpenSpec

With the repository's pinned OpenSpec, 1.14.3:

- `openspec validate <change> --strict`: the change is valid.
- `openspec instructions apply --change <change> --json`: 12 of 12 tasks
  done, state `all_done`.
- In a scratch copy of `openspec`, `openspec archive <change> --yes`, then
  `openspec validate <spec> --type spec --strict` of `run-bound` and
  `host-process`, pass.

Task 3.3 has no check in the gate. `vale` on
`site/src/content/docs/reference/commands.md` gives no error and no
warning.

## The specs against the work

Each test named here passed in `cli:test`'s log, unless said.

### `run-bound`: Worktrees take turns in the line of sessions' and previews' runs

Met, by `Room::take_turn` in `crates/sluice/src/host_process/room.rs`.

- Two agents wait: `sessions_start_in_the_order_they_came_to_wait`.
- Six runs of one worktree and one each of two others:
  `worktrees_take_turns_in_the_line`.
- Two runs end at once: `the_line_gives_two_free_runs_to_two_worktrees`.
- A worktree that comes to wait after another's turn:
  `the_line_puts_a_later_worktree_behind`.
- One worktree waits alone: `the_line_keeps_one_worktrees_order`.

### `run-bound`: No run passes the one room is owed to

Met. The requirement changes its words alone.

- A release build waits first: `a_release_build_waiting_first_is_not_passed`,
  in the same suite, whose log line was not looked up by name.

### `run-bound`: A run counts for the worktree whose folder it is asked from

Met. `exec.rs` asks with the top that `Host::working_copy` gives, and
`preview.rs` with the preview's name.

- Two folders of one worktree:
  `execs_of_two_folders_of_a_worktree_count_as_one`. The tests' host names
  each folder's top; the real `working_copy` was in place before.
- Two previews of one repository: `the_line_gives_each_preview_a_turn`.

### `run-bound`: A run whose start is refused keeps its place in the line

Met. `Room::give_back` puts the wait back at its number, and `exec.rs` and
`preview.rs` keep one `Holding` until the run has started.

- A start refused at the bound: `a_refused_start_keeps_its_place_in_the_line`.
  `a_slot_given_back_is_asked_for_again_in_its_place`,
  `exec_waits_on_a_start_refused_at_the_bound` and
  `a_preview_whose_start_is_refused_keeps_its_place` show the same of the
  host process's wait and of the two commands.
- Its command stopped after the refusal:
  `a_refused_start_whose_command_ends_leaves_the_line`, on the room. The
  wait is let go when its `Holding` drops, which
  `a_slot_given_back_is_asked_for_again_in_its_place` shows.

### `run-bound`: The turns of worktrees change no combination's order

Met. The change leaves the combinations' waits and their share as they were.

- Combinations wait beside two worktrees:
  `combinations_take_turns_with_the_line_as_before`.

### `host-process`: The status shows the line of waiting runs in its order

Met, by `line_of_runs` and `held_by_the_process` in
`crates/sluice/src/overview.rs`. Where no host process answers,
`room_and_process` gives an empty list; that was read in the code.

- Three runs of two worktrees wait: `the_status_lists_the_line_in_its_order`.
- A preview waits: `a_waiting_preview_is_named_with_its_repository`.
- Only a combination waits: `a_waiting_combination_is_not_in_the_line`.
