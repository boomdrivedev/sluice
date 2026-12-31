# test-quarantine Specification

## Purpose
The quarantine of a flaky test: the test report each task gives, the
repository's list of quarantined tests and the gate that adds to it, how
a branch's gate reads the list, and how a quarantined test keeps running
until its entry closes.

## Requirements

### Requirement: A task's report is the JUnit file it declares as an output

Under the moon runner, a task's report SHALL be each file that the task
declares among its outputs whose name ends in `.xml`, read from the
checkout once the run ends. A file last written before the run started
SHALL not be read. A task that declares no such output SHALL have no
report, and a run under the `command` runner SHALL read no report.

#### Scenario: A declared report is read

- **WHEN** the task `app:test` declares the output `target/junit/app.xml`, and its run writes that file
- **THEN** the result of `app:test` holds what that file says of its tests

#### Scenario: A report left by an earlier run is not read

- **WHEN** `target/junit/app.xml` in the checkout was last written before the run started, and the run did not write it
- **THEN** `app:test` has no report in that run

#### Scenario: No declared report

- **WHEN** the task `site:lint` declares no output whose name ends in `.xml`
- **THEN** its result holds no report and no tests

### Requirement: A report says which tests failed, were flaky or passed

A test of a report SHALL be one `<testcase>`, named by its `classname`
and `name` joined with `::`, or by its `name` alone where it has no
`classname`. A test that holds `<failure>` or `<error>` SHALL have
failed. One that holds `<flakyFailure>` or `<flakyError>` and neither of
those SHALL be flaky. One that holds `<skipped>` SHALL be skipped. Any
other SHALL have passed.

#### Scenario: A test that passed on a retry

- **WHEN** the report holds a `<testcase classname="app::cli" name="a_refund_is_refused">` that holds one `<flakyFailure>` and no `<failure>`
- **THEN** the test `app::cli::a_refund_is_refused` is flaky, and its task's result names it among its flaky tests

#### Scenario: A test that failed every try

- **WHEN** the report holds a `<testcase classname="app::cli" name="totals_add_up">` that holds a `<failure>` and two `<rerunFailure>`
- **THEN** the test `app::cli::totals_add_up` failed, and its task's result names it among its failed tests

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

### Requirement: What is read of a report holds no secret

A test's name, its class in it, and why a report was not read SHALL be
cleaned, before any list, event, answer or log holds them, of each secret
that the run's output is cleaned of
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). `[redacted]`
SHALL stand in its place, so a name is one from run to run, also where each
run is given another value. Tests that differ in such a secret alone SHALL
be one test, read as its worst.

#### Scenario: A test named for a secret

- **WHEN** two runs are each given another value of `APP_PASSWORD`, and a report of each gives the test `app::opens[<value>]` as flaky
- **THEN** each result names `app::opens[[redacted]]` among its flaky tests (`a_name_holds_no_secret_that_its_run_was_given` and `two_names_that_a_secret_alone_parts_are_one_test` in `crates/sluice/src/profiles/moon/junit.rs`)

#### Scenario: A report that does not parse

- **WHEN** the words of why a report was not read quote a tag that holds a secret
- **THEN** the result says why with `[redacted]` in its place (`why_a_report_is_unread_holds_no_secret`)

### Requirement: A report whose secrets are not known is not read

Where what `[tests] toolchain` gave a run is not known, its tests SHALL be
unread, with that as why, so each failure of the task counts.

#### Scenario: What the toolchain gave is not known

- **WHEN** a run's folder does not hold what its toolchain gave it, and `app:test` wrote its report
- **THEN** the result names no test and says why (`what_a_run_left_names_no_secret_it_was_given` in `crates/sluice/src/profiles/checks.rs`)

### Requirement: A result records its tests with its outcome

A result that ran SHALL record the names of the tests its report gives
as failed and as flaky, or why the report could not be read, with the
task's outcome, before the verdict is read. On a branch whose results
are signed, they SHALL be signed with the result. A replay SHALL record
no test.

#### Scenario: A signed result names its failed test

- **WHEN** a run on a branch whose results are signed fails `app:test`, and its report gives `app::cli::totals_add_up` as failed
- **THEN** the signed result of `app:test` names `app::cli::totals_add_up` among its failed tests

### Requirement: The quarantine table spells the list's gate

A `[quarantine]` table in `.config/sluice.toml` SHALL spell the gate of
the repository's list with `policy`, `"auto"` or `"manual"`, `"auto"`
where unwritten, `approvers`, a list of member ids, and
`passes_to_release`, a positive integer, 20 where unwritten. The table
on the repository's default branch's current revision SHALL be the
list's gate. Any other key or value SHALL be refused, naming it.

