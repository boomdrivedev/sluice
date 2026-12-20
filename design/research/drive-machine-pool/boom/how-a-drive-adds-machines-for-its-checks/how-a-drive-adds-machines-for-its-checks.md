A drive adds machines for its checks as pools. A pool is a named group of machines where a check may run, and its provider is its type. A pool of hosts holds machines that run sluice as a person's host does: a Mac Studio set aside, or EC2 machines that grow and shrink with the queue. A GitHub pool starts a machine for each run, on GitHub's machines or on CodeBuild's. This narrative explains how each pool is set up once for the account, how a check finds its place, whose results count, and how a pool of hosts grows, shrinks and stays safe. (`pool`, `a-drives-pools-are-set-up-once-for-the-account`)

```mermaid
flowchart LR
  subgraph account["the account"]
    studio["pool studio<br/>a Mac Studio"]
    ec2["pool aws-ec2<br/>EC2, 1 to 10"]
    ledger[("ledger<br/>each machine's key")]
  end
  repo["a repository's policy<br/>signers, pools, runs_on"]
  records[("the branch's records")]
  gh["pool github<br/>GitHub's or CodeBuild's machines"]
  lead["the lead"]
  studio & ec2 -->|"claim runs"| records
  lead -->|"starts a job"| gh
  gh -->|"signed result"| lead
  ledger -->|"whose key counts"| repo
  repo -->|"where a check runs"| records
```

## A pool of hosts

A machine that only builds and tests is an ordinary host: it runs the same tools, holds no agents, and gives all its room to checks. A pool of hosts is a group of such machines. The lead starts nothing for them. Each machine reads the branch's records, sees an open run of its system, and claims it by a write to the records, as a person's host does. (`a-machine-that-only-builds-is-a-host-with-no-agents`, `a-run-is-taken-only-by-a-written-claim`)

A pool's setup lives in the account, never in a repository. A member enrols a pool once on the Machines page, with the drives that it serves. A repository that joins one of those drives reaches every machine of the pool at its next connection, and changes nothing in the pool. sluice on each machine serves each repository that the machine's drives register, though no command runs there. (`a-drives-pools-are-set-up-once-for-the-account`, `a-host-keeps-a-drive-only-through-its-assignment`, `one-sluice-serves-every-repository-on-a-host`)

## Where a check runs

A repository's policy says where each check may run, in `[runs_on]`: a list of its pools, or `"hosts"` for every host it trusts. A check that names a pool of hosts runs on that pool's machines alone, and no other host takes it, the lead among them. A check with no entry runs on a host with room, and goes to a GitHub pool only once it has waited that pool's usual start time. (`a-policy-lists-where-a-check-may-run`, `a-pool-gets-a-run-only-when-no-live-host-has-room`)

The cloud's test shards show it. The cloud is private, so its checks stay off GitHub's machines, and its shards stay off deneb, which runs the agents:

```toml
[signers.sessions]                  # deneb
ssh = "deneb ssh-ed25519 AAAAC3Nza… sluice deneb"

[signers.studio]                    # a Mac Studio, set aside for checks
ssh = "mac-studio ssh-ed25519 AAAAC3Nza… sluice mac-studio"
systems = ["macos-arm64"]

[pools.studio]
hosts = {}
signer = "studio"

[runs_on]
"control-plane:test-*" = ["studio"]

[branches.main]
required = ["#check-static", "#check-binary", "#check-fast"]
trust = ["sessions", "studio"]
```

## Whose results count

A pool's type decides its signer's type. A machine of a pool of hosts signs with its own key. A machine that a team keeps itself can be listed by its key, as deneb is. Machines that come and go are listed nowhere: the policy names the account's trust domain once, and a signer that names a pool of the account's ledger. A pass counts while the ledger holds the machine's key under that pool. So a machine joins and leaves with no landing in any repository, and a leaked key is revoked once, in the ledger. (`a-pools-type-decides-its-signers-type`, `the-accounts-ledger-vouches-for-each-machine-of-a-host-pool`, `a-machine-joins-or-leaves-a-host-pool-with-no-change-to-any-repository`, `a-run-is-taken-only-by-its-system-and-a-listed-key`)

```toml
[account]
domain = "sha256:4c1f…"          # the account's trust domain, by its first entry

[signers.aws-ec2]
pool = "aws-ec2"                 # every machine that the ledger holds under the pool
systems = ["linux-arm64"]

[pools.aws-ec2]
hosts = {}
signer = "aws-ec2"
```

