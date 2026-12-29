# branch-decisions Specification

## Purpose

Decides each request to a branch, and each result that comes back, in
one queue for that branch and by one function, so that every change of
the branch has one place that made it and one reason.

## Requirements

### Requirement: One queue decides each branch

Each branch SHALL have one queue that decides one message at a time,
against every event of the branch before it. Each command, each answer
of another tool and each end of a run SHALL come through it. No branch
SHALL wait for the turn of another. Only the host that leads the branch
SHALL form, judge and land its combinations and take in its pull
requests
(`weir-resident-gives-each-tool-its-queues-and-runs-its-acts@3b29720a7352`).

#### Scenario: Two branches at once

- **WHEN** a push of `main` hangs, and a submission is made to `bolt/x`
- **THEN** `bolt/x` takes and answers it while the push of `main` still
  runs

#### Scenario: Two commands on one branch

- **WHEN** a submit and a withdrawal of the same work arrive together
- **THEN** one is decided after the other, on the state that the first
  one made

### Requirement: One function gives a change or a refusal

One function SHALL decide each message. From the state and the message
it SHALL give one change of the branch, or a refusal with its reason,
and the acts that the change begins. It SHALL call no Git, no forge, no
other tool and no clock: what it needs of them SHALL be read before its
turn and come with the message
(`each-branchs-queue-is-a-state-machine-built-from-its-events@5dd71e94416f`).

#### Scenario: The same state and message

- **WHEN** the function gets one state and one message twice
- **THEN** it gives the same change, refusal and acts both times

#### Scenario: A refusal

- **WHEN** a withdrawal names a submission that has landed
- **THEN** the function gives a refusal that names the submission and
  why, and no change

### Requirement: A reading that went stale is made again

A message SHALL name the revision or the event that each reading with it
was made on. Where the branch has moved from there, the function SHALL
ask for the reading again and change nothing. After five readings in a
row that went stale it SHALL refuse the message, naming what kept
moving.

#### Scenario: The branch moved during a merge

- **WHEN** a merge was made on one revision, and the branch holds
  another at its turn
- **THEN** nothing is formed from that merge, and it is made again on
  the new revision

#### Scenario: Five in a row

- **WHEN** the branch moves during each of five readings of one request
- **THEN** the request is refused, and the refusal names the branch as
  what moved

### Requirement: The queue goes on while a decision waits to stand

The queue SHALL not wait for the cloud. It SHALL decide the next message
on the state that holds the pending events. Where one of them falls, it
SHALL decide each message that was decided on it again, in order. It
SHALL give no answer, start no act and tell no listener from an event
before that event stands
(`sluice-acts-on-no-decision-that-the-store-can-still-pass-over@ce43a7472fa2`).

#### Scenario: A chain falls

- **WHEN** two decisions are pending, the second made on the first, and
  the first falls
- **THEN** both messages are decided again in order, and neither had
  been answered or acted on

#### Scenario: An answer waits

- **WHEN** a submit's event is pending
- **THEN** the submit has no answer until the event stands

### Requirement: A decision that is too large is made smaller

One landing SHALL take at most 100 combinations, and a branch's window
SHALL hold at most 100. Where the lists of a decision do not fit their
bounds, sluice SHALL form a smaller combination or a smaller landing, or
refuse the request with why. It SHALL never cut a list that a later
decision reads. It SHALL cut only words that a person reads, and say how
much it left out.

#### Scenario: A landing of too many combinations

- **WHEN** 101 combinations in a row have passed
- **THEN** the landing takes the first 100, and the last one lands after
  it

#### Scenario: A long failure

- **WHEN** a failure's words pass their bound
- **THEN** the words are cut, and the text says how much is left out

### Requirement: A take and a submission to the base never run at once

A branch that follows a base SHALL read its base's records itself,
before it takes the base in. A take of the base SHALL wait while a
submission of the branch is in the base's queue, and also where the
base's records cannot be read. A submission of the branch to its base
SHALL be refused while a take of the base into the branch is under test,
and the refusal SHALL name the take
(`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).

#### Scenario: The branch is being submitted

- **WHEN** `bolt/x` is in `main`'s queue, and `main` lands something
  else
- **THEN** the take of `main` into `bolt/x` waits until `bolt/x`'s
  submission has left `main`'s queue

#### Scenario: A take is open

- **WHEN** a take of `main` is open on `bolt/x` with its run started, and
  `bolt/x` is submitted to `main`
- **THEN** the submit is refused, and the refusal names the take

#### Scenario: The base cannot be read

- **WHEN** `bolt/x`'s host cannot read `main`'s records
- **THEN** the take waits, and nothing of it is formed

### Requirement: Submissions keep their order

Submissions SHALL stand by priority, and by number within one priority.
A submission SHALL keep its place when its host stops. A submission
under test SHALL not be overtaken.

#### Scenario: A higher priority while one is tested

- **WHEN** `#1` is under test and `#2` arrives with a higher priority
- **THEN** `#2` stands before every waiting submission and after `#1`

#### Scenario: A host stops

- **WHEN** the host that submitted `#1` stops
- **THEN** `#1` keeps its place, and is tested in its turn

### Requirement: A stop at any moment loses nothing

A stop of sluice host at any moment SHALL drop nothing that the branch's
records hold, and SHALL answer nothing that they do not hold. A stop
before a request's change is written SHALL leave nothing done. A stop
between a change and its act, or between an act and its written end,
SHALL leave the act to be looked at
(`a-crash-a-restart-or-a-new-lead-drops-nothing-that-the-store-recorded@0526831bc14f`).

#### Scenario: weir's four stops

- **WHEN** sluice host is stopped before a commit, before an act runs,
  before an act's end is written and before it reads that something
  changed
- **THEN** each start after it comes to the same end as with no stop,
  with each outside effect made once (`restart_cases` of weir's kit, on
  sluice's own function and acts)
