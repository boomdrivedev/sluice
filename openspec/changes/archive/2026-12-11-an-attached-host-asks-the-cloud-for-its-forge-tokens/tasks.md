# Tasks

Work in the place on `fix/main--an-attached-host-asks-the-cloud-for-its-forge-tokens`,
cut from `main`, the base every `sluice exec` below names. A quick check
runs directly in the place's dev environment. Each commit cites
`a-repositorys-forge-tokens-come-from-the-control-plane-of-its-account@52492d88a962`
and the claims its task names.

## 1. The cloud mints an attached host's tokens

- [x] 1.1 `crates/sluice-store/src/drive.rs` gains `Accounts::attachments`, which `Stores` reads through, `Accounts::holding`, the `host.toml` whose drive holds a repository, and `Stores::accounts` (design, decision 3; cites `a-hosts-attachment-lies-in-flumes-configuration-folder@202176447b49`, `flume-host-keeps-each-drives-registered-repositories-in-host-toml@592db89b3a7b` and `the-host-link-carries-each-repositorys-id-and-earlier-names@0bff3b11f342`).
- [x] 1.2 `crates/sluice/src/profiles/github/cloud.rs` asks the cloud for a repository's token through `weir_attach::forge_token`, on a current-thread runtime of its own, and gives a standing refusal as `Withheld` (design, decisions 4 and 5; cites `a-hosts-statement-for-each-call-and-the-sockets-upgrade-comes-from-weir-attach@47e68fef4e8d`). `App` gains `Mint::Cloud`, `App::cloud`, `App::open_cloud`, `App::named` and `App::github_id`; `rest.rs` tells the app's own check runs by `github_id` (design, decisions 1 and 6; cites `the-host-process-keeps-a-repositorys-token-until-five-minutes-before-its-end@8a2275c80c17`). Tests `an_attached_host_asks_the_cloud_for_a_repositorys_token_and_holds_it`, `a_drive_whose_repositories_were_not_sent_asks_the_cloud` and `a_repository_no_drive_holds_and_a_removed_host_are_refused_naming_it` prove the scenarios "The token held until five minutes before its end", "The attachment whose drive registers the repository", "A drive whose repositories were not sent", "A repository no drive registers" and "A host the cloud removed". Proved by `cargo test -p sluice --lib -- profiles::github::cloud`.
- [x] 1.3 `Bound::bind` in `crates/sluice/src/profiles/mod.rs` opens the cloud's app on a host with no `[forge]` whose accounts folder attaches it to a drive (design, decision 2; cites `an-attached-host-with-no-forge-table-pushes-as-the-clouds-app`). The test `an_attached_host_with_no_forge_table_pushes_as_the_clouds_app` proves the scenario "A forge table wins". Proved by `cargo test -p sluice --lib -- profiles::tests::an_attached_host`.
- [x] 1.4 A test in `crates/sluice/tests/end_to_end/remote.rs`, `a_landing_on_an_attached_host_pushes_with_the_clouds_token`, proves the scenario "A landing on an attached host" against real git, the cloud's stand-in and GitHub's git over HTTP. Proved by `sluice exec main -- cargo test -p sluice --features tools --test end_to_end -- remote::a_landing_on_an_attached_host`.

## 2. The site and Boom

- [x] 2.1 `site/src/content/docs/reference/configuration.md` says, under `[forge]`, that an attached host with no `[forge]` pushes as the cloud's app, how sluice asks for its tokens, that a `[forge]` wins, and how a repository the cloud gives no token for fails. Proved by hand with `vale site/src/content/docs/reference/configuration.md`, with no warning beyond main's.
- [x] 2.2 The decision `an-attached-host-with-no-forge-table-pushes-as-the-clouds-app@74ebfca8e6e8` is proposed to Boom for sluice's forge, and a new version of `only-sluices-identity-moves-a-branch-on-its-remote`, `@f23921c54a20`, names it as its cause, so one accept of the decision accepts both. Proved by `boom show <name>` for each.
- [x] 2.3 The change's specs validate as they would archive. Proved by `openspec validate an-attached-host-asks-the-cloud-for-its-forge-tokens --strict`.