A pool of hosts signs on the machine that ran the check, so the check must never reach the key. The executor keeps every check from the key's file, its credential store, its agent and the host's signing call. A GitHub pool keeps the key in a second job, which runs none of the combination's code. (`a-check-never-reaches-the-key-that-signs-its-result`, `a-launched-run-runs-in-one-job-and-is-signed-in-another`)

## How a machine joins

A member who attaches a machine with an attach code may place it in a pool. A pool at a provider starts its machines with no person at hand, so a member names the identity that its machines run under, such as an AWS role, when they enrol the pool. A machine then joins only by its provider's proof of that identity, and no image holds a secret. The join registers the machine's own key in the ledger under the pool, naming the member, and the machine keeps the pool's drives under that member's assignment. (`a-machine-joins-a-host-pool-unattended-only-on-its-providers-proof`, `a-host-keeps-a-drive-only-through-its-assignment`)

```mermaid
sequenceDiagram
  participant M as a new EC2 machine
  participant C as the cloud
  participant A as AWS
  participant L as the ledger
  M->>C: its new key, and a request that its role signed
  C->>A: who signed this request?
  A-->>C: the enrolled account and role
  C->>L: the machine's key, under pool aws-ec2, by the member who enrolled it
  C-->>M: the pool's drives
```

A new machine copies the drive's trusted results into its build tools' own caches before its first check, so a check that passed anywhere in the drive runs nowhere again. Its compiler's caches start empty and fill with its own builds. (`a-copy-takes-the-drives-results-before-its-first-build`, `timber-carries-no-compilation-cache-between-hosts`)

## How a pool of hosts grows and shrinks

A pool at a provider keeps one warm machine of each system that it runs, and grows up to its maximum. The warm machine takes a check at once on warm caches, leads a branch whose lead has gone, and sees the checks that wait. A pool at zero would have no machine to see them, and each first check would pay a boot and a cold build. (`a-host-pool-keeps-one-warm-machine-of-each-system`)

The pool's own machines grow and shrink it. A machine that sees checks of its system wait past the pool's usual start time, with no machine free, sets the provider's count to the machines that the pool needs. A machine past the minimum that held no run for its idle time ends itself. The provider holds the minimum and the maximum. No run is cut off, and nothing outside the customer's cloud account starts or ends a machine. (`a-host-pools-own-machines-grow-and-shrink-it`, `a-host-pools-machine-leaves-only-while-it-holds-no-run`, `a-paid-machine-takes-only-work-that-has-waited`)

```toml
# the host's own settings, on each machine of the pool
[pool]
name = "aws-ec2"
grow = ["aws", "autoscaling", "set-desired-capacity",
  "--auto-scaling-group-name", "aws-ec2", "--desired-capacity", "{count}"]
leave = ["aws", "autoscaling", "terminate-instance-in-auto-scaling-group",
  "--instance-id", "{machine}", "--should-decrement-desired-capacity"]
idle = "10m"
```

A machine that leaves ends its signs of life in every repository and store, and the account removes it. Its passes signed before it left keep counting. (`a-host-that-leaves-leaves-no-sign-of-life-behind`)

## GitHub's pools, on GitHub's machines and CodeBuild's

A GitHub pool starts a job for each run, from the one workflow that sluice writes. The run job holds no key, and the sign job signs with the workflow's identity. CodeBuild runs the same jobs as a GitHub Actions runner, set up once for the account, so sluice keeps no CodeBuild code and nothing in AWS holds a key. Each such pool names the setup of its machines, holds the sandbox as the run's own machine where GitHub makes one for the run, and hands its result over through the drive's registry. (`codebuild-runs-the-github-pools-jobs`, `a-pool-names-the-setup-of-its-machines`, `a-pools-runner-holds-the-sandbox-as-the-runs-own-machine`, `only-a-drives-machines-upload-to-its-registry`)

```toml
[pools.codebuild]
github = { workflow = ".github/workflows/sluice.yml" }
signer = "github"
runners = { linux-x64 = { codebuild = "boomdrive-runners" } }
```

A host signs in to the drive's registry with its own key, a machine of a pool of hosts among them. A GitHub job signs in with GitHub's token, on GitHub's machines and on CodeBuild's. sluice's setup commands call the forge and no other service. (`a-host-signs-in-to-the-registry-with-its-key-and-a-job-with-githubs-token`, `a-setup-command-runs-in-sluice-host-with-the-callers-token`)
