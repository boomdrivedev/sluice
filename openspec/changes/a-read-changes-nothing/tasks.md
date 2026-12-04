# Tasks

`<base>` below is `main`.

## 1. Claims

- [ ] 1.1 Propose to Boom, by the boom:proposing-claims skill, the invariant `a-read-of-sluice-changes-nothing`, a new version of `the-service-manager-starts-each-resident@d0e66e466414` in which a read starts no resident on a bare install, and a new version of `the-hook-runs-the-sluice-that-installed-it@10c9c99ccc85` in which a read leaves the hook as it stands (design D8). Each names its provenance and the design's section. Check: `boom show <name>` gives each version as proposed.

## 2. A read starts no sluice host

- [ ] 2.1 `Client::reach_running` reaches the host that answers, an older one handed over once, and gives `None` where none answers or the older one ends; it starts none (design D2). Check: a new unit test `a_read_reaches_only_a_host_that_answers` in `host_process/client.rs`: `cargo nextest run -p sluice a_read_reaches_only_a_host_that_answers`.
- [ ] 2.2 Each read in `asks.rs`, the home view, status, overview, forecast, `sluice submit --status`, inbox, `sluice protect --list`, `sluice forge check` and `sluice pool check`, reaches through `Client::found` and `reach_running`; where none answers, it says that no sluice host runs, naming `sluice daemon` or the service manager, and exits 3, with the error document under `--json` (design D3). Check: a new test `a_read_with_no_host_starts_none_and_changes_nothing` in `crates/sluice/tests/end_to_end/commands.rs`, in a repository whose hooks folder holds a hook that names another sluice, asserting each read's exit and words, no `sluice host` after, the state folder, the hooks and the refs unchanged: `sluice exec main -- cargo nextest run -p sluice --features tools --test end_to_end a_read_with_no_host_starts_none_and_changes_nothing`.
- [ ] 2.3 A subscription whose every folder is a watch starts no host, and a watch asks a pass only on an open subscription (design D2). Check: `a_read_with_no_host_starts_none_and_changes_nothing`, with `sluice overview --json --watch` and `--watch --stdin` among its reads.

## 3. sluice host changes nothing for a read

- [ ] 3.1 `protection::asked` gives a read nothing: status, overview, home, forecast, inbox, `sluice submit --status` and a watch's folder (design D4). Check: `what_each_request_does_with_the_hook` in `host_process/protection.rs`: `cargo nextest run -p sluice what_each_request_does_with_the_hook`.
- [ ] 3.2 `Tasks::kept` answers a read from the task's kept reading, waiting only for a reading that began after a command's last change, and makes no task and sends no job; `reads::answer` notes nothing and takes it, and `Answering::read` takes it for a forecast's second ask too (design D4). Check: new unit tests `a_kept_reading_makes_no_reading_and_no_task` and `a_kept_reading_waits_for_a_changes_reading` in `host_process/tasks.rs`: `cargo nextest run -p sluice a_kept_reading_`.
- [ ] 3.3 A watch's opening calls for no ask; for a watch, `Subscribed::serve` calls `Tasks::watched`, which marks a repository it makes unserved, and sends `Control::Noted`; an unserved repository binds no worker and its looks ask no remote; `note`, `told` and the minute's scan mark it served; the scan keeps each followed repository in the file watch (design D5). Check: a new unit test `a_watch_of_an_unserved_repository_takes_looks_alone` in `host_process/tasks.rs`: `cargo nextest run -p sluice a_watch_of_an_unserved_repository_takes_looks_alone`.
- [ ] 3.4 With `sluice host` running, a status, an overview and a forecast leave a hook that names another sluice, the refs and the index as they were. Check: a new test `a_read_beside_a_host_changes_nothing` in `crates/sluice/tests/end_to_end/commands.rs`: `sluice exec main -- cargo nextest run -p sluice --features tools --test end_to_end a_read_beside_a_host_changes_nothing`.

## 4. The plugin, the skill and the site

- [ ] 4.1 The session start note, where `sluice protect --list` says that no sluice host runs in a worktree with `.config/sluice.toml`, says so and tells the session to land through sluice (design D7). Check: a new case in `plugins/sluice/tests/hooks.sh`: `sluice exec main -- moon run plugin-sluice:hooks`.
- [ ] 4.2 The setup skill starts `sluice daemon` where no `sluice host` runs before `sluice forge check` and `sluice pool check`. Check: `sluice exec main -- moon run plugin-sluice:validate`.
- [ ] 4.3 The site's command reference says that a read starts no host process, and what it says where none runs; `[daemon]` says the same. Check: `sluice exec main -- moon run site:build`.
