## Context and problem statement

A run goes to a host of its system, and to a pool only when no such host has room (`a-pool-gets-a-run-only-when-no-live-host-has-room`). A policy has no setting that keeps a check off the hosts. sluice's own policy builds its macOS archive on GitHub's macOS runner so that the host's processor stays free. It does that with a second system name, `pool-macos-arm64`, for the same system as `macos-arm64`, which only the pool's runner claims.

A pool of hosts makes a second need: the cloud's test shards run on a Mac Studio set aside for checks, and never on deneb, though both are `macos-arm64` hosts. The person, 2026-12-20: "The cloud is private. That's why we could do the cloud builds on one of the other machines, like my Mac Studio." The table was named `[place]`, and Flume's place is the worktree where one piece of work runs; the person noted the clash on 2026-12-20.

## Considered options

1. `[runs_on]` lists, for a check, the places where it may run: pool names of the policy, or `"hosts"`.
2. `[runs_on]` names one place for a check: one pool, or `"hosts"`.
3. A second system name, which only the chosen machines claim.

## Decision outcome

Option 1. The person chose it from the researcher's options on 2026-12-15, and the name `[runs_on]`, after GitHub's `runs-on`, on 2026-12-20: "Yes to your recommendations."

1. `[runs_on]` maps a check, by its task, its tag or a pattern, to a list of places. A place is the name of a pool of the policy, of any type, or `"hosts"` for every host whose signer the branch trusts.
2. A check runs only in a place that its list names. A run whose checks name places runs only where every one of its checks may run. A pool of hosts in the list admits only its own machines: no other host claims the run, the lead's own room among them.
3. A check with no entry runs anywhere: on a host first, a machine of a pool of hosts among them, then in the pools that start a job, in the order of the policy.
4. A check keeps its real system name. A system name made only to steer work is not a system.
5. The gate counts a pass of a check only from a signer that the check's `[runs_on]` admits. A host that claims a run in breach of the list signs a pass that counts for no gate.

```toml
[systems]
macos-arm64 = { os = "macos", arch = "aarch64" }
linux-x64 = { os = "linux", arch = "x86_64" }

[runs_on]
"cli:dist-*" = ["github"]
"control-plane:test-*" = ["studio"]
"#check-static" = ["hosts"]

[pools.studio]
hosts = {}
signer = "studio"

[pools.github]
github = { workflow = ".github/workflows/sluice.yml" }
signer = "github"
runners = { macos-arm64 = "macos-15", linux-x64 = "ubuntu-24.04" }
```

- Not taken: option 2. A check cannot name two pools as alternatives.
- Not taken: option 3. One system has two names, and a reader of the policy cannot see why.
- Not taken: the name `[place]`, which says one thing in sluice and another in Flume.

## Consequences

- Good: where a check runs is said once, by name, beside the pools.
- Good: a check can keep to machines that a team set aside, and off every other host of its system.
- Bad: a check placed on pools alone waits when every pool is down, although a host of its system has room.
