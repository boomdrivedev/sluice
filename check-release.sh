#!/bin/sh
# shellcheck disable=SC2016 # The workflow's lines name their own $TAG.
# The workflow releases as `a-release-tags-a-release-commit-off-main` and
# `a-build-takes-its-version-from-its-tree` have it, read from
# .github/workflows/ci.yml's text, job by job:
#   binaries      writes the release's version (set-version.sh), builds by
#                 cargo for its target, given nothing, and fails unless the
#                 binary says that version; installs and runs no Nix, so
#                 that run is on a runner with nothing in /nix/store, and
#                 builds Linux's against musl alone;
#   release       writes the version, commits the files set-version.sh lists
#                 by path as `chore(release): $TAG`, tags that commit,
#                 pushes the tag alone, with no branch and no force, and
#                 publishes the GitHub release at the tag it pushed;
#   version       reckons the next version from the newest tag, which is off
#                 main's history, by next-version.sh, which
#                 root:next-version tests;
#   conventional  checks the commits since the newest v* tag by version,
#                 never `git describe`'s;
#   landing       tells a push that a landing made by its head's
#                 Sluice-Result trailer, which every landing writes, run on
#                 three heads: a landing through the queue and a landing
#                 beside it, which has no Sluice-Tested, each give their
#                 result, and a push made by hand gives none; build, fast,
#                 linux and conventional run only where it gives none, and
#                 binaries goes on without them where it gives one;
# the workflow's runs of pushes go one at a time in one group, queued and
# never cancelled for a later push's, and no job names a group of its own,
# which would wait on its own run; and no line of the workflow names
# SLUICE_VERSION or --impure, so no build is given its version. actionlint, under root:format, reads the workflow's
# keys, expressions and shell; it cannot say what a release's steps must
# be. Each failure is one line, release: <job>: <what>.
set -u
root=$(cd "$(dirname "$0")" && pwd)
cd "$root" || exit 1
workflow=.github/workflows/ci.yml
status=0
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

fail() {
  echo "release: $1: $2" >&2
  status=1
}

# The job $1's lines, from `  <job>:` to the next job at that indent, each
# shell line continued by `\` joined to the next, its leading space and a
# step's `- run: ` taken off.
job() {
  awk -v job="  $1:" '
    $0 == job { on = 1; next }
    on && /^  [a-z][a-z-]*:$/ { exit }
    on {
      line = $0
      sub(/^[ \t]+/, "", line)
      sub(/^- run: /, "", line)
      if (held != "") line = held " " line
      if (line ~ /\\$/) {
        sub(/[ \t]*\\$/, "", line)
        held = line
        next
      }
      held = ""
      print line
    }
  ' "$workflow"
}

# The number of the first of the lines $1 that is $2 exactly, or holds
# the fixed text $2 where $3 is `in`; empty where none is.
at() {
  if [ "${3:-}" = in ]; then
    printf '%s\n' "$1" | grep -nF -- "$2" | head -n 1 | cut -d : -f 1
  else
    printf '%s\n' "$1" | grep -nxF -- "$2" | head -n 1 | cut -d : -f 1
  fi
}

