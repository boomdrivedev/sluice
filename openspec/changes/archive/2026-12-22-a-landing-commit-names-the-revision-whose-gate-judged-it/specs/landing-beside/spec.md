# Spec Delta

## MODIFIED Requirements

### Requirement: A landing beside's result reads as passed with nothing run

A landing beside's commit SHALL carry `Sluice-Submission`,
`Sluice-From` and `Sluice-Judged-At` as any landing's does and no
`Sluice-Tested`, and its `Sluice-Result` SHALL open with `passed (0 run,
0 replayed) beside the queue: no required check reads its changes`. A
landing through the queue SHALL carry `Sluice-Tested` too (23, 140; record 0083).

#### Scenario: A reader of the head reads it as passed

- **WHEN** `git log -1 --format='%(trailers:key=Sluice-Result,valueonly)'`
  reads the branch's head after a landing beside
- **THEN** it prints one line whose first word is `passed`, and
  `%(trailers:key=Sluice-Tested,valueonly)` prints nothing

#### Scenario: A combination lands after a landing beside

- **WHEN** docs land beside a combination under test, and the
  combination then passes and lands as `M`
- **THEN** `M`'s commit carries `Sluice-Tested` naming its combination
  and its own `passed` result, as before

### Requirement: A landing beside names the result that covers it

After those words, a landing beside's `Sluice-Result` SHALL say `;
covered by the result at <revision>, <words>`, where `<revision>` is, in
full, the branch's revision that the result covering the branch's
revision landed as, and `<words>` is that landing's own `Sluice-Result`.
A landing beside after a landing beside SHALL name the same covering
result (23, 70, 140; record 0083).

#### Scenario: Docs landed beside after a tested landing

- **WHEN** a code submission lands through the queue as `L`, its
  `Sluice-Result` `passed (2 run, 0 replayed)`, and a session then
  submits a change to a file no required check reads, which lands beside
  the queue
- **THEN** the docs' landing commit has no `Sluice-Tested`, and its
  `Sluice-Result` is `passed (0 run, 0 replayed) beside the queue: no
  required check reads its changes; covered by the result at <L in
  full>, passed (2 run, 0 replayed)`

#### Scenario: Two landings beside in a row

- **WHEN** two docs submissions land beside the queue one after the
  other on a branch whose last landing through the queue is `L`
- **THEN** both landing commits are covered by the result at `L`, and
  the second's `Sluice-Result` names no revision of the first, which its
  `Sluice-Judged-At` names where they landed in two pushes

#### Scenario: Covered by a combination that landed after a landing beside

- **WHEN** docs land beside a combination under test, the combination
  then passes and lands as `M`, and another docs submission then lands
  beside
- **THEN** the later docs' commit is covered by the result at `M`, with
  `M`'s own words
