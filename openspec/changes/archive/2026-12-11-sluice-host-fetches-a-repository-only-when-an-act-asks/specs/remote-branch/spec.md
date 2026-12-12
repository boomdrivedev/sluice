## MODIFIED Requirements

### Requirement: Every round reads the branch from its remote
For a branch with a `remote`, a round that acts SHALL ask the remote
before it reads the branch, joining an ask within the floor, and SHALL
form every combination on the revision the ask brought, when that
revision holds the branch's last landing; one that does not holds the
branch, as branch-reading says (121). A round that only waits SHALL
read the branch as last fetched. The policy SHALL be read from the
revision read (56).

#### Scenario: The remote cannot be reached
- **WHEN** a round that acts asks the remote, and the ask fails
- **THEN** the round lands nothing, its output says the fetch failed, and checks already running keep running

#### Scenario: The remote holds a copy older than the last landing
- **WHEN** the branch's last landing was made in the host's own refs and the remote's branch is a revision that landing descends from
- **THEN** the round forms nothing on the remote's revision, lands nothing, leaves the local branch where it is, and reports both revisions

#### Scenario: A round that waits on its own run
- **WHEN** `main` is on `origin` with a combination under test in a run this host holds, and another host lands on `origin`'s `main`
- **THEN** each round while the run goes reads `main` as last fetched and asks `origin` nothing, and the round after the run ends asks `origin` before it lands