# Whether the steps $2 come in order in the job $1, each a line number,
# naming each step's words in $3 to $n; says which is missing or out of
# order.
ordered() {
  name=$1
  shift
  previous=0
  said=""
  for step in "$@"; do
    number=${step%%:*}
    words=${step#*:}
    if [ -z "$number" ]; then
      fail "$name" "runs no $words"
      return
    fi
    if [ "$number" -le "$previous" ]; then
      fail "$name" "runs $words ahead of $said, which it must follow"
      return
    fi
    previous=$number
    said=$words
  done
}

binaries=$(job binaries)
release=$(job release)
version=$(job version)
conventional=$(job conventional)
for name in binaries release version conventional; do
  [ -n "$(job "$name")" ] || fail "$name" "the workflow has no such job"
done

# binaries: the release's tree, built with nothing given, saying its
# version on a runner with nothing of Nix's, Linux's static.
ordered binaries \
  "$(at "$binaries" 'sh set-version.sh "${TAG#v}"'):sh set-version.sh \"\${TAG#v}\"" \
  "$(at "$binaries" 'cargo build --release --locked -p sluice --target "$TARGET"'):cargo build --release --locked -p sluice --target \"\$TARGET\"" \
  "$(at "$binaries" 'test "$("target/$TARGET/release/sluice" --version)" = "sluice ${TAG#v}"'):test that target/\$TARGET/release/sluice --version says sluice \${TAG#v}"
if printf '%s\n' "$binaries" | grep -qE 'install-nix-action|(^|[ ;&|(])nix( |$)'; then
  fail binaries "installs or runs Nix: the binaries it builds must run, and run there, on a runner with nothing in /nix/store"
fi
targets=$(printf '%s\n' "$binaries" | sed -n 's/^target: *//p')
[ -n "$targets" ] || fail binaries "names no target in its matrix"
for target in $targets; do
  case $target in
  *-linux-musl) ;;
  *-linux-*) fail binaries "builds $target: Linux's binaries are static, against musl" ;;
  esac
done

# release: the release commit, its tag pushed alone, the release at the tag.
commit=$(printf '%s\n' "$release" | grep -nE 'commit .*-m "chore\(release\): \$TAG" .*-- "\$\{files\[@\]\}"$' | head -n 1 | cut -d : -f 1)
ordered release \
  "$(at "$release" 'sh set-version.sh "${TAG#v}"'):sh set-version.sh \"\${TAG#v}\"" \
  "$(at "$release" 'sh set-version.sh --files' in):the files of sh set-version.sh --files" \
  "$commit:git commit -m \"chore(release): \$TAG\" -- the files set-version.sh lists" \
  "$(at "$release" 'git tag "$TAG"'):git tag \"\$TAG\"" \
  "$(at "$release" 'git push origin "refs/tags/$TAG"'):git push origin \"refs/tags/\$TAG\", the tag alone" \
  "$(at "$release" 'gh release create "$TAG" --verify-tag' in):gh release create \"\$TAG\" --verify-tag"
if printf '%s\n' "$release" | grep -E 'commit ' | grep -Eq '(^| )(-a|--all|-am)( |$)'; then
  fail release "commits with -a: it commits the files set-version.sh lists, by path"
fi
pushes=$(printf '%s\n' "$release" | grep -cE '(^|[ ;&|])git( -c [^ ]+)* push( |$)')
if [ "$pushes" -ne 1 ]; then
  fail release "pushes $pushes times: its one push is the tag, alone"
fi
printf '%s\n' "$release" | grep -E 'git( -c [^ ]+)* push( |$)' | while IFS= read -r push; do
  [ "$push" = 'git push origin "refs/tags/$TAG"' ] ||
    echo "release: release: pushes other than the tag alone, with no branch and no force: $push" >&2
done
if printf '%s\n' "$release" | grep -E 'git( -c [^ ]+)* push( |$)' | grep -vxqF 'git push origin "refs/tags/$TAG"'; then
  status=1
fi
if printf '%s\n' "$release" | grep -qF -- '--target'; then
  fail release "names a --target: the release is published at the tag it pushed"
fi

# version and conventional: reckoned from the newest tag by version.
[ -n "$(at "$version" 'sh next-version.sh' in)" ] ||
  fail version "runs no sh next-version.sh"
[ -n "$(at "$conventional" "git tag --list 'v*' --sort=-v:refname" in)" ] ||
  fail conventional "does not start at the first of git tag --list 'v*' --sort=-v:refname"
if printf '%s\n' "$conventional" | grep -qF 'git describe'; then
  fail conventional "runs git describe: the newest tag is off main's history"
fi

# landing: its step run on the head of each kind of push, then each job
# that tests gated on its result. The step is the lines of the landing
# job's `run: |`, run by bash as the runner runs a step, in a folder that
# is no repository, its git fenced (tests/git-fence.sh).
landing=$(job landing)
[ -n "$landing" ] || fail landing "the workflow has no such job"
awk '
  $0 == "  landing:" { on = 1; next }
  on && /^  [a-z][a-z-]*:$/ { exit }
  on && $0 == "        run: |" { step = 1; next }
  step && /^          / { sub(/^          /, ""); print; next }
  step { exit }
' "$workflow" >"$scratch/step.sh"
[ -s "$scratch/step.sh" ] || fail landing "has no step that runs a script"
[ -n "$(at "$landing" '- id: trailer')" ] || fail landing "has no step trailer"
[ -n "$(at "$landing" 'result: ${{ steps.trailer.outputs.result }}')" ] ||
  fail landing "gives no output result from its step trailer"
[ -n "$(at "$landing" 'MESSAGE: ${{ github.event.head_commit.message }}')" ] ||
  fail landing "gives its step no MESSAGE, the head commit's message"
sh "$root/tests/git-fence.sh" "$scratch" >"$scratch/gitconfig"
mkdir -p "$scratch/home"

# The result the landing job's step writes for a head whose message is $1.
result_of() {
  : >"$scratch/output"
  (
    cd "$scratch" || exit 1
    unset GIT_ALLOW_PROTOCOL BASH_ENV
    HOME="$scratch/home" GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL="$scratch/gitconfig" \
      MESSAGE="$1" GITHUB_OUTPUT="$scratch/output" bash -e "$scratch/step.sh"
  ) || echo "release: landing: its step fails on the head: ${1%%
*}" >&2
  sed -n 's/^result=//p' "$scratch/output"
}

queue='chore(land): #80 bolt/a-change

Sluice-Submission: 80
Sluice-From: bolt/a-change (pull/435)
Sluice-Tested: 265c389d0bb2aa7a33cb14f42883f6d1c497a549
Sluice-Result: passed (6 run, 1 replayed)'
beside='chore(land): #81 docs/a-page

Sluice-Submission: 81
Sluice-From: an-agent (docs/a-page)
Sluice-Result: passed (0 run, 0 replayed) beside the queue: no required check reads its changes; covered by the result at 84b0e848, passed (3 run, 0 replayed)'
hand='fix(cli): a fix pushed by hand

Co-Authored-By: A Person <a.person@example.invalid>'
got=$(result_of "$queue")
[ "$got" = 'passed (6 run, 1 replayed)' ] ||
  fail landing "gives '$got' for a landing through the queue, not its Sluice-Result: CI would test it again"
got=$(result_of "$beside")
[ "$got" = 'passed (0 run, 0 replayed) beside the queue: no required check reads its changes; covered by the result at 84b0e848, passed (3 run, 0 replayed)' ] ||
  fail landing "gives '$got' for a landing beside the queue, which has no Sluice-Tested, not its Sluice-Result: CI would test it again"
got=$(result_of "$hand")
[ -z "$got" ] ||
  fail landing "gives '$got' for a push made by hand: CI would release it untested"

# Each job that builds or tests runs only where the landing gave no
# result, on a condition with no `||` that would run it for a landing too.
for name in build fast linux conventional; do
  condition=$(job "$name" | sed -n 's/^if: //p')
  case $condition in
  *"needs.landing.outputs.result == ''"*) ;;
  *) fail "$name" "runs whatever the landing gave: its if holds no needs.landing.outputs.result == ''" ;;
  esac
  case $condition in
  *'||'*) fail "$name" "runs on a condition with ||, which can test a landing again: $condition" ;;
  esac
