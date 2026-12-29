# A branch on a remote (GitHub)

**Choose it when** the gated branch's real copy lives on GitHub (or any git
remote) and people pull it from there. Everything still runs on this host.

## Keys

```toml
[branches.main]
remote = "origin"
require = ["#check-fast", "#check-tools"]
```

- Every round fetches the branch from the remote first and forms every
  combination on what the remote holds. The local branch stays put until a
  landing.
- A landing is `git push --force-with-lease`: the remote takes it only if
  the branch has not moved since the combination was formed. It is always a
  fast-forward, so a ruleset that blocks force pushes lets it through. Then sluice
  moves the local branch to match. "landed" is reported only once the remote
  accepted.
- A refused push (someone else pushed, a dropped connection) is logged as
  `refused` and the next round tests again on the new tip. Nothing in the
  queue is lost.
- The queue, the results and the logs stay in sluice's store on the host.
  Beside the branch, sluice pushes only the commits that hosts exchange and
  a ref that names the host leading the branch, under `refs/sluice/`.
  Several hosts share the queue through a drive: see [peers](peers.md).

## Turning it on

sluice reads the policy from the branch before a landing, so the change that
adds `remote` lands on this host only. Push the branch to the remote by hand
that once; sluice pushes every landing after it.

sluice tells which remote a branch is on from every copy of it on the host,
its own and what it last fetched from each remote: a host that has fetched the
branch but whose own copy is old, or from before the policy, needs only a
`sluice refresh <branch>`, which has sluice host fetch it: nothing else on the
host fetches. Two copies naming different remotes are refused, naming both.
A copy whose policy sluice refuses for anything else, such as a table it no
longer keeps, still says which remote the branch is on; the rest of the policy
is judged at the branch's revision on the remote, so pushing a fixed policy
there clears the refusal on every host.

A branch made later under a pattern with `remote`, such as a feature branch, is never
pushed by hand: `sluice branch create <branch> --from main` makes it on the
remote as sluice's app, and `sluice branch delete <branch>` deletes it once it
has landed into `main`. A submission to a branch the remote lacks is refused
with the `sluice branch create` to run.

## GitHub settings

A branch ruleset on the branch (**Settings › Rules › Rulesets**): restrict
updates on, block force pushes on, bypass list sluice's GitHub App alone
([github-app](github-app.md)). The ruleset on a pattern of branches sluice makes also restricts
creations and deletions, since sluice makes and deletes them;
`sluice forge check <branch>` checks it before any branch under it exists. Leave GitHub's merge queue off and require no
status checks on the branch: sluice's gate runs before the push.

Until the app is set up, sluice pushes with the host's own git credentials,
the bypass must hold the user's account, and `sluice status <branch>` says
sluice has no identity of its own. Agents' local updates are then refused
only by the git hook `sluice protect` installs.

## Traps

- A round that cannot fetch lands nothing and says why. Run again once the
  remote answers; running tests keep running. `sluice refresh <branch>` says
  whether the remote answers now, and how old the host's copy is.
- Never press GitHub's merge button on the branch: sluice treats it as the
  branch moving under its queue and retests everything queued.
- A script or a timer that sets this host's copy of the branch itself is
  refused each time it runs: a round sets the copy to each landing.
  `sluice status <branch>` says whether git wrote and under which rule it
  was refused, how many times, the first and the last, until a day passes
  with none. The script itself is told the command that was refused. Stop
  what runs it. A host's checks read `refused_writes` from
  `sluice overview --json` (`branches[].refused_writes`).

Reference: <https://agentplot.github.io/sluice/guides/github/>.
