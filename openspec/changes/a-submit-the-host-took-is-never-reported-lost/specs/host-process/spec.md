# Spec Delta

## ADDED Requirements

### Requirement: sluice host sends a line every ten seconds while it makes a change

Until `sluice host` answers a change, it SHALL send its client a `stderr` line 10 seconds after the ask and every 10 seconds after. Each line SHALL say where the change stands and how long since the ask. A client that leaves SHALL stop nothing: the change is made, and the host's log says its answer did not reach its client. `sluice submit` SHALL print each line on its standard error as it comes. (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`)

#### Scenario: A submit slower than its client's wait for a line

- **WHEN** a client of another tool asks a submit on the socket of `sluice host`, waits 15 seconds at most for each line, and the push of the submitted head takes 20 seconds
- **THEN** the client reads a `stderr` line within each 15 seconds, each starting `waiting: sluice host`, and then the `submitted` answer with the submission's number (`a_submit_slower_than_its_clients_wait_for_a_line_is_answered` in `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: A change of nearly three minutes

- **WHEN** a change waits 65 seconds for the pass in flight and is made in 110 more, and its client waits 60 seconds at most for each line
- **THEN** the client reads 17 `stderr` lines, the first at 10 seconds saying the change waits for the pass in flight, the seventh at 70 seconds saying it is being made, the last at 170 seconds, and then the answer (`a_change_slower_than_its_clients_bound_for_a_line_is_answered` in `crates/sluice/src/host_process/changes.rs`)

#### Scenario: A change made within ten seconds

- **WHEN** a change is made in 9 seconds, or in 10 as its first line is due
- **THEN** its client reads its answer alone (`a_change_answered_at_once_sends_its_answer_alone`)

#### Scenario: A client that leaves

- **WHEN** a client asks a change and closes its connection before the answer
- **THEN** the change is made to its end, nothing more is sent, and the error the host logs says the answer did not reach its client (`a_client_that_leaves_stops_no_change`)

#### Scenario: A submit says each line as it comes

- **WHEN** `sluice host` sends two `stderr` lines and then a submit's answer
- **THEN** `sluice submit` prints the two lines on its standard error and gives the answer (`a_submit_says_each_line_before_its_answer` in `crates/sluice/src/host_process/client.rs`)

### Requirement: A submit at its live entry's head gives that entry back

A submit SHALL write nothing where its worktree, agent and session have a submission on the branch at its head, after-entries, priority, subject and drive, queued, waiting, testing, passed, landing or refused. It SHALL answer with that submission's number and what is queued ahead of it, and say the head was submitted already: `already_submitted` under `--json`. Any other submit SHALL be submitted anew. (`a-submit-at-its-live-entrys-head-gives-that-entry-back`)

#### Scenario: A submit asked twice at one head

- **WHEN** a worktree's head is queued as submission 1, and the same worktree submits again with nothing committed since, while 1 is queued and again while it is under test
- **THEN** each submit answers submission 1, says the head was submitted already and withdraws nothing, the branch's records are unchanged, and 1 keeps its attempt and its combination under test (`a_submit_asked_again_at_its_entrys_head_gives_that_entry_back` in `crates/sluice-conformance/tests/queue.rs`)

#### Scenario: The same head with another priority

- **WHEN** a worktree's head is under test as submission 1, and the same worktree submits it again with priority 5
- **THEN** a new submission with priority 5 is made, and 1 is withdrawn (`a_submit_asked_again_at_its_entrys_head_gives_that_entry_back`)

#### Scenario: A blamed head submitted again

- **WHEN** a worktree's submission was blamed, and the worktree submits again with nothing committed since
- **THEN** a new submission of the same head is made, with attempt 2, and the blamed one is withdrawn (`a_blamed_head_submitted_again_is_a_new_submission`)

#### Scenario: A slow submit asked again

- **WHEN** a client of another tool asked a submit that `sluice host` made slowly, and `sluice submit main --no-wait --json` then runs in the same worktree
- **THEN** it prints the same number with `already_submitted` `true`, and `sluice status main --all --json` lists that submission alone (`a_submit_slower_than_its_clients_wait_for_a_line_is_answered`)

### Requirement: A submit whose answer is not read says its submission is unknown

Where `sluice submit` sent its ask and cannot read the answer of `sluice host`, it SHALL say that the submission's state is unknown and SHALL name `sluice status <branch>` as the read that settles it. It SHALL exit 3 and SHALL NOT say that the submission was refused. Under `--json`, the error document's `next` SHALL hold `sluice status <branch>`. (`a-submit-whose-answer-is-not-read-says-its-submission-is-unknown`)

#### Scenario: A host process that closes the connection at a submit

- **WHEN** a host process reads a submit to `main` and closes the connection before its answer
- **THEN** the submit fails saying the submission's state is unknown, that the submission may have been made, and that `sluice status main` reads whether it was, with no word of a refusal (`a_submit_whose_answer_is_not_read_says_its_submission_is_unknown` in `crates/sluice/src/host_process/client.rs`)

#### Scenario: A read of a submission's status

- **WHEN** a host process reads `sluice submit main --status` and closes the connection before its answer
- **THEN** the read fails saying that sluice's host process ended before it answered, as any read does
