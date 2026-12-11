# Design

## Context

See proposal.md for why. The change rests on
`a-repositorys-forge-tokens-come-from-the-control-plane-of-its-account@52492d88a962`,
with sluice as the tool that asks;
`a-hosts-attachment-lies-in-flumes-configuration-folder@202176447b49`;
`a-hosts-statement-for-each-call-and-the-sockets-upgrade-comes-from-weir-attach@47e68fef4e8d`;
`flume-host-keeps-each-drives-registered-repositories-in-host-toml@592db89b3a7b`;
`the-host-link-carries-each-repositorys-id-and-earlier-names@0bff3b11f342`;
and `the-host-process-keeps-a-repositorys-token-until-five-minutes-before-its-end@8a2275c80c17`.
It keeps `flume-host-attach-writes-only-host-toml@ad9812e6d985`: sluice
writes nothing in the accounts folder.

Where it stands on main:

- `Bound::bind` (`crates/sluice/src/profiles/mod.rs`) opens
  `github::App` from `[forge]` alone. With no `[forge]`, the binding has
  no identity, and git pushes with the host's own credentials.
- `github::App` (`app.rs`) mints a token with the app's key, or gets one
  from a credential command, and holds it in `Tokens` until five minutes
  before its end.
- sluice host already reads each `host.toml` of flume's accounts folder
  for its stores' sync (`crates/sluice-store/src/drive.rs`, `Stores`),
  with the host's credential store and the host calls' words
  (`Accounts`).
- weir `47487cc3`, sluice's revision, gives `weir_attach::forge_token`,
  which signs the statement, asks `POST /host/v1/forge-token` under
  weir's retry policy, and keeps nothing.

Other tools: the runner's `boomdrive forge-token` asks a control plane
for a token and gives it as a credential helper. Design's ruling is that
no other tool serves sluice a token, so sluice does not name it as a
`[forge] credential`; each tool asks the cloud itself through
weir-attach, the one owner of the call.

## Decisions

1. **The cloud's app is a third way to the app's token.** `App` gains
   `Mint::Cloud`, beside `Mint::Key` and `Mint::Command`, so the cloud's
   token is held, shared across bindings and renewed exactly as a bought
   one is. A refused token is asked afresh of the cloud, as a key buys
   one afresh.
2. **An attached host with no `[forge]` binds the cloud's app.**
   `Bound::bind` opens the cloud's app where the settings name no
   `[forge]` and the stores' accounts folder holds a `host.toml` that
   reads and names a drive, the same test by which sluice host serves a
   drive's store. A `[forge]` wins. A host attached to no drive keeps
   its own credentials. Path not taken: the cloud's app for every host
   with an accounts folder, which would fail every push of a host never
   attached.
3. **The ask goes through the `host.toml` whose drive holds the
   repository.** `Accounts::holding` reads each `host.toml` in the order
   of the accounts' ids, as a drive's store takes its backend
   (`a-drives-store-syncs-through-the-first-accounts-host-toml-that-names-it`).
   The first whose `registered_repositories` names the repository for a
   drive the file names gives the ask, its cloud and its key. A drive's
   value is the array of names that flume host writes, or a table of
   each name to its id and its earlier names `was`; an earlier name
   names the repository too, as the cloud takes an ask under any of them
   (`a-repository-keeps-each-earlier-name`). Where none names it, the
   first file with a drive whose repositories the cloud has not sent
   gives the ask, and the cloud judges it. Where neither, sluice asks the
   cloud nothing and refuses in its own words. Path not taken: asking
   through the first attachment always, which would sign with a key of
   an account that does not hold the repository.
4. **sluice asks on a runtime of its own.** `App` calls are blocking, on
   the host's pool for blocking work, as each call to GitHub runs on the
   client's own current-thread runtime. `Cloud::token` builds a
   current-thread runtime for the ask and drops it after. weir's policy
   tries the ask again; sluice adds no tries of its own.
5. **A refusal stands; an unreachable cloud does not.** A refusal from
   the cloud, a `host.toml` or a key that does not read, and a
   repository no drive holds, are `Withheld`: a read that needed the
   token is a read of the remote refused, logged once for its cause. A
   cloud that weir could not reach fails the call, and a later call asks
   again.
6. **The host holds no id of the cloud's app.** The cloud's app's tokens,
   pauses and bot are kept under `CLOUD_APP`, 0, which GitHub gives no
   app. The bot is read with the token, GraphQL's `viewer`, as under a
   credential command. Where a read tells the app's own check runs from
   others', `App::github_id` reads the app's id once with the token, from
   the bot's slug, and keeps it in the process.

## Risks

- A host whose `host.toml` lacks `registered_repositories` for a drive
  asks the cloud through that file for every repository, and the cloud
  refuses those no drive of the account registers. The refusal names the
  repository in the cloud's words.
- A repository registered to no drive on an attached host with no
  `[forge]` no longer pushes with the host's own credentials. Its
  operator registers it, or names a `[forge]`.
