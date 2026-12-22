The runs of sluice end with its host process, and only a hand-over passes them on. A hand-over covers a new version of sluice. It does not cover a change of the service's own settings, a restart of the machine or the end of the machine. On 2026-12-20, a restart of the sluice service that applied a new service setting cut a check that ran.

So a person or a deploy drains the host before such a restart. A drained host starts no run. Each run that it holds goes to its end. sluice names each run that the host still holds, and says when the host holds none. A new ask waits, and starts when the host takes runs again.

A drain has no time limit of its own and ends no run. The caller chooses how long to wait. A caller that waits no longer opens the host again, or stops sluice on purpose, which ends the runs.

Breaks the rule:
- a run that starts on a drained host
- a drain that ends a run, after any length of time
- a host that says that it holds no run while it holds one
- a drain that waits and does not name the runs that it waits for
- an ask that fails because the host is drained
- a hand-over to another sluice that opens a drained host

Does not break it:
- a new version of sluice that takes over with no drain, because the hand-over passes the runs on
- a stop that a person asks for, which ends the runs
- a run that another host takes while this host is drained
- a preview that stays up on a drained host; sluice names it beside the runs
- an agent that keeps working on the host while its checks wait
- a host that takes runs again after its restart

Source: `sluices-runs-end-with-its-host-process`, `a-newer-command-replaces-an-older-host-process`.
