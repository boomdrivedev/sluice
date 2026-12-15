## MODIFIED Requirements

### Requirement: Every round reads the branch from its remote
For a branch with a `remote`, a round SHALL ask the remote before it
writes a combination the records lack or a landing, joining an ask
within the floor. Where the ask brings a revision or records other than
those the round decided on, the round SHALL decide again on them, and
SHALL form on the revision brought where it holds the branch's last
landing; one that does not holds the branch (121). Every other read
SHALL be as last fetched, and the policy read from the revision read
(56).

#### Scenario: The remote cannot be reached
- **WHEN** a round that would form a combination asks the remote, and the ask fails
- **THEN** the round forms and lands nothing, its output says the fetch failed, and checks already running keep running

#### Scenario: The remote holds a copy older than the last landing
- **WHEN** the branch's last landing was made in the host's own refs and the remote's branch is a revision that landing descends from
- **THEN** the round forms nothing on the remote's revision, lands nothing, leaves the local branch where it is, and reports both revisions

#### Scenario: A round that waits on its own run
- **WHEN** `main` is on `origin` with a combination under test in a run this host holds, and another host lands on `origin`'s `main`
- **THEN** each round while the run goes reads `main` as last fetched and asks `origin` nothing, and the round after the run ends asks `origin` before it writes its landing, finds `main` moved, and forms the combination again on the revision found

#### Scenario: The remote moved before a round forms
- **WHEN** `main` is on `origin`, a submission is queued, and another host lands on `origin`'s `main` after this host last fetched it
- **THEN** the round asks `origin` before it writes the combination, decides again, and forms it on the revision the other host landed (`a_round_decides_again_on_what_its_ask_brought` in `crates/sluice-core/src/step.rs`)