done
[ -n "$(at "$binaries" "needs.landing.outputs.result != ''" in)" ] ||
  fail binaries "waits on the tests for a landing too: its if holds no needs.landing.outputs.result != ''"

# The whole workflow: a push's run waits for the one before it, in one
# group, so its version job reckons from the tags the release before it
# pushed; a pull request's run waits for none.
group="group: \${{ github.event_name == 'push' && 'release' || format('pull-request-{0}', github.run_id) }}"
concurrency=$(awk '/^concurrency:$/ { on = 1; next } on && /^[^ ]/ { exit } on { sub(/^ +/, ""); print }' "$workflow")
[ -n "$(at "$concurrency" "$group")" ] ||
  fail workflow "puts the runs of pushes in no one group: concurrency's $group"
[ -n "$(at "$concurrency" 'cancel-in-progress: false')" ] ||
  fail workflow "cancels a push's run for a later push's: concurrency's cancel-in-progress: false"
grep -nE '^    concurrency:' "$workflow" | while IFS= read -r line; do
  echo "release: workflow: a job names a group of its own, at line ${line%%:*}, which waits on its own run" >&2
done
if grep -qE '^    concurrency:' "$workflow"; then
  status=1
fi

# The whole workflow: no build given its version.
grep -nF 'SLUICE_VERSION' "$workflow" | while IFS= read -r line; do
  echo "release: workflow: names SLUICE_VERSION, at line ${line%%:*}" >&2
done
grep -nF -- '--impure' "$workflow" | while IFS= read -r line; do
  echo "release: workflow: names --impure, at line ${line%%:*}" >&2
done
if grep -qF -e 'SLUICE_VERSION' -e '--impure' "$workflow"; then
  status=1
fi

[ "$status" -ne 0 ] || echo "release: the workflow releases as record 0111 has it"
exit $status
