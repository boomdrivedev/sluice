# Tasks

Work in the place on `change/sluices-inbox-is-each-readers-own-position`,
cut from `bolt/sluices-readers-keep-their-own-positions`, the base every
`sluice exec` below names. Each commit cites
`a-reader-keeps-its-own-position@d51065348f25`. A test named below that
does not stand yet is written by its task, in the file the task names.

## 1. Claims

- [ ] 1.1 Propose to Boom, by the proposing-claims skill, with this change's design as provenance: a new version of `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@7aafe19c8a43` (an outcome is the line of its branch's log that decides it, owed to the work of its entry until that reader's position passes it), of the term `owed@d0879cde3698` (a submission's outcome while it lies after its reader's position), and of `an-expired-outcome-stays-shown-until-its-reader-confirms@536e6d77b895` (expiry read from the line's time and the reading host's span); and decisions D1, D3 and D4 of design.md. True when `boom show an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms` lists the new version as proposed.

## 2. What is owed is read from the log

- [ ] 2.1 Read each outcome of a branch from its log: the `landed`, `found_landed`, `blamed`, `conflict` or `forge_refused` line that decides it, its key `<id>:<outcome>`, its reader (`from.worktree`, or none for a submission by name) and its position, the branch, its home and the line's number counted from 1, shared by the outcomes one line decides. True when `cargo test -p sluice-core an_outcomes_position_is_the_line_that_decides_it` passes.
- [ ] 2.2 Read a reader's position on a branch as the furthest outcome that a `confirmed` line of that branch's log names for it, and none where it has none. True when `cargo test -p sluice-core a_readers_position_is_its_furthest_confirmation` passes.
- [ ] 2.3 Make `Sluice::owed` (`crates/sluice-core/src/owed.rs`) read what is owed from the logs and positions with no weir call: each outcome whose reader the folder reads as and whose line is after that reader's position; `Collect::New` only those no `handed` line names; each `delivery` read as design D7 gives it, its span the reading host's `[deliveries] expire_after`. True when `cargo test -p sluice-core a_delivery_is_read_from_the_log` passes.
- [ ] 2.4 Make `Owed::hand`, `sluice confirm`, `--as operator`, `--confirm` on an inbox or a wait, a resubmission and a request's post write only lines of the log: a `handed` line for each hand-over, and a `confirmed` line that moves the reader's position to the outcome its key names; `sluice confirm` of a key the position passed writes nothing and gives the time of the `confirmed` line that passed it. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes confirming_a_later_outcome_confirms_the_earlier` passes.
- [ ] 2.5 Make the round push no outcome its reader's position has passed. True when `cargo test -p sluice-core the_round_pushes_no_outcome_a_confirmation_passed` passes.
- [ ] 2.6 Give a finished submission's `delivery` whole, `done` once its reader's position passed it, in `sluice status <n> --json`, a wait's and a submit's documents. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes status_json_gives_a_decided_submissions_delivery_and_none_before` passes.
- [ ] 2.7 Give each element of `sluice inbox --json` its `position`. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes inbox_json_gives_each_outcomes_position` passes.
- [ ] 2.8 Say in `site/src/content/docs/reference/commands.md` (`sluice inbox`, `sluice confirm`, the `delivery` fields) and `site/src/content/docs/guides/claude-code.md` that a confirmation moves its reader's position and covers that reader's earlier outcomes on the branch, and that a finished submission's delivery is given whole. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- vale site/src/content/docs/reference/commands.md site/src/content/docs/guides/claude-code.md` reports nothing.
- [ ] 2.9 Say in `plugins/sluice/skills/using-sluice/SKILL.md` that confirming an outcome covers that worktree's earlier outcomes on its branch, so a session confirms each after it acts on it, in the order the inbox gives them. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- moon run plugin-sluice:validate` passes.

## 3. No deliveries file and no weir delivery

- [ ] 3.1 Stop recording a weir delivery when a round decides an outcome, and remove every read and write of `deliveries.jsonl` and `DELIVERIES_FILE`, so a file an earlier release left is read by nothing. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes a_deliveries_file_left_by_an_earlier_release_is_unread` passes.
- [ ] 3.2 Remove `weir-delivery` from `Cargo.toml`, `crates/sluice-core/Cargo.toml` and `crates/sluice-conformance/Cargo.toml`, `weir-pack` wherever only its delivery cases use it, and the conformance of deliveries in `crates/sluice-conformance/src/lib.rs` and `crates/sluice-core/src/line.rs`. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- moon run root:lint` passes.
- [ ] 3.3 Remove `deliveries.jsonl` from `site/src/content/docs/reference/state.md`, and say there that an outcome is the log line that decides it and a reader's position is its furthest `confirmed` line. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- vale site/src/content/docs/reference/state.md` reports nothing.

## 4. A carry takes outcomes and their confirmations

- [ ] 4.1 Make a move to another home write, in the new home's log, the line deciding each carried submission's outcome and each `confirmed` line naming it, in place of carrying deliveries (`crates/sluice-core/src/home.rs`). True when `cargo test -p sluice-core a_carry_takes_each_carried_outcome_and_its_confirmations` passes.
- [ ] 4.2 Read a position that names a home its branch has left from the current home's first line. True when `cargo test -p sluice-core a_position_from_a_home_left_starts_the_current_home` passes.

## 5. sluice outcomes

- [ ] 5.1 Add `sluice outcomes [--after <position>] [--json]`, answered by `sluice host`'s `outcomes` ask with no branch lock and nothing written: every outcome of every branch after the position, in branch then line order, each its submission's record with `notice`, `key`, `position` and `reader` where it has one, and `position`, each branch with its home and its last line read; without `--json`, each notice then a `position:` line. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes outcomes_gives_every_outcome_after_a_position` passes.
- [ ] 5.2 Make `sluice outcomes` record no hand-over and no confirmation, and give the same outcomes for the same position. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes a_read_by_position_changes_nothing` passes.
- [ ] 5.3 Refuse a `--after` that is not a list of branches with their homes and line numbers, with the error document naming `--after`, exit 2. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes a_position_that_does_not_read_is_refused` passes.
- [ ] 5.4 Give an unreadable branch in `unread`, keep its line as given in `position`, and exit 3; and with no `sluice host`, start none, say so, and exit 3. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes an_unreadable_branch_keeps_its_place_in_the_position` passes.
- [ ] 5.5 Name `sluice outcomes` in `plugins/sluice/skills/using-sluice/SKILL.md`, as the read of a tool that keeps its own position. True when `cargo test -p sluice --test plugin_docs every_command_is_named_in_the_skills` passes.
- [ ] 5.6 Document `sluice outcomes` in `site/src/content/docs/reference/commands.md`: its row in the table of commands, and a section with `--after`, the document and its `position`, and its exits. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- vale site/src/content/docs/reference/commands.md` reports nothing.
