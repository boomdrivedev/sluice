# after-merge-checks Specification

## Purpose
Runs the checks that a branch's policy names after each merge, at the merged
commit, with no merge waiting for them, and shows on the branch what they found
(`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`).

## Requirements

### Requirement: A branch's table names the checks that run after each merge

A `[branches."<pattern>"]` table SHALL name the checks that run after each merge
into its branches with `after_merge`, a list of tasks and `#tags` as `require`
names them. A table with no `after_merge`, or an empty one, SHALL run none. A
name that the list gives twice SHALL count once. A name that `require` could not
hold SHALL be refused, naming the table and `after_merge`.

#### Scenario: A list on main

- **WHEN** `[branches.main]` has `require = ["#unit"]` and `after_merge = ["#integration", "app:e2e"]`, and a submission passes `#unit`
- **THEN** it lands, and `#integration` and `app:e2e` are then asked for at the merged commit

#### Scenario: A pattern of branches

- **WHEN** `[branches."bolt/*"]` has `after_merge = ["#integration"]`, and work lands on `bolt/x`
- **THEN** `#integration` is asked for at that commit of `bolt/x`

#### Scenario: No list

- **WHEN** a table writes no `after_merge`, or `after_merge = []`, and work lands
- **THEN** no check is asked for at the merged commit

#### Scenario: A name with a line break

- **WHEN** `[branches.main]` writes `after_merge = ["a:test\nb:test"]`
- **THEN** sluice refuses the policy, naming `[branches."main"] after_merge`

### Requirement: The list is no part of the gate

No submission, combination or landing SHALL read `after_merge` or a result of
its checks to be decided, and none SHALL be undone for one. A failure SHALL
blame no submission, send no notice and start nothing. A fault of the list SHALL
fail no settings check.

#### Scenario: A failure after a merge

- **WHEN** `#4` landed, `#e2e` of the list fails at its commit, and `#5` passes its required checks
- **THEN** `#4` stays landed, `#5` lands, and no session is told of the failure

#### Scenario: A merge while the list runs

- **WHEN** `#integration` runs at the merged commit, and a combination passes its gate
- **THEN** it lands at the round that reads its pass, `#integration` still running

#### Scenario: A submission that names a check nothing gives

- **WHEN** a submission adds `after_merge = ["#nothing"]`, and no task of its tree has that tag
- **THEN** it passes the settings check, and lands once its required checks pass

### Requirement: The lead asks for the list at the merged commit

After a landing, the host that leads the branch SHALL ask for each check of the
list at the commit that the landing made the branch's revision, once. A landing
beside the queue and a take of the branch's base SHALL count as landings. A
branch made or accepted, and a move of the branch that sluice did not make, SHALL
ask for none.

#### Scenario: Work beside the queue

- **WHEN** a submission that no required check reads lands beside the queue
- **THEN** the list is asked for at its merged commit

#### Scenario: A branch just made

- **WHEN** `sluice branch create bolt/x` makes a branch whose table has a list
- **THEN** no check is asked for on `bolt/x` until work lands there

#### Scenario: A host that does not lead

- **WHEN** host A leads `main`, and host B takes a round of it after a landing
- **THEN** A alone asks for the list, and either may run its checks

### Requirement: The list is read from the branch's current revision

sluice SHALL read `after_merge` from the policy at the branch's current
revision, and the tasks of each name from the merged commit that it is asked at.

#### Scenario: The landing that adds the list

- **WHEN** a submission that adds `after_merge = ["#e2e"]` to `[branches.main]` lands
- **THEN** `#e2e` is asked for at its merged commit

#### Scenario: The landing that takes a name off

- **WHEN** a submission that removes `#e2e` from the list lands
- **THEN** `#e2e` is not asked for at its merged commit

### Requirement: Merges that land together ask once

Where one landing lands several submissions, or several landings came since the
list was last looked at, the list SHALL be asked for once, at the newest merged
commit.

#### Scenario: A batch of three

- **WHEN** `#4`, `#5` and `#6` land together on `main`
- **THEN** the list is asked for at the commit of `#6` alone

### Requirement: A lead writes the ask that is missing

A host that comes to lead the branch, or starts again, SHALL ask for the list at
the newest merged commit where the branch's records hold no ask of the list
there. It SHALL ask no second time for one that they hold.

#### Scenario: A stop between the landing and the ask

- **WHEN** the lead stops after it landed `#4` and before it asked, and another host leads, with nothing else in the queue
- **THEN** that host asks for the list at the commit of `#4`

