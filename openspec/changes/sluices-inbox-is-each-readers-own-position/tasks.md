# Tasks

Work in the place on `change/sluices-inbox-is-each-readers-own-position`,
cut from `bolt/sluices-readers-keep-their-own-positions`, the base every
`sluice exec` below names. The code tasks start once weir's change
`weirs-deliveries-are-owed-past-each-readers-position` has landed on
weir's main. Each commit cites
`a-reader-keeps-its-own-position@d51065348f25`. A test named below that
does not stand yet is written by its task.

## 1. Claims

- [x] 1.1 Propose to Boom, by the proposing-claims skill, with this change's design as provenance: new versions of `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@7aafe19c8a43` (owed while it lies past its reader's position in its branch's feed), of the term `owed@d0879cde3698` (a submission's outcome, a weir delivery, while it lies past its reader's position), and of `an-expired-outcome-stays-shown-until-its-reader-confirms@536e6d77b895` (a delivery moves to the finished records with its submission); and decisions D2, D3 and D5 of design.md. True when `boom show an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms` lists the new version as proposed.

## 2. weir's form at its new revision

- [x] 2.1 Move every weir crate in `Cargo.toml` together to the revision of weir's main that lands `weirs-deliveries-are-owed-past-each-readers-position`, name that change in the comment above them, and adapt every call of `weir-delivery` and `weir-pack` in `crates/sluice-core` and `crates/sluice-conformance` to the calls it lands. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- moon run root:lint` passes.
- [x] 2.2 Keep the branch's store passing every delivery case of weir's pack at that revision. True when `cargo test -p sluice-core a_branchs_deliveries_pass_weirs_pack` passes.
- [x] 2.3 Record each decided outcome's delivery with the next number in its branch's feed, from 1, never taken twice nor skipped, whatever leaves the live records. True when `cargo test -p sluice-core a_delivery_takes_the_next_number_in_its_branchs_feed` passes.
- [x] 2.4 Give each `delivery` its `number` in `sluice status <n> --json`, `sluice wait --json`, a waiting submit's document and each element of `sluice inbox --json`, and give a finished submission's delivery whole. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes status_json_gives_a_decided_submissions_delivery_and_none_before` passes.
- [ ] 2.5 Make the test of a deliveries line that does not read give a format weir reads none of at that revision, `weir-delivery/99`. True when `cargo test -p sluice-core deliveries_that_do_not_read_name_the_file` passes.

## 3. Positions sluice holds for readers with no storage

- [x] 3.1 Make `Sluice::owed` (`crates/sluice-core/src/owed.rs`) give each delivery naming a reader the folder reads as that lies past the position sluice holds for that reader on its branch, or every one where it holds none, with `Collect::New` taking only those no way handed over. True when `cargo test -p sluice-core a_reader_is_owed_each_delivery_past_its_position` passes.
- [x] 3.2 Make `sluice confirm <key>` move its reader's position on the key's branch forward to that delivery's number, passing the reader's earlier deliveries there. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes confirming_a_later_delivery_confirms_the_earlier` passes.
- [x] 3.3 Make a `sluice confirm` at or before the reader's position write nothing and say where the position stands, the number and key of its delivery, exit 0. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes a_confirmation_at_or_before_the_position_says_where_it_stands` passes.
- [x] 3.4 Make every other way that confirms move the reader's position forward to the delivery it names, in the same write as its hand-over where it has one: `--as operator`, `sluice inbox --confirm` (to the last delivery it hands over on each branch), a wait's `--confirm`, `wt submit` removing a landed worktree, a resubmission and a request's post. True when `cargo test -p sluice-core every_way_that_confirms_moves_the_readers_position` passes.
- [x] 3.5 Make the round push no outcome whose delivery its reader's position has reached. True when `cargo test -p sluice-core the_round_pushes_no_outcome_a_confirmation_passed` passes.
- [x] 3.6 Say in `site/src/content/docs/reference/commands.md` (`sluice inbox`, `sluice confirm`, the `delivery` fields with `number`), `site/src/content/docs/guides/claude-code.md` and `site/src/content/docs/reference/state.md` (a branch's numbered feed and the positions it holds) that a confirmation moves its reader's position and covers that reader's earlier deliveries on the branch. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- vale site/src/content/docs/reference/commands.md site/src/content/docs/guides/claude-code.md site/src/content/docs/reference/state.md` reports nothing.
- [x] 3.7 Say in `plugins/sluice/skills/using-sluice/SKILL.md` that confirming an outcome covers that worktree's earlier outcomes on its branch, so a session confirms each after it acts on it, in the order the inbox gives them. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- moon run plugin-sluice:validate` passes.

## 4. A delivery moves with its submission

- [x] 4.1 Move a delivery out of the live state in the write that moves its submission to the finished records, whole and whatever its reader's position, and keep it among the branch's finished records in number order, where the inbox, `sluice outcomes` and a status read it; a live submission's delivery stays live. True when `cargo test -p sluice-core a_delivery_moves_to_the_finished_records_with_its_submission` passes.
- [x] 4.2 Say in `site/src/content/docs/reference/state.md` where a finished submission's delivery is kept. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- vale site/src/content/docs/reference/state.md` reports nothing.
- [ ] 4.3 Make a branch's history (`Sluice::history`, `crates/sluice-core/src/ops.rs`) read only its finished submissions, never the finished deliveries beside them, so `sluice status <branch> --all`, a wait's read of the history and the pull request driver's lookup of a landed request read a branch that has a finished delivery. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice-core -p sluice-conformance --no-fail-fast` and `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes --test plugin_docs --no-fail-fast` pass, `a_branchs_history_skips_its_finished_deliveries` among them.
- [ ] 4.4 Make `crates/sluice-conformance` read a branch's deliveries as one feed, the finished ones and then the live ones, wherever its harness and tests read or confirm over them, and test the delivery that moves to the finished records whole, with its hand-overs, its reader's position and known name staying live, in place of the one that left once done. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice-conformance --no-fail-fast` passes.

## 5. A carry takes the feed

- [x] 5.1 Make a move to another home write there every delivery of the branch's feed, live or finished, under its number, the positions sluice holds and the feed's next number (`crates/sluice-core/src/home.rs`). True when `cargo test -p sluice-core a_carry_takes_the_feed_its_positions_and_its_next_number` passes.

## 6. sluice outcomes

- [x] 6.1 Add `sluice outcomes [--after <position>] [--json]`, answered by `sluice host`'s `outcomes` ask with no branch lock: every delivery of every branch past the position, in branch then number order, each its submission's record with its `notice` and `delivery`, and `position`, each branch with the number of the last delivery read; a branch the position does not name read from its first; without `--json`, each notice then a `position:` line. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes outcomes_gives_every_delivery_past_a_position` passes.
- [x] 6.2 Make `sluice outcomes` record no hand-over and no confirmation, hold no position for its reader, and give the same deliveries for the same position. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes a_read_past_a_position_moves_nothing` passes.
- [x] 6.3 Refuse a `--after` that is not a list of branches with delivery numbers, with the error document naming `--after`, exit 2. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes a_position_that_does_not_read_is_refused` passes.
- [x] 6.4 Give an unreadable branch in `unread`, keep its number as given in `position`, and exit 3; and with no `sluice host`, start none, say so, and exit 3. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice --test outcomes an_unreadable_branch_keeps_its_place_in_the_position` passes.
- [x] 6.5 Name `sluice outcomes` in `plugins/sluice/skills/using-sluice/SKILL.md`, as the read of a tool that keeps its own position. True when `cargo test -p sluice --test plugin_docs every_command_is_named_in_the_skills` passes.
- [x] 6.6 Document `sluice outcomes` in `site/src/content/docs/reference/commands.md`: its row in the table of commands, and a section with `--after`, the document and its `position`, and its exits. True when `sluice exec bolt/sluices-readers-keep-their-own-positions -- vale site/src/content/docs/reference/commands.md` reports nothing.
