## Context

The person, 2026-12-14: "I think we also need to define team and
individual member access to registries."

A drive's Access page gives a team or a person a role on the drive, by
an owner's signed entry in the ledger
(`a-drives-access-page-lists-its-teams-and-people-side-by-side`,
`the-ledger-holds-each-grant-and-workos-keeps-a-copy`). Every role
carries `boomdrive.read`
(`an-accounts-roles-are-five-sets-of-permissions`). No role carries
`timber.publish`: a host's set and main's publish job's set hold it
(`timbers-permissions-are-a-hosts-alone`,
`a-ci-job-reaches-its-drives-timber-store-by-its-forge-identity`).

## Options

1. The registry reads the drive's grants. Each role downloads, and only
   the drive's machines upload.
2. The registry keeps its own list of who may download and upload.
3. A role that uploads, for a person who pushes by hand.

## Outcome

Option 1.

| Who | Signs in with | Downloads | Uploads |
|---|---|---|---|
| A team or a person with a role on the drive | the person's own key | yes | no |
| A host that serves the drive | its computer key | yes | yes |
| Main's publish job of a repository of the drive | GitHub's token | yes | yes |
| A pool's run of a repository of the drive: a GitHub job, on GitHub's machine or on CodeBuild's | GitHub's token | yes | its run's files, report and signed result alone |
| Another CI job of a repository of the drive | GitHub's token | yes | no |
| A host or job of a drive that follows | its computer key, or GitHub's token | the followed repositories alone | no |
| Anyone | nothing | a public repository alone | no |

```text
boomdrive.read     download · every role carries it
registry.push      upload · a host's set and the publish job's; no role
registry.run       upload a run's files, report and result · a pool's run; no role
registry.public    mark a repository public · owner
registry.delete    delete a version · owner
```

- A team's member reaches what the team's role carries while they are
  on the team (`a-member-reaches-a-drive-only-through-a-grant`).
- A person who wants a new version lands it, and the publish job
  uploads it.
- A pool's run writes no version and moves no channel. A reader takes
  a run's file only by the digest that a trusted pass names, so a run
  that writes false bytes reaches no reader
  (`a-pass-names-the-digest-of-each-file-its-check-made`). The person,
  2026-12-18, chose that a pool's machine uploads its own run's files
  and hand-over (`a-pools-run-hands-over-through-the-drives-registry`).

- Not taken: option 2, a second list of grants beside the drive's.
- Not taken: option 3. A version that no landing made has no trail
  (`publish-refuses-a-revision-that-has-not-landed`).

## Consequences

- Good: one Access page decides who reaches a drive and its registry.
- Good: each version in a registry came from a landing.
- Bad: a person cannot push a package by hand.
