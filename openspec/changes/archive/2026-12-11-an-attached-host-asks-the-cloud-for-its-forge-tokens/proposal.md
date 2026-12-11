# Proposal

## Why

A host attached to the cloud holds no App key and no App id
(`a-repositorys-forge-tokens-come-from-the-control-plane-of-its-account@52492d88a962`).
sluice on such a host has only two ways to a token: `[forge] key` and
`[forge] credential`. A Mac attached on 2026-12-11 has repositories
whose rulesets let only the Boomdrive App bypass. Its agent's words:
"sluice can only push as the Boomdrive App if this Mac holds that App's
key or gets tokens from a control plane, and it has neither". So nothing
submitted there lands.

Design ruled (signal
`2026-12-11-boomdrive-design-2e227d07/01-attached-hosts-sluice-asks-no-forge-token`)
that sluice asks the cloud itself, and that no other tool of the host
serves sluice a token. The cloud serves `POST /host/v1/forge-token`
(boomdrive-cloud `0de2e909`), and weir-attach gives the call,
`weir_attach::forge_token`, at the revision sluice already takes,
`47487cc3`.

## What Changes

- **An attached host with no `[forge]` pushes as the cloud's app.**
  Where a `host.toml` of flume's accounts folder attaches the host to a
  drive and the host's settings name no `[forge]`, sluice's identity on
  GitHub is the cloud's app. For each repository, sluice asks the cloud
  for a token through weir-attach, through the `host.toml` whose drive
  registers the repository, signed by that file's host key. sluice holds
  the token in memory alone until five minutes before its end
  (`the-host-process-keeps-a-repositorys-token-until-five-minutes-before-its-end@8a2275c80c17`).
- **A `[forge]` still wins.** A host whose settings name `[forge] key` or
  `[forge] credential` pushes as that app, attached or not. A host that
  no `host.toml` attaches to a drive, with no `[forge]`, pushes with its
  own credentials, as before.
- **A repository the cloud gives no token for fails naming it.** A
  repository that no drive of the attachments registers fails in
  sluice's words, and the cloud is asked nothing. The cloud's refusal,
  of a host it removed among others, fails in the cloud's words through
  weir's. Each names the repository, and each is a standing refusal of
  the repository's credentials.
- The site's configuration reference says each of these under
  `[forge]`.
- The decision is proposed to Boom, and with it a new version of
  `only-sluices-identity-moves-a-branch-on-its-remote` that names the
  cloud's token as one way to sluice's identity.

## Capabilities

### Modified Capabilities

- `forge-identity`: a host attached to the cloud with no `[forge]` pushes
  as the cloud's app, its token for each repository asked of the cloud.

## Out of scope

- `sluice forge check` on an attached host with no `[forge]`. It still
  says the host's config has no `[forge]` table, and checks nothing of
  the cloud's app. A check of the cloud's app's rulesets is a change of
  its own.
- A run build on a CodeBuild pool on an attached host with no `[forge]`.
  The cloud's tokens are ones sluice cannot narrow to `contents: read`,
  so such a host names the app's key, as a host with a credential
  command does.
- A sluice release and the set fix that carry this to the attached Mac.
  They follow this change's landing on main.
- sluice's store schema. It does not change: the cloud speaks versions 1
  to 5.

## Impact

- `crates/sluice/src/profiles/github/cloud.rs` (new), `app.rs`,
  `rest.rs`, `mod.rs`; `crates/sluice/src/profiles/mod.rs`;
  `crates/sluice/src/instance.rs`.
- `crates/sluice-store/src/drive.rs`: `Accounts::attachments`,
  `Accounts::holding` and `Stores::accounts`.
- `Cargo.toml` and `crates/sluice/Cargo.toml`: weir-attach moves to
  sluice's dependencies, and `time` joins them. weir's revision does not
  move.
- Tests in `crates/sluice/src/profiles/github/cloud.rs`,
  `crates/sluice/src/profiles/mod.rs` and
  `crates/sluice/tests/end_to_end/remote.rs`.
- `site/src/content/docs/reference/configuration.md`.