#### Scenario: An auto list with its default

- **WHEN** main is the default branch and its policy holds `[quarantine]` with no key
- **THEN** the list's policy is auto, any member may approve, and an entry closes after 20 passing runs of main

#### Scenario: A key the table does not take

- **WHEN** the policy holds `[quarantine]` with `require = ["#check-unit"]`
- **THEN** sluice refuses the policy, naming `require` in `[quarantine]`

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

### Requirement: Under manual a flaky test waits for an approval

Where the list's policy is `"manual"`, a test found flaky SHALL be
quarantined only once an approval that the gate counts names its entry:
by one of the table's `approvers`, or any member of the drive where it
names none. Its quarantine SHALL keep each approval that the gate
counted whole: its entry, its approver, when, and its signature. Until
then it SHALL wait, and on a host that reads no approvals every such
test SHALL wait.

#### Scenario: An approval quarantines the test

- **WHEN** the list's policy is manual with `approvers = ["member-7f3a"]`, and `member-7f3a` approves the entry of `app:test` `app::cli::a_refund_is_refused`
- **THEN** the next round quarantines the test, keeping `member-7f3a`'s approval with its time and signature

#### Scenario: An approval by someone else

- **WHEN** the same entry is approved by `member-91c2` alone
- **THEN** the test stays found flaky and waits

#### Scenario: Only the approvals the gate counts are kept

- **WHEN** the list's policy is manual with `approvers = ["member-7f3a"]`, and both `member-91c2` and `member-7f3a` approve the entry
- **THEN** the next round quarantines the test, keeping `member-7f3a`'s approval alone

### Requirement: A quarantined failure fails no required check

On a branch whose policy has a `[quarantine]` table, a failed result
whose report names at least one failed test, each of them quarantined
for its task, SHALL fail no required check: the gate SHALL read it as a
pass of its key. The result SHALL keep its fail.

#### Scenario: Only a quarantined test failed

- **WHEN** `app::cli::a_refund_is_refused` of `app:test` is quarantined, and a combination's run fails `app:test` with that test its only failed test
- **THEN** the combination's `app:test` passes, and its result records the fail and the failed test

#### Scenario: A session's run reads the list as the gate does

- **WHEN** the same test is quarantined, and `sluice exec main` in a worktree runs `app:test`, which fails with that test its only failed test
- **THEN** `sluice exec main` reports `app:test` passed with that test quarantined, and exits as a run whose checks passed

### Requirement: Every other failure counts

A failed result with no report, with an unread report, whose report
names no failed test, or whose report names a failed test that is not
quarantined for its task SHALL fail its check as any failure does. A
test found flaky and waiting for an approval is not quarantined.

#### Scenario: A quarantined test and another fail together

- **WHEN** `app::cli::a_refund_is_refused` is quarantined, and a run fails `app:test` with it and `app::cli::totals_add_up` failed
- **THEN** `app:test` fails, as it would with no quarantine

#### Scenario: A failure the report does not name

- **WHEN** `app:test` fails and its report names no failed test
- **THEN** `app:test` fails

### Requirement: A list that cannot be read lets each failure count

When the gate cannot read the list, each failure SHALL count, and the
verdict SHALL say that the quarantine list could not be read, with why.
A branch whose policy has no `[quarantine]` table SHALL read no list.

#### Scenario: A list in a store that is not open

- **WHEN** `app::cli::a_refund_is_refused` is quarantined, the store that keeps the list cannot be read, and a run fails `app:test` with that test alone failed
- **THEN** `app:test` fails, and the verdict says the quarantine list could not be read and why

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

### Requirement: Status shows the list

`sluice status` SHALL list each test on the repository's list with its
task and state, and say of each test that waits for an approval
`<task> <test> waits for an approval of quarantine <entry> by <who>`,
where `<who>` is the table's one approver, `one of` its approvers where
it names several, or `a member of the drive` where it names none, as a
manual branch's submission that waits says it. `sluice status --json`
SHALL give them as `quarantine`.

#### Scenario: A test that waits

- **WHEN** the list's policy is manual with `approvers = ["member-7f3a"]`, and `app::cli::a_refund_is_refused` of `app:test` is found flaky
- **THEN** `sluice status` says `app:test app::cli::a_refund_is_refused waits for an approval of quarantine` followed by its entry and `by member-7f3a`

#### Scenario: A test that waits for several approvers

- **WHEN** the list's policy is manual with `approvers = ["member-7f3a", "member-91c2"]`, and the same test is found flaky
- **THEN** `sluice status` says it waits for an approval of its entry `by one of member-7f3a, member-91c2`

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
