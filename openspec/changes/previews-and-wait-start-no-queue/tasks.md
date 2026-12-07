# Tasks

`<base>` below is `main`.

## 1. The claim

- [ ] 1.1 Propose to Boom, by the boom:proposing-claims skill, a new version of `a-read-of-sluice-changes-nothing@08ee49e27b00` in which `sluice previews` and `sluice wait` start no queue of a repository that has none on the host, and say so (design D5). It names its provenance and rests on `the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9`. Check: `boom show a-read-of-sluice-changes-nothing` gives the version as proposed.

## 2. sluice host starts no queue for a listing or a wait

- [x] 2.1 `no_queue::answer` answers a listing of previews and a wait's step of a repository that the host's index does not list: the listing says that the repository has no queue on this host and exits 0, `[]` under `--json`; the wait says that there is nothing to wait for and exits 1; an index that cannot be read fails with exit 3 (design D1, D2, D3). Check: `cargo test -p sluice --lib no_queue`.
- [x] 2.2 `host_process::answer` asks `no_queue::answer` before `protection::put`, so a listing or a wait of a repository with no queue notes nothing, puts back no hook, binds nothing and takes no pass (design D2). Check: a new test `a_listing_or_a_wait_starts_no_queue` in `crates/sluice/tests/end_to_end/commands.rs`: `sluice exec main -- cargo nextest run -p sluice --features tools --test end_to_end a_listing_or_a_wait_starts_no_queue`.
- [x] 2.3 A listing in a repository with a queue is answered as a change, as before (design D4). Check: `sluice exec main -- cargo nextest run -p sluice --features tools --test end_to_end the_previews_are_answered_by_sluice_host`.

## 3. The site

- [x] 3.1 The site's command reference says that `sluice previews` and `sluice wait` start no queue, and what each says in a repository with none. Check: Vale on the page, `vale --config .vale.ini site/src/content/docs/reference/commands.md`, adds no alert to those the page holds on main.

## 4. The spec

- [ ] 4.1 The change validates and archives. Check: `sluice exec main -- moon run root:changes`.
