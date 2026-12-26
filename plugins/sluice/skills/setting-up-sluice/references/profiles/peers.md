# Many hosts: signers and systems

**Choose it when** sessions on more than one host submit to the same branch,
when an agent should be able to submit and switch its host off, or when a
check must pass on more than one system (Linux and macOS, x86 and ARM).
Every host runs the same sluice, and they share the queue through a drive
that syncs.

## What turns it on

Two things, and both are needed:

- **One drive.** Each host is attached to the same drive, which registers
  the repository. The queue of each branch is in the drive's store, which
  syncs between them. A host with a store of its own shares no queue: its
  submit to a branch that another host leads is refused and names that
  host.
- **Signers.** A branch with a `remote`, in a policy that has a `[signers]`
  table, counts only results that a signer it trusts signed. Without
  `[signers]`, `trust` lists executor kinds, and a host counts only the
  results in its own store. Add signers in one reviewed landing that also
  rewrites `trust`.

## Keys

```toml
[systems]
linux-x64   = { os = "linux", arch = "x86_64" }
macos-arm64 = { os = "macos", arch = "aarch64" }

[signers.box]                    # a standing executor of the operator's
ssh = "exec@build-1 ssh-ed25519 AAAA..."
confined = true                  # its checkouts are containers no session reaches
systems = ["linux-x64"]

[signers.mac]                    # a Mac standing executor
ssh = "exec@mac-1 ssh-ed25519 AAAA..."
confined = true
systems = ["macos-arm64"]

[signers.sessions]               # the hosts agents work on
ssh = ".config/sluice.sessions"  # one allowed-signers line per host
confined = false

[branches."feature/*"]           # a placeholder: the project's own pattern
remote = "origin"
require = ["#check-fast"]
trust = ["sessions", "box", "mac"]   # no systems: a pass from any one

[branches.main]
remote = "origin"
require = ["#check-fast", "cli:build"]
trust = ["box", "mac"]
confined = true
systems = ["linux-x64"]

[branches.main.systems_for]
"cli:build" = ["linux-x64", "macos-arm64"]
```

- `trust` lists signer names. A result counts only when a signer the branch
  trusts signed it. A branch with a remote and no `trust` trusts no signer.
- `confined = true` counts only results whose signer has `confined = true`.
  Say it of a signer only when no session can reach its checkouts: a box
  that runs no sessions.
- `systems` is what every required check must pass on; `systems_for` names
  other systems for one check. A check with neither takes one pass from any
  system. Each system is one more run per combination.
- A replay from the task runner's cache counts only when a trusted signer
  recorded a pass for that key on that system. `cache` in `trust` is
  ignored, with a warning.
- A run waits for a host of its system whose signer the branch trusts, up to
  the branch's `timeout`. A pool on GitHub Actions takes a run no host has room
  for.

## The host's own settings

In each host's own file, `~/.config/sluice/config.toml`, or where that host's
configuration is managed; check which on each host first (the skill's step 6,
*The host's file*):

```toml
[signing]
signer = "box"                     # the policy's name for this host's key
key = "~/.config/sluice/signing"   # an SSH private key, mode 0600

[runs]
systems = ["linux-x64"]            # default: the one system the host is
cores = 12                         # the gate's allocation: the cores sluice may use
memory = "48G"                     # and the memory; each defaults to what the host gives sluice

[peers]
lease = "5m"   # how long a quiet host leads a branch before another takes the lead
alive = "2m"   # how often this host shows it is alive; a claim lapses after it
name = "build-1" # default: the host name; set it when two hosts share one
```

sluice's host process on a host with `[signing]` claims the runs its
signer counts for, while it runs. A host with no `[signing]` records nothing
on a branch with signers, and says so.

Each host's connection to the drive's store gives its allocation, the cores and memory its
runs hold, and its even share: `cores` divided by `[runs] max`, the cost
of a check whose repository declares none. The lead reads each host's
room against a run's cost on that host, in cores and in memory.

## Set it up, in order

Each step needs the one before it. Do the host steps on every host that
will submit or run checks. First, attach each host to the drive, and have
the drive register the repository. A repository moves to a drive only while
its queues are empty: land or withdraw what is open first.

1. **On each host, make its signing key.** sluice signs with no
   passphrase to type and refuses a key whose mode is not `0600`:

   ```sh
   ssh-keygen -t ed25519 -N "" -C "sluice $(hostname -s)" -f ~/.config/sluice/signing
   chmod 600 ~/.config/sluice/signing
   ```

2. **On each host, name its signer and key** in its own file (`[signing]`,
   above), or, where a tool manages the host's configuration, have the user
   add it there. Keep the key itself out of any store everyone may read. The signer is the name the policy will give it:
   one per kind of host, such as `box` for hosts that run no agents and
   `sessions` for the hosts agents work on. Where the host attached to its
   drive under another name than its host name, set `[peers] name` to the
   name it attached under: the cloud refuses any other. On a host that runs only some of the policy's
   systems, set `[runs] systems`; sluice refuses a system the host is not.

3. **Collect each public half as an allowed-signers line**, the principal
   first (any label; sluice shows it, never checks it):

   ```sh
   echo "$(hostname -s) $(cat ~/.config/sluice/signing.pub)"
   ```

   One host per signer goes inline (`ssh = "<line>"`). Several hosts of one
   signer, usually the session hosts, go one line each in a file in the
   repository, named by `ssh = ".config/sluice.sessions"`. Adding a host
   later is a landing that adds its line.

4. **Land the policy in one change**: `[systems]` if checks need more than
   one, `[signers]`, and every branch with a remote rewritten from
   executor kinds to signer names in `trust`, with `confined = true` where
   it said `trust = ["confined"]`. Drop `cache` from `trust`. Land it
   through sluice as any change; the gate that tests it is the branch's
   current one. The queue stays where it is. Results that nobody signed
   count no more, so each check runs once more under a signer.

5. **Start the standing executors.** On each host that should take runs
   without a session waiting, keep a clone of the repository, and have a
   command of sluice's run in it whenever the host should take work:
   `sluice status` from whatever wakes the host, or the wake the
   deployment names. That command starts sluice's host process, which
   nothing installs: it takes the runs of its systems that its signer
   counts for, earliest first, up to `[runs] max`, and ends once none is
   left for it.

6. **Check it.** `sluice overview` lists each host of the drive, with
   its signer, system, runs held and room. `sluice status <branch>` warns
   of anything in the policy it ignored. A session host with no
   `[signing]` says on every run that it records nothing. Then submit a
   harmless change with `--no-wait`, close the session, and see
   `sluice status <id>` read `landed` from another host.

What can go wrong:

- **Nothing runs a check on one system.** No trusted signer may claim it,
  or no host of it is up; the run waits until the branch's `timeout` and
  then fails naming the check and system.
- **A host's results never count.** Its signer is not in the branch's
  `trust`, or its key's line is not in the policy on the branch's current
  revision, or the branch has `confined = true` and its signer does not.
- **A submit is refused and names another host.** That host leads the
  branch from a store that doesn't sync with this one's. Attach both to one
  drive, or have the operator run `sluice branch lead <branch> --from
  <host>` here, which names the submissions that stay behind.
- **Two hosts go by one name.** Attach one of them to the drive again under
  a name of its own, and set that as its `[peers] name`.
- **A status says that the cloud holds this host under another name.** Write
  the line that the status gives under `[peers]` in this host's own file,
  then run `sluice host --stop`. The next command starts it again.