#### Scenario: A start after the ask

- **WHEN** the lead asked for the list, `#e2e` failed, and the host starts again
- **THEN** no check of the list runs a second time at that commit

### Requirement: The list runs as asked checks do

The list's checks SHALL run on the machines that the policy allows for each, by
the claims and signers of any asked check, and take room only after the queue
has taken its own. Each result SHALL be signed under the merged commit. A check
that already runs, passed or failed there SHALL not run again for the list,
whoever asked for it, and an ask for one that the list runs SHALL join it.

#### Scenario: Somebody asked first

- **WHEN** `#e2e` passed at the merged commit by a `sluice check`, and the lead then looks at the list
- **THEN** `#e2e` is not run again, and its status there is passed

#### Scenario: Somebody asked first, and it failed

- **WHEN** `#e2e` failed at the merged commit by a `sluice check`, and the lead then looks at the list
- **THEN** `#e2e` is not run again, and its failure stands on the branch

#### Scenario: Asked for while the list runs it

- **WHEN** the list's `#e2e` runs at the merged commit, and `sluice check <commit> --check '#e2e' --wait` runs
- **THEN** no second run is opened, and the command exits by the run under way

#### Scenario: Room for one

- **WHEN** a host has room for one run, and a combination's run and a check of the list both wait for it
- **THEN** the combination's starts

### Requirement: A check of the list that runs goes on to its end

While a run that the list asked for is taken by a machine, or is to be tried
again for want of a result and a machine may take it, sluice SHALL ask for the
list at no newer commit, and SHALL stop no such run. Once none is, the list SHALL
be asked for at the newest merged commit, where that is a newer one.

#### Scenario: Three merges during one run

- **WHEN** `#e2e` runs at A, and B, C and D land meanwhile
- **THEN** `#e2e` ends at A with its result, and then runs at D, and at neither B nor C

#### Scenario: Nothing landed meanwhile

- **WHEN** the list ends at A, and A is still the newest merged commit
- **THEN** no check of the list is asked for again

#### Scenario: A run that is lost

- **WHEN** the machine that runs `#e2e` at A loses the run, B landed meanwhile, and that machine has no room yet to try it again
- **THEN** the list is not asked for at B until `#e2e` has its result at A

### Requirement: A waiting check of the list moves on to the newest commit

A check that the list alone asked for, and that no machine has taken, SHALL hold
nothing up, but for one to be tried again that a machine may take. Once the list
is asked for at a newer commit, no run of that check SHALL start at the older one.

#### Scenario: A check that no machine may run

- **WHEN** the list is `#e2e` and `app:gpu`, no machine may run `app:gpu`, `#e2e` passed at A, and B lands
- **THEN** both are asked for at B, `#e2e` runs there, and `app:gpu` waits at B and no longer at A

#### Scenario: A machine comes

- **WHEN** a machine that may run `app:gpu` then joins
- **THEN** it runs `app:gpu` at B, and not at A

#### Scenario: No machine is left to try it again

- **WHEN** the one machine that may run `app:gpu` loses its run at A and is gone, and B landed
- **THEN** `app:gpu` is asked for at B, and is not tried again at A

### Requirement: What somebody else asked for stays at its commit

A check of the list that a person or a program also asked for at a commit SHALL
stay asked for there when the list moves on, as any asked check.

#### Scenario: A person asks for a waiting check

- **WHEN** the list's `app:gpu` waits at A, somebody runs `sluice check A --check app:gpu`, and the list is then asked for at B
- **THEN** `app:gpu` still waits at A, and waits at B too

### Requirement: A commit between two runs of the list reads passed over

The status of a check at a merged commit SHALL be `passed_over` where no result
of it counts and no ask of it stands there, and the list asked for it both at an
older commit and at a newer one, or gave it up there while it waited. It SHALL
name the first newer commit that the list asked for it at. sluice SHALL know this
of a branch's last 200 asks of its list. A name asked for there still runs.

#### Scenario: Between two runs

- **WHEN** the list ran `#e2e` at A and then at D, B landed between them, and `sluice check B --check '#e2e' --status` runs
- **THEN** it shows `#e2e` as passed over, naming D, and exits `0`

#### Scenario: Given up while it waited

- **WHEN** the list's `app:gpu` waited at A and moved on to B, and its status at A is read
- **THEN** it is shown as passed over, naming B

#### Scenario: Older than the list

- **WHEN** the status of `#e2e` is read at a commit that landed before the list was first asked for
- **THEN** it is shown as not asked

