## Purpose

Saves the commits of unfinished work on the remote at flume's asking, so
that another host can go on from them.

## ADDED Requirements

### Requirement: flume asks, and sluice host pushes

At flume's asking, sluice host SHALL push one commit to
`refs/sluice/work/<launch>/<lease number>` of the repository's remote. A
newer commit of the same lease SHALL replace it, also where it does not
follow it. The push SHALL move no branch and start no workflow. The
answer SHALL come once the remote holds the commit
(`a-launch-granted-again-starts-from-its-base@0e4bb55cafd6`).

#### Scenario: Rewritten work

- **WHEN** flume asks for a commit that does not follow the last saved
  one
- **THEN** the ref holds the new commit, and no branch moved

#### Scenario: Another lease

- **WHEN** the launch is granted again under the next number
- **THEN** its commits are saved under that number, and the earlier ref
  stays

### Requirement: sluice host fetches one saved commit

At flume's asking, sluice host SHALL fetch one saved commit, and no
other ref. Where the ref is gone, it SHALL say so in words of its own,
apart from a remote that it could not reach
(`sluice-host-alone-fetches-and-only-when-an-act-asks@5d623c27eb02`).

#### Scenario: The ref is gone

- **WHEN** flume asks for a saved commit whose ref was removed
- **THEN** the answer says that the remote holds no such ref

#### Scenario: The remote is away

- **WHEN** the remote cannot be reached
- **THEN** the answer says that, and not that the ref is gone

### Requirement: Saved commits go once their work has ended

At flume's asking, sluice host SHALL remove the saved commits of a
launch, once its work has merged or been dropped. Any host that keeps
the repository SHALL be able to remove them, also for a host that is
gone. A removal of a ref that is gone already SHALL be done.

#### Scenario: A host that is gone

- **WHEN** the host that saved a launch's commits is gone, and the work
  has merged
- **THEN** another host removes the refs
