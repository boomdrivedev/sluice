# Tasks

Work in this change's place on its branch, cut from main. Run suites
through sluice (`sluice exec main`); a quick check may run directly.
Commit by pathspec, Conventional Commits, scoped to the part of the
tree.

## 1. CI tells a landing by its Sluice-Result

- [x] 1.1 In `.github/workflows/ci.yml`, the `landing` job gives as its output `result` the words of the head's first `Sluice-Result` trailer, and empty where it has none; `build`, `fast`, `linux` and `conventional` run where `needs.landing.outputs.result == ''`, and `binaries` goes on without them where it is not; the workflow's comments say what a landing carries through the queue and beside it, and no job reads `Sluice-Tested`. Check: `sluice exec main -- moon run root:format` passes, which runs actionlint.
- [x] 1.2 In `check-release.sh`, run the `landing` job's step on a landing through the queue, a landing beside the queue with no `Sluice-Tested` and a push made by hand, in a scratch folder with git fenced by `tests/git-fence.sh`, and hold each test job and `binaries` to its result; name the fence's files among `root:release`'s inputs in `moon.yml` and say so in its comment. Check: `sluice exec main -- moon run root:release` passes, and fails on main's `ci.yml`, which reads `Sluice-Tested`.
- [x] 1.3 Add the requirement to `release-version`'s delta spec. Check: `sluice exec main -- moon run root:changes` passes.

## 2. The decision goes to Boom

- [x] 2.1 Propose to Boom (`sluices-ci-tells-a-landing-by-its-sluice-result@0a2b699855b8`), with the `boom:proposing-claims` skill and this change as provenance, design decision 1 as one decision binding sluice: sluice's CI tells a push to main that a landing made by its head's `Sluice-Result` trailer and tests it no more, tests whole a push with none, and reads no `Sluice-Tested` for it. Check: `boom show <name>` lists it proposed, binding sluice.
