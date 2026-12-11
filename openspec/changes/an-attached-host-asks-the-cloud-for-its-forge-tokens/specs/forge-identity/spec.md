# Spec Delta

## MODIFIED Requirements

### Requirement: The host names sluice's app
The host's config SHALL accept a `[forge]` table with `app_id` and one
of two ways to the app's token: `key`, the path of the app's private key
on the host, or `credential`, a command that gives the token (record
0108). A key file readable by anyone but its owner SHALL be refused with
a message naming the file and the mode it needs. A host with no
`[forge]` that an account's `host.toml` attaches to a drive SHALL push
as the cloud's app; a host with no `[forge]` attached to no drive SHALL
push with its own git credentials.

#### Scenario: A key others can read
- **WHEN** `key` names a file with mode `0644`
- **THEN** sluice refuses to use it, and the message names the file and `0600`

#### Scenario: No forge table
- **WHEN** the host's config has no `[forge]` table, no `host.toml` attaches the host to a drive, and a branch has a `remote`
- **THEN** sluice fetches and pushes with the host's own git credentials, and `sluice status` says the branch has no identity of its own

## ADDED Requirements

### Requirement: An attached host with no forge table pushes as the cloud's app
On a host that a `host.toml` of flume's accounts folder attaches to a
drive, and whose config has no `[forge]` table, sluice SHALL fetch and
push a branch whose remote is on GitHub with a token that the cloud
mints for that repository alone, asked through weir-attach. A host whose
config has a `[forge]` table SHALL push as the app it names, attached or
not. (`an-attached-host-with-no-forge-table-pushes-as-the-clouds-app`,
`a-repositorys-forge-tokens-come-from-the-control-plane-of-its-account`)

#### Scenario: A landing on an attached host
- **WHEN** a host with no `[forge]` is attached to a drive whose `host.toml` registers `o/r`, and a landing on `main` pushes to `o/r` on GitHub
- **THEN** sluice asks the cloud once for `o/r`'s token, signed in the host calls' scheme, and git pushes `main` with that token, which no file of the repository holds (`a_landing_on_an_attached_host_pushes_with_the_clouds_token` in `crates/sluice/tests/end_to_end/remote.rs`)

#### Scenario: A forge table wins
- **WHEN** an attached host's config names `[forge]` with `app_id = 4242`
- **THEN** the branch's identity is `GitHub app 4242`; with no `[forge]` it is `the cloud's GitHub app`; and with no `host.toml` naming a drive it has none (`an_attached_host_with_no_forge_table_pushes_as_the_clouds_app` in `crates/sluice/src/profiles/mod.rs`)

### Requirement: The cloud is asked through the host.toml whose drive holds the repository
sluice SHALL ask the cloud for a repository's token through the first
`host.toml`, in the order of the accounts' ids, whose
`registered_repositories` names the repository, or an earlier name of
it, for a drive the file names. Where none names it, sluice SHALL ask
through the first file that names a drive whose repositories it holds
no word of. That file's host key SHALL sign the ask.

#### Scenario: The attachment whose drive registers the repository
- **WHEN** two attachments are on the host, and only the second's drive registers `o/r`
- **THEN** sluice asks for `o/r`'s token through the second's `host.toml`, signed by its key (`an_attached_host_asks_the_cloud_for_a_repositorys_token_and_holds_it` in `crates/sluice/src/profiles/github/cloud.rs`)

#### Scenario: A drive whose repositories were not sent
- **WHEN** one attachment's drive has no `registered_repositories` entry, and another's names `o/new` with the earlier name `o/moved`
- **THEN** sluice asks for `o/r` through the first, and for `o/moved` through the second (`a_drive_whose_repositories_were_not_sent_asks_the_cloud`)

### Requirement: The cloud's token is held until five minutes before its end
sluice SHALL hold the cloud's token for a repository in memory alone
until five minutes before its end, as it holds a bought one, and SHALL
write it to no file, git config or log. A commit it pushes SHALL name
the app's bot, read from GitHub with the token.
(`the-host-process-keeps-a-repositorys-token-until-five-minutes-before-its-end`)

#### Scenario: The token held until five minutes before its end
- **WHEN** sluice needs `o/r`'s token at once, 54 minutes later and 56 minutes later, the token ending in an hour
- **THEN** sluice asks the cloud at once and again at 56 minutes, and nothing at 54 minutes; a commit it pushes names `sluice[bot]` (`an_attached_host_asks_the_cloud_for_a_repositorys_token_and_holds_it`)

### Requirement: A repository the cloud gives no token for fails naming it
On an attached host with no `[forge]`, a repository that no drive of the
attachments holds SHALL fail the fetch or push that needs its token,
naming the repository and the accounts folder, and SHALL ask the cloud
nothing. A refusal from the cloud SHALL fail it in the cloud's words,
naming the repository and the `host.toml` it was asked through. Each SHALL
be a refusal of the repository's credentials that stands until the host
or the cloud changes.

#### Scenario: A repository no drive registers
- **WHEN** sluice needs the token of `o/elsewhere`, which no drive of the attachments registers
- **THEN** the call fails with `no drive of this host's attachments in <folder> registers o/elsewhere`, and the cloud is asked nothing (`a_repository_no_drive_holds_and_a_removed_host_are_refused_naming_it`)

#### Scenario: A host the cloud removed
- **WHEN** the cloud refuses the ask with `401` and `removed`
- **THEN** the call fails with `asking the cloud for o/r's token through <host.toml>`, followed by weir's words holding `removed` and the cloud's words (`a_repository_no_drive_holds_and_a_removed_host_are_refused_naming_it`)
