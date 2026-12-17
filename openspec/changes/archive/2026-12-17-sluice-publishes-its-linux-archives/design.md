## Context

A publish takes each archive from the cache entry that a passing verdict
of the landing names, and refuses, naming the first entry the store
lacks
(`each-cache-entry-a-branchs-newest-landing-names-stays-in-timbers-store@6084665790f2`).
The Linux archives are built on the pool's runners, whose run job pushes
each entry to `ghcr.io/boomdrivedev/timber` with GitHub's token. The
macOS archive is built on deneb, which signs in to the cloud's registry
as itself and holds no ghcr.io credential
(`a-host-signs-in-to-the-registry-with-its-key-and-a-job-with-githubs-token@9eb29a4551c0`,
`docker-credential-timber-signs-in-to-the-clouds-registry@6f2fe340fbd2`).
The cloud's registry, `registry.timber.dev`, is not live.

## Goals / Non-Goals

**Goals:** every landing that changes sluice publishes, with the two
Linux archives; main's gate spends nothing on an archive nothing
publishes.

**Non-Goals:** bringing the macOS archive back, which design queues as
its own unit; any change to `.github/workflows/`.

## Decisions

1. **The macOS archive leaves the release, not only the acceptance.**
   timber's policy drops it from the component's outputs, the build
   outputs, `forge`'s checks, the acceptance and the GitHub release's
   assets, so no part of a publish names it. Dropping it from the
   acceptance alone would leave an output with no cache entry, which a
   publish refuses. The user, 2026-12-17: "Publish sluice's Linux
   archives now; Mac comes back with the cloud's registry".
2. **main's gate drops `cli:dist-aarch64-darwin`.** A build of it on
   deneb at each landing is spent for nothing, and the person keeps
   expensive checks off deneb. `[systems]` keeps both macOS names, and
   `[pools.forge]` its macOS runner, which nothing dispatches to now.
3. **`root:release` holds the release to the Linux archives.** It fails
   on a component output that is none of them, and on a dist task in
   main's gate whose archive the release does not publish, so the
   archive cannot come back to one file without the other.
4. **The install pages send a Mac to nix or cargo.** The latest release
   has no macOS archive, so a page that downloads one would fail.

## Risks / Trade-offs

- **A pool's macOS runner.** The workflows that `sluice init actions`
  writes download the release archive of the writing sluice's version
  for the runner's system, `sluice-aarch64-darwin.tar.gz` on a macOS
  runner. A workflow written by a version that this change publishes
  fails on a macOS runner. sluice's own pool dispatches no run to its
  macOS runner after this change.
- **A departure from a family rule.**
  `every-family-tool-has-a-command-line-for-each-system-and-a-site@008d87057759`
  asks an archive for each system a tool runs on, and sluice runs on
  macOS. The departure is the user's choice above.
