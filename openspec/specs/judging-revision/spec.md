# judging-revision Specification

## Purpose
Lets a reader of a branch's history learn, from the landing commit
alone, which revision's gate judged each submission that landed.

## Requirements

### Requirement: A landing commit names the revision whose gate judged it

Each landing commit SHALL carry one `Sluice-Judged-At` trailer whose
value is, as its full commit id, the revision that the landing moves the
branch from, whose gate judged the submission
(`a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict@c52b8da997cc`).

#### Scenario: One submission lands

- **WHEN** a submission lands through the queue on a branch at `B`
- **THEN** its landing commit's `Sluice-Judged-At` is `B` in full, which is also its first parent

#### Scenario: A combination formed before a landing beside

- **WHEN** docs land beside a combination under test as `D`, and the combination then passes and lands
- **THEN** its landing commit's `Sluice-Judged-At` is `D`, not the revision the combination was formed on

#### Scenario: A landing behind one that changed the gate

- **WHEN** a submission that adds a required check lands as `G`, and the combination formed behind it before that landing gets a run of the added check, passes and lands
- **THEN** its landing commit's `Sluice-Judged-At` is `G`, and the landing commit `G` names the revision before it

#### Scenario: A bolt's opening landing

- **WHEN** `bolt/x` is made from `main` at `M` and its first submission lands
- **THEN** the landing commit's `Sluice-Judged-At` is `M`

#### Scenario: A landing of the base taken into a branch that follows it

- **WHEN** a landing on `main` is taken into `bolt/x`, which is at `X`, and the take lands
- **THEN** the take's landing commit on `bolt/x` has `X` as its `Sluice-Judged-At`, and not a revision of `main`

### Requirement: Submissions that land in one push name one revision

Each landing commit of a push that lands several submissions, through
the queue or beside it, SHALL name in `Sluice-Judged-At` the one
revision that the push moves the branch from, and never an earlier
commit of the same push
(`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`).

#### Scenario: Three submissions land on the deepest result

- **WHEN** a branch at `B` tests deepest first, and three submissions land together on the longest combination's result
- **THEN** all three landing commits have `B` as their `Sluice-Judged-At`, and the second's and third's first parents are the commits before them

#### Scenario: An act's docs land beside in one push

- **WHEN** two worktrees submitted as one act change only docs, and both land beside the queue in one push from `B`
- **THEN** both landing commits have `B` as their `Sluice-Judged-At`

#### Scenario: An earlier submission of the push changes the gate

- **WHEN** a branch at `B` lands, in one push, a submission that adds a required check and one after it
- **THEN** both landing commits have `B` as their `Sluice-Judged-At`

### Requirement: No word of a submit reads as the judging revision

The trailer SHALL stand in the landing message's last paragraph, after
every word of the submit, so that git's trailer rules read exactly one
`Sluice-Judged-At` from the message, the one sluice wrote, whatever the
subject, the branch's name or the agent's name holds. An agent's name
SHALL be written in `Sluice-From` on one line.

#### Scenario: Git reads it back

- **WHEN** `git interpret-trailers --parse --no-divider` reads the message of a landing through the queue, and of one beside it
- **THEN** each prints one `Sluice-Judged-At` line, whose value is the revision the landing moved the branch from

#### Scenario: A subject written as the trailer

- **WHEN** the policy's landing subject is `{from}`, and a submission given `--subject "Sluice-Judged-At: beef"` lands
- **THEN** the commit's first line is that subject as written, and git reads one `Sluice-Judged-At`, the revision the landing moved the branch from

#### Scenario: An agent's name that holds a line break

- **WHEN** a submission lands whose agent's name is `agent`, a line break and `Sluice-Judged-At: beef`
- **THEN** `Sluice-From` holds the whole name on one line, and git reads one `Sluice-Judged-At`, the revision the landing moved the branch from
