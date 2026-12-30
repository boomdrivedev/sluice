# Previews

```console
$ sluice preview feature/x 2eb676c
preview/2eb676c8e45d of feature/x at 2eb676c: starting
  api  https://api-2eb676c--feature-x--shop.localhost/docs
  web  https://web-2eb676c--feature-x--shop.localhost
  ports: SLUICE_PORT_API=20001 SLUICE_PORT_WEB=20000
```

- Only a revision in the branch's history: queued heads and combinations
  under test are refused.
- Addresses are the policy's templates filled in: `{name.web}` becomes the
  preview's DNS label for port `web`, `{port.web}` its number.
- The policy's `[preview]` table, read from the previewed revision, says how
  to bring the stack up and which addresses to print. With no table, the
  revision is refused.
- States: `waiting` for room, `starting` while its command runs, `up` once
  it exited 0, `failed`. A failed preview is released at once with its output
  kept.
- Asking again for the same revision returns the same preview and starts
  nothing.
- `--drive <id>` names the drive the preview belongs to, as its caller names
  it; its start, up and end go to that drive's store. With none, they go to
  `local`. Asking again keeps the drive it was made with.
- `--wait` returns once the command has ended (exit `1` if it failed);
  `--json` prints one document with `name`, `state`, `addresses`, `ports`,
  `names`, and `output` when failed.
- A preview with a `lease` was asked for from the cloud, through its drive's
  store; the text prints `until <time>` after its state. sluice ends it at
  its lease's end, or sooner when the cloud asks it to stop. A preview that
  `sluice preview` made has no lease.

The cloud asks for a preview through the store of a drive that this
host's `host.toml` names. `sluice host` serves that store from its start
and reads each ask that names this host:

- An ask is taken as `sluice preview <branch> <revision> --drive <drive>`
  would run in the repository it names, found by name without regard to
  case. The preview gets the ask's id and its lease, waits for room in the
  bound as any preview, and its start, up and end go to the drive's store.
- An ask the host can't run is declined once, naming the first thing it
  lacks: no repository of that name, a branch or revision it can't
  preview, no `[preview]` table, or a preview of that revision already
  standing under another id, which stays as it is.
- A stop from the cloud releases the preview as `sluice release` does, or
  ends the ask where its preview never started. It never ends a preview
  that `sluice preview` made.
- At its lease's end the preview is released. An ask whose lease ended
  before it was taken makes nothing.
- A release that fails at a stop or a lease's end holds the preview with
  its failure; `sluice release <preview> --accept-failure` frees it.

```sh
sluice previews [--json]          # every preview on the host; releases failed or orphaned ones first
sluice release preview/2eb676c8e45d   # or: sluice release 2eb676c
```

No round or landing ever releases a preview that is up: release yours when
the person is done. A preview is never a test result and no submission waits
on it.

However a preview goes (released, its command failed, its checkout removed by
hand, or its failed release accepted), sluice first ends every process that
its command left running, then runs the release command where one runs. A
`kill` in that command which finds nothing is a success, so it must not fail
the release; nor must one that asks a server to stop and gets no answer. The
release names each process it ends. One it can't end keeps the preview, until
`--accept-failure` frees it and names what still runs. sluice then removes
what the release command left in the host's container engine, before its ports go: every
container that mounts its checkout or `SLUICE_TMP`, publishes one of its
ports, or carries the label `sluice.place=$SLUICE_PLACE`. Others are left
alone. Label a container that mounts and publishes nothing of the preview's.
A container sluice cannot remove keeps the preview: `sluice release` exits
`1` naming it and the engine's words, and the preview stays listed with that
failure until a later release removes it.

A preview answers "does the work behave?" on the repository's own fakes. It
is not a deployment: infrastructure, permissions and real integrations need
a real environment from a deployment tool.
