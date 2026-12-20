## Context and problem statement

sluice's CodeBuild pool writes one CloudFormation stack for each repository: a fleet of each Linux system, a run project and a sign project that name the repository, a KMS key, a secret for the GitHub App's key, an S3 bucket and a start role. No one applied it. The person, 2026-12-19: "I don't want to have to set up infrastructure with CloudFormation stacks, one for each repo." The person kept CodeBuild, set up once for the account, and asked on 2026-12-20: "Does it run the same GitHub action or is there different and new code that we have to maintain for both? I feel like if it's on demand, it might as well be an action runner and be compatible, right?"

AWS runs CodeBuild machines as GitHub Actions runners: a CodeBuild project takes the jobs that GitHub queues for it, and a job's label can name a reserved fleet (AWS's documentation, read 2026-12-20).

## Considered options

1. CodeBuild runs the GitHub pool's jobs, as a GitHub Actions runner set up once for the account (chosen).
2. sluice's own CodeBuild stack, made once for the account, which takes the repository at each start.
3. No CodeBuild: a pool of hosts and GitHub's machines alone.

## Decision outcome

Option 1, the person's choice on 2026-12-20: "Yes to your recommendations."

1. CodeBuild is a runner of a GitHub pool. A pool's `runners` names a CodeBuild project for a system, and the workflow that sluice writes runs the pool's run job there:

   ```toml
   [pools.codebuild]
   github = { workflow = ".github/workflows/sluice.yml" }
   signer = "github"
   runners = { linux-x64 = { codebuild = "boomdrive-runners" } }
   ```

2. The run job and the sign job are the GitHub pool's own (`a-launched-run-runs-in-one-job-and-is-signed-in-another`). The sign job runs on GitHub's machine and signs with the workflow's identity, so nothing in AWS holds a key.
3. One CodeBuild project takes the organisation's GitHub jobs, with AWS's GitHub connection. It names no repository (`a-pool-is-set-up-once-for-the-account`).
4. The project runs on demand by default, and a job's label may name a reserved fleet. CodeBuild runs only jobs, so a machine that runs sluice all day is a host, never a CodeBuild machine.
5. sluice keeps no CodeBuild code: no CodeBuild pool type, no `sluice init codebuild`, no stack, start call or sign build of its own, and no key-service signer.
6. The CodeBuild project's role may write the job's logs and nothing else, so a check that reaches the role reaches no secret and no other machine.

- Not taken: option 2. sluice keeps a second way to start and sign a job beside the GitHub pool's, with a key in AWS for each account.
- Not taken: option 3. The person kept CodeBuild for checks that want a clean machine in the customer's own AWS account.

Before: a CodeBuild pool was a type of its own, a stack for each repository, signed with a KMS key that only its sign project's role may use (`a-pools-type-decides-its-signers-type@054d0c87a031`).
Now: CodeBuild runs a GitHub pool's jobs, and the GitHub pool's signer signs them.

## Consequences

- Good: one way to start and sign a job, on GitHub's machines and CodeBuild's alike.
- Good: no key and no copy of the GitHub App's key in AWS.
- Bad: CodeBuild serves only a repository on GitHub.
- Bad: GitHub queues the job before CodeBuild starts a machine, so a run starts some seconds later than a build that the lead starts itself.
