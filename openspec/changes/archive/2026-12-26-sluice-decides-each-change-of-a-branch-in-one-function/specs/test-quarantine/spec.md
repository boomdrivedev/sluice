## ADDED Requirements

### Requirement: The lead of the default branch decides on the list

The host that leads the repository's default branch SHALL decide on the
list, and a decision SHALL count only from that lead in its term. A host
that finds a flaky test and does not lead the default branch SHALL ask
for the test's quarantine, as `sluice`: the test is then on the list as
found flaky, and waits for that lead.

#### Scenario: A flaky test found by a host that does not lead main

- **WHEN** main is the default branch and host A leads it, and a run of `bolt/x`, which host B leads, gives a flaky test
- **THEN** B asks for the test's quarantine, the list holds the test found flaky, and under auto A quarantines it in its next round of main

#### Scenario: A decision of a lead that was lost

- **WHEN** host A quarantines a test, and host B's take of the lead of main has its place in the store before that
- **THEN** the test stays found flaky on every host

## MODIFIED Requirements

### Requirement: A flaky test is put on the list

On a branch whose policy has a `[quarantine]` table, each test that a
counted run of one of the branch's combinations gives as flaky SHALL be
put on the repository's list as found flaky, naming its task, the branch
and the combination, unless the list holds it found flaky or
quarantined. Only its release SHALL take a test off the list.

#### Scenario: A flaky test found on a bolt

- **WHEN** a run of `bolt/x`, whose policy has `[quarantine]`, passes `app:test` and its report gives `app::cli::a_refund_is_refused` as flaky
- **THEN** the repository's list holds `app:test` `app::cli::a_refund_is_refused` found flaky on `bolt/x`

#### Scenario: A branch with no quarantine table

- **WHEN** a run of `main`, whose policy has no `[quarantine]` table, gives a flaky test
- **THEN** nothing is put on the list

### Requirement: Under auto a flaky test is quarantined at once

Where the list's policy is `"auto"`, a test found flaky SHALL be
quarantined in the round that puts it on the list, where the host of the
round leads the default branch.

#### Scenario: Quarantined in the round that found it

- **WHEN** the list's policy is auto and a round of the host that leads the default branch puts `app:test` `app::cli::a_refund_is_refused` on the list
- **THEN** at that round's end the test is quarantined, by no approver

### Requirement: A quarantined test keeps running and reporting

sluice SHALL never leave a quarantined test out of a run, nor ask its
runner to skip it. The end of each run of a combination SHALL name, with
its check's result, each quarantined test of the check that passed in the
run, and each that failed or was flaky. One that the report does not hold
is in neither list. No other event SHALL record it.

#### Scenario: A quarantined test that passed

- **WHEN** `app::cli::a_refund_is_refused` is quarantined, and a run of main passes `app:test` with that test passed
- **THEN** the run's `v8.RunFinished` names that test in `quarantined_tests_passed` of `app:test`

### Requirement: A quarantined test is released after its passes

An entry SHALL close once its test has passed in `passes_to_release`
runs of the default branch's combinations in a row, counted from the
ends of those runs. A run in which it failed or was flaky SHALL start
the count again, and one whose report does not hold it SHALL leave the
count as it is. A released test found flaky again SHALL be put on the
list again.

#### Scenario: Released after three passes

- **WHEN** `passes_to_release = 3` and a quarantined test passes in three runs of main in a row
- **THEN** its entry closes at the third, and a later failure of it fails its check

#### Scenario: A failure starts the count again

- **WHEN** `passes_to_release = 3` and a quarantined test passes twice on main, fails once, then passes twice
- **THEN** its entry is still quarantined

### Requirement: A report that cannot be read leaves its task unread

A report that is not JUnit XML, or that names more than 100 failed
tests, SHALL leave its task's tests unread, and the task's result SHALL
record why. So SHALL a run that wrote some of the reports that its task
declares and not all, naming one that it did not write. A task whose tests are unread SHALL name no failed or flaky
test, and its outcome SHALL be the runner's.

#### Scenario: A file that is not JUnit

- **WHEN** `app:test` declares `target/junit/app.xml` and its run writes a file whose root is no `<testsuites>` or `<testsuite>`
- **THEN** the result of `app:test` records that its report could not be read, with why, and names no test

#### Scenario: One of two reports is not written

- **WHEN** `app:test` declares `a.xml` and `b.xml`, and its run ends after it wrote `a.xml` with a quarantined test failed
- **THEN** its tests are unread, with `b.xml` in the reason, and `app:test` fails