#### Scenario: Asked for after all

- **WHEN** `sluice check B --check '#e2e'` runs
- **THEN** `#e2e` runs at B, and its status there is no longer passed over

### Requirement: A failure after a merge stands on the branch

`sluice status <branch>` SHALL show each check of the list whose newest result
at a commit that the list asked it at is a failure, with that commit, why, and
where its output is kept. It SHALL show it until the check passes at a commit
that holds that one, whoever asked, or the list no longer names it, however often
the list is asked for since. A run with `--again` SHALL change nothing of it.

#### Scenario: It fails, waits and passes

- **WHEN** `#e2e` fails at A, waits at B, and then passes at C
- **THEN** the status of `main` shows the failure at A until the pass at C, and not after it

#### Scenario: A pass at an older commit

- **WHEN** `#e2e` failed at B, and passes at A, which landed before B
- **THEN** the status still shows the failure at B

#### Scenario: The list drops it

- **WHEN** `#e2e` failed at A, and a landing takes it off the list
- **THEN** the status shows no failure of `#e2e`

#### Scenario: A long time ago

- **WHEN** `#e2e` failed at A, has run at no newer commit, and thirty other asks ended since
- **THEN** the status still shows the failure at A, with its log

#### Scenario: It waits through many merges

- **WHEN** `app:gpu` failed at A, the one machine that may run it is gone, and the list is asked for at 205 newer commits
- **THEN** the status still shows the failure at A, with its log

#### Scenario: Cleared a long time ago

- **WHEN** `#e2e` failed at A, passed at the newer C by a `sluice check`, and then failed at another commit by one, and thirty other asks ended since
- **THEN** the status shows no failure at A

### Requirement: A failure stands while its check runs once more

Where somebody asks once more for a check at a commit that it failed at after a
merge, `sluice status <branch>` SHALL show that failure until the new run ends.
A pass at a commit where the check runs once more SHALL count until then too.

#### Scenario: Asked for once more

- **WHEN** `#e2e` failed at A, and `sluice check A --check '#e2e'` runs
- **THEN** the status shows the failure at A while the new run waits and runs, and shows none once that run ends and the check reads as passed at A

### Requirement: The status shows where the list stands

On a branch whose policy has a list, `sluice status <branch>` SHALL show where
each check of it stands at the newest commit that it was asked for at, and the
newest merged commit where the list has yet to be asked for there. With `--json`
the document SHALL give this and the standing failures under `after_merge`, and
`null` there for a branch with no list. The read SHALL ask for no check and run
no task runner.

#### Scenario: One runs and one passed

- **WHEN** at `b7d2e94`, `#integration` passed and `#e2e` runs
- **THEN** the status of `main` names `b7d2e94`, with `#integration` as passed and `#e2e` as running

#### Scenario: Merges wait for the list

- **WHEN** `#e2e` runs at A, and D is the newest merged commit
- **THEN** the status shows `#e2e` as running at A, and that the list runs next at D

#### Scenario: As a document

- **WHEN** one check of the list failed at an older commit and runs at the newest, and `sluice status main --json` runs
- **THEN** `after_merge` has the form of the example for it, key for key

### Requirement: A name of the list that no task has stops no other

Where no task of the merged commit has a name of the list, or the runner keeps
its every task out of its CI mode, sluice SHALL ask for the list's other checks
there and for none by that name. On the host that leads the branch, the status
SHALL show the name as not asked, saying why. The name SHALL be read again at the
next merged commit.

#### Scenario: One name of two

- **WHEN** the list is `#integration` and `#typo`, and no task of the merged commit has `#typo`
- **THEN** `#integration` runs there, and the status of `main` shows `#typo` as not asked, saying that no task of that commit has it

#### Scenario: The next landing mends it

- **WHEN** a landing then gives a task the tag `#typo`
- **THEN** `#typo` is asked for at its merged commit

### Requirement: A removed branch takes its waiting list with it

Once sluice removed a branch, no check of its list SHALL start or be asked for.
A branch made later under that name SHALL hold no ask and no failure of it. A
check of the list that waits SHALL refuse no removal of its branch.

#### Scenario: A check waits as the branch goes

- **WHEN** the list's `app:gpu` waits on `bolt/x`, and `sluice branch delete bolt/x` runs once its work is in `main`
- **THEN** `bolt/x` is deleted, and `app:gpu` never runs for it

#### Scenario: The name is used again

- **WHEN** `bolt/x` is made again
- **THEN** its status shows no check asked for after a merge, and no failure
