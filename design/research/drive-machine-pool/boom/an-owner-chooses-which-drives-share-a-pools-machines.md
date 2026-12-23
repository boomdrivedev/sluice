## Context and problem statement

A machine of a pool of hosts keeps a clone of each repository of the drives that the pool serves (`a-host-keeps-a-drive-only-through-its-assignment`). A check on that machine runs under the open executor. The executor keeps the check from each credential of the host (`a-check-never-reaches-a-credential-of-its-host`), and it does not keep the check from the other files of the machine (`an-open-run-is-never-confined-and-every-open-run-has-one-grant`). So a check of one repository can read the clone of another repository on the same machine. Where a pool serves two drives, the code of one drive can read the code of the other.

## Considered options

1. The owner who enrols the pool chooses its drives, and puts two drives in one pool only where the code of each may read the code of the other (chosen).
2. A pool serves one drive.

## Decision outcome

Option 1.

1. The enrolment of a pool names its drives, and an owner signs it. The Machines page says at the choice of drives that a check of one can read the repositories of the others.
2. Two drives whose code must stay apart get two pools.
3. A pool is one trust boundary for reads. No page and no record of sluice says that a pool's machine keeps its repositories apart.

- Not taken: option 2. A team whose drives hold one company's code pays for one warm machine of each system for each drive, about $272 a month for each at us-east-1's prices of 2026-12-19, and gains no boundary that it needs.

## Consequences

- Good: one warm machine of each system serves every drive that may share it.
- Good: a drive that must stay apart has a pool of its own, with no new rule in sluice.
- Bad: the boundary rests on the owner's choice of drives, and sluice does not hold it.
- Bad: inside one drive, a check of one repository can read the other repositories of the drive on that machine.
