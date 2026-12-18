#!/bin/sh
# shellcheck disable=SC2016 # jq's and the workflows' own $ names, read as text.
# How a landing of main becomes a release of sluice, held to the
# requirements of the `releases` spec: it reads .config/timber.toml,
# .config/sluice.toml, .github/workflows/ci.yml and sluice.yml in the tree
# at <root>, the repository by default, and cli's tasks as `moon query
# tasks` gives them in this repository, and fails one line
# `release: <what>` per finding:
#
# - the component `sluice`, prefix `v`: its outputs the two Linux
#   archives alone, each packed as `file`, made by its task of cli, and
#   each input of that task among the component's paths;
# - every branch's gate requires #check-static and #check-fast, main's on
#   macos-arm64, and none requires a slow tier, check-tools or check-e2e;
#   main's gate requires each archive's task on its own system, which only
#   the pool has a runner for and deneb's signer does not claim, and no
#   dist task of cli whose archive the release does not publish; no
#   bolt's gate requires them
#   (`each-gate-requires-the-layers-that-the-changes-risk-tier-asks-for@635eacb32908`);
# - the pool's run job pushes each build's cache entry as the
#   repository's own step, timber's action's push given the checkout that
#   sluice's action names
#   (`timbers-action-pushes-a-checks-jobs-cache-entries@537375c8d33a`);
# - timber's acceptance requires the verdict of each archive's task by
#   `forge`, the workflow identity sluice's [signers.forge] names, and
#   main's provenance of every artifact, which tells each archive's
#   output, so each is asked its own task's verdict alone
#   (`the-policy-names-the-artifacts-each-claim-is-asked-of`), and `main`
#   is ci.yml's on main, claiming provenance and promotion alone;
# - ci.yml's `landing` tells a push that a landing made by its head's
#   Sluice-Result trailer, which every landing writes: its step, run on a
#   landing through the queue and a landing beside it, which has no
#   Sluice-Tested, gives each its result, and on a push made by hand gives
#   none; every other job but `publish` runs only where it gives none,
#   and none runs a check, which the gate runs
#   (`sluices-ci-tells-a-landing-by-its-sluice-result@0a2b699855b8`);
# - ci.yml's `publish` runs on each landing alone, where the landing job
#   gives a result, one at a time with none cancelled; its one step is
#   timber's action, which publishes and then follows; it builds and tests
#   nothing, and is ci.yml's one job granted the workflow's identity;
# - the installation `github` follows beta, applied by GitHub Actions, to
#   a GitHub release whose assets are the archives.
#
# The TOML files are read by the nix devenv.nix pins, offline and
# read-only against a dummy store, as nix/check.sh reads the flake; the
# workflows by their text, job by job, and the landing job's step run by
# bash in a folder that is no repository, its git fenced
# (tests/git-fence.sh); actionlint, under root:format, reads their keys
# and shell. jq is devenv's.
#
# Usage: check-release.sh [<root>]
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=${1:-$here}
status=0

fail() {
  echo "release: $*" >&2
  status=1
}

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir "$scratch/conf"
unset NIX_CONFIG NIX_PATH
NIX_CONF_DIR="$scratch/conf"
NIX_USER_CONF_FILES="$scratch/conf/nix.conf"
XDG_CACHE_HOME="$scratch/cache"
XDG_CONFIG_HOME="$scratch/config"
XDG_DATA_HOME="$scratch/data"
XDG_STATE_HOME="$scratch/state"
export NIX_CONF_DIR NIX_USER_CONF_FILES XDG_CACHE_HOME XDG_CONFIG_HOME \
  XDG_DATA_HOME XDG_STATE_HOME

# The TOML file $1 of the tree as JSON.
toml() {
  nix eval --raw --offline --read-only --impure \
    --store 'dummy://?store=/sluice-check/store' \
    --extra-experimental-features nix-command \
    --expr "builtins.toJSON (builtins.fromTOML (builtins.readFile \"$root/$1\"))"
}

timber=$(toml .config/timber.toml) || {
  fail ".config/timber.toml could not be read"
  exit 1
}
sluice=$(toml .config/sluice.toml) || {
  fail ".config/sluice.toml could not be read"
  exit 1
}
tasks=$(cd "$here" && moon query tasks --project cli) || {
  fail "moon query tasks --project cli failed"
  exit 1
}
ci=$root/.github/workflows/ci.yml
pool=$root/.github/workflows/sluice.yml

# jq's answer of the JSON $1 to the filter $2, with `$v` the text $3.
of() {
  printf '%s' "$1" | jq -r --arg v "${3:-}" "$2"
}

# Each finding a loop wrote to the file $1, said, failing the check.
said() {
  if [ -s "$1" ]; then
    cat "$1" >&2
    status=1
  fi
}

# The archives: each `<output> <task> <system>`. sluice publishes no
# macOS archive: deneb, the Mac that would build it, has no store to push
# its cache entry to (.config/timber.toml).
archives='sluice-x86_64-linux.tar.gz cli:dist-x86_64-linux linux-x64
sluice-aarch64-linux.tar.gz cli:dist-aarch64-linux linux-arm64'

# The component.
[ "$(of "$timber" '[.component[]?] | length')" = 1 ] ||
  fail "component: .config/timber.toml declares $(of "$timber" '[.component[]?] | length') components, where it declares sluice alone"
[ "$(of "$timber" '.component[0].name // ""')" = sluice ] ||
  fail "component: its name is $(of "$timber" '.component[0].name // "none"'), where it is sluice"
[ "$(of "$timber" '.component[0].prefix // ""')" = v ] ||
  fail "component: its prefix is $(of "$timber" '.component[0].prefix // "none"'), where it is v"
paths=$(of "$timber" '.component[0].paths[]?')
outputs=$(printf '%s\n' "$archives" | cut -d ' ' -f 1)
of "$timber" '.component[0].outputs[]?' | while read -r output; do
  printf '%s\n' "$outputs" | grep -Fqx -- "$output" ||
    echo "release: component: names the output $output, which is none of the release's archives"
done >"$scratch/outputs"
said "$scratch/outputs"
printf '%s\n' "$archives" | while read -r output task system; do
  [ "$(of "$timber" '(.component[0].outputs // []) | index($v) != null' "$output")" = true ] ||
    echo "release: component: names no output $output"
  [ "$(of "$timber" '.component[0].projections[$v] // ""' "$output")" = file ] ||
    echo "release: component: packs $output as no file"
  named=$(of "$timber" '.build.outputs[$v].task // ""' "$output")
  [ "$named" = "$task" ] ||
    echo "release: [build.outputs.\"$output\"] names ${named:-no task}, where $task makes it"
  id=${named#cli:}
  if [ "$id" = "$named" ] || [ "$(of "$tasks" '.tasks.cli[$v] != null' "$id")" != true ]; then
    echo "release: [build.outputs.\"$output\"] names ${named:-no task}, which is no task of cli"
    continue
  fi
  # Each input the task reads, as a component's path: moon's own
  # configuration and what the task leaves out aside.
  of "$tasks" '.tasks.cli[$v].inputs[] | (.file // .glob)' "$id" | while read -r input; do
    case $input in
    '!'* | /.moon/*) continue ;;
    esac
    path=${input#/}
    path=${path%/\*}
    printf '%s\n' "$paths" | grep -Fqx -- "$path" ||
      echo "release: $named reads $path, which is not among the component's paths"
  done
done >"$scratch/component"
said "$scratch/component"

# The gates and the pool. Every branch's gate requires the static and the
# fast tiers, and none a slow tier.
of "$sluice" '.branches | keys[]' | while read -r branch; do
  for tier in '#check-static' '#check-fast'; do
    [ "$(of "$sluice" '.branches[$v].required // [] | index("'"$tier"'") != null' "$branch")" = true ] ||
      echo "release: $branch: requires no $tier"
  done
  for tier in '#check-tools' '#check-e2e'; do
    [ "$(of "$sluice" '.branches[$v].required // [] | index("'"$tier"'") != null' "$branch")" != true ] ||
      echo "release: $branch: requires $tier, a slow tier, which no gate runs"
  done
done >"$scratch/tiers"
said "$scratch/tiers"
[ "$(of "$sluice" '.branches.main.systems // [] | join(" ")')" = macos-arm64 ] ||
  fail "main: runs #check-static and #check-fast on $(of "$sluice" '.branches.main.systems // [] | join(", ")'), where they run on macos-arm64"
[ "$(of "$sluice" '.branches.main.trust // [] | index("forge") != null')" = true ] ||
  fail "main: trusts no forge, whose verdicts of the archives it requires"
sessions=$(of "$sluice" 'if .signers.sessions.systems == null then "every" else (.signers.sessions.systems | join(" ")) end')
built=$(printf '%s\n' "$archives" | cut -d ' ' -f 2)
of "$sluice" '.branches.main.required // [] | .[] | select(startswith("cli:dist-"))' | while read -r task; do
  printf '%s\n' "$built" | grep -Fqx -- "$task" ||
    echo "release: main: requires $task, whose archive the release does not publish"
done >"$scratch/unpublished"
said "$scratch/unpublished"
printf '%s\n' "$archives" | while read -r output task system; do
  [ "$(of "$sluice" '.branches.main.required // [] | index($v) != null' "$task")" = true ] ||
    echo "release: main: requires no $task"
  on=$(of "$sluice" '.branches.main.systems_for[$v] // [] | join(" ")' "$task")
  [ "$on" = "$system" ] ||
    echo "release: main: runs $task on ${on:-no system of its own}, where it runs on $system"
  [ -n "$(of "$sluice" '.pools.forge.runners[$v] // ""' "$system")" ] ||
    echo "release: pools.forge: has no runner for $system, which $task runs on"
  case " $sessions " in
  *" every "* | *" $system "*)
    echo "release: sessions claims $system, so deneb could build $task: its signer claims macos-arm64 alone"
    ;;
  esac
  of "$sluice" '.branches | to_entries[] | select(.key != "main") | select((.value.required // []) | index($v) != null) | .key' "$task" |
    while read -r branch; do
      echo "release: $branch: requires $task, which only main's gate runs"
    done
done >"$scratch/gates"
said "$scratch/gates"

# The signers and the acceptance.
forge_workflow=$(of "$sluice" '.signers.forge.github.workflow // ""')
forge_ref=$(of "$sluice" '.signers.forge.github.ref // ""')
identity="$forge_workflow@$forge_ref"
[ "$identity" = .github/workflows/sluice.yml@refs/heads/main ] ||
  fail "signers.forge: .config/sluice.toml names $identity, where the pool signs as .github/workflows/sluice.yml@refs/heads/main"
verdicts=$(of "$timber" '.signers.forge.workflow // ""')
case $verdicts in
https://github.com/*/*/"$identity") ;;
*) fail "forge: timber's verdicts' signer is ${verdicts:-no workflow}, and sluice's pool signs as $identity" ;;
esac
[ "$(of "$timber" '.signers.forge.kinds // [] | join(" ")')" = verdict ] ||
  fail "forge: claims $(of "$timber" '.signers.forge.kinds // [] | join(", ")'), where it claims verdicts alone"
main=$(of "$timber" '.signers.main.workflow // ""')
case $main in
https://github.com/*/*/.github/workflows/ci.yml@refs/heads/main) ;;
*) fail "main: timber's signer main is ${main:-no workflow}, where it is .github/workflows/ci.yml@refs/heads/main" ;;
esac
[ "$(of "$timber" '.signers.main.kinds // [] | sort | join(" ")')" = "promotion provenance" ] ||
  fail "main: claims $(of "$timber" '.signers.main.kinds // [] | join(", ")'), where it claims provenance and promotion alone"
[ "$(of "$timber" '[.acceptance.require[]? | select(.kind == "provenance" and .signers == ["main"])] | length')" = 1 ] ||
  fail "acceptance: requires no provenance by main, which tells each archive's output"
printf '%s\n' "$archives" | while read -r output task system; do
  [ "$(of "$timber" '.signers.forge.checks // [] | index($v) != null' "$task")" = true ] ||
    echo "release: forge: claims no verdict of $task"
  [ "$(of "$timber" '[.acceptance.require[]? | select(.kind == "verdict" and .check == $v and .signers == ["forge"])] | length' "$task")" = 1 ] ||
    echo "release: acceptance: requires no verdict of $task by forge"
done >"$scratch/signers"
said "$scratch/signers"

# The installation.
github='.installations.sluice.github'
[ "$(of "$timber" "$github.channel // \"\"")" = beta ] ||
  fail "installations.sluice.github: follows $(of "$timber" "$github.channel // \"no channel\""), where it follows beta"
[ "$(of "$timber" "$github.runs.ci // \"\"")" = github-actions ] ||
  fail "installations.sluice.github: is applied by $(of "$timber" "$github.runs.ci // \"nothing\""), where GitHub Actions applies it"
[ "$(of "$timber" "$github.target.github_release.credential // \"\"")" = sluice-releases ] ||
  fail "installations.sluice.github: its GitHub release names no credential sluice-releases"
printf '%s\n' "$archives" | while read -r output task system; do
  [ "$(of "$timber" "$github.target.github_release.assets // [] | index(\$v) != null" "$output")" = true ] ||
    echo "release: installations.sluice.github: its GitHub release holds no $output"
done >"$scratch/installation"
said "$scratch/installation"

# The lines of the job $2 of the workflow $1, from `  <job>:` to the next
# job.
job() {
  awk -v job="  $2:" '
    $0 == job { on = 1; next }
    on && /^  [a-z][a-z0-9_-]*:$/ { exit }
    on { print }
  ' "$1"
}
# The jobs of the workflow $1.
jobs() {
  awk '
    /^jobs:$/ { on = 1; next }
    on && /^  [a-z][a-z0-9_-]*:$/ { sub(/^  /, ""); sub(/:$/, ""); print }
  ' "$1"
}

# The pool's run job: its own step pushes each build's cache entry, by
# timber's action's push given the checkout that sluice's action names.
own=$(job "$pool" run | awk '
  /# sluice: your own steps/ { on = 1; next }
  /# sluice: end of your own steps/ { exit }
  on { print }
')
printf '%s\n' "$own" | grep -Eq '^ *- uses: boomdrivedev/timber-action/push@[^ ]+$' ||
  fail "sluice.yml: the run job's own steps run no boomdrivedev/timber-action/push"
printf '%s\n' "$own" | grep -Fq 'checkout: ${{ steps.sluice.outputs.checkout }}' ||
  fail "sluice.yml: the run job's push is given no checkout of sluice's action, steps.sluice.outputs.checkout"

# ci.yml's landing job: its step run on the head of each kind of push,
# then each job that builds or tests gated on its result. The step is the
# lines of the job's `run: |`, run by bash as the runner runs a step, in a
# folder that is no repository, its git fenced (tests/git-fence.sh).
landing=$(job "$ci" landing)
if [ -z "$landing" ]; then
  fail "ci.yml: has no job landing"
else
  awk '
    $0 == "  landing:" { on = 1; next }
    on && /^  [a-z][a-z0-9_-]*:$/ { exit }
    on && $0 == "        run: |" { step = 1; next }
    step && /^          / { sub(/^          /, ""); print; next }
    step { exit }
  ' "$ci" >"$scratch/step.sh"
  [ -s "$scratch/step.sh" ] || fail "landing: has no step that runs a script"
  printf '%s\n' "$landing" | grep -q '^      - id: trailer$' ||
    fail "landing: has no step trailer"
  printf '%s\n' "$landing" | grep -Fqx '      result: ${{ steps.trailer.outputs.result }}' ||
    fail "landing: gives no output result from its step trailer"
  printf '%s\n' "$landing" | grep -Fqx '          MESSAGE: ${{ github.event.head_commit.message }}' ||
    fail "landing: gives its step no MESSAGE, the head commit's message"
  mkdir -p "$scratch/landing/home"
  sh "$here/tests/git-fence.sh" "$scratch/landing" >"$scratch/landing/gitconfig"

  # The result the landing job's step writes for a head whose message is
  # $1.
  result_of() {
    : >"$scratch/landing/output"
    (
      cd "$scratch/landing" || exit 1
      unset GIT_ALLOW_PROTOCOL BASH_ENV
      HOME="$scratch/landing/home" GIT_CONFIG_NOSYSTEM=1 \
        GIT_CONFIG_GLOBAL="$scratch/landing/gitconfig" MESSAGE="$1" \
        GITHUB_OUTPUT="$scratch/landing/output" bash -e "$scratch/step.sh"
    ) || echo "release: landing: its step fails on the head: ${1%%
*}" >&2
    sed -n 's/^result=//p' "$scratch/landing/output"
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
    fail "landing: gives '$got' for a landing through the queue, not its Sluice-Result: CI would test it again"
  got=$(result_of "$beside")
  [ "$got" = 'passed (0 run, 0 replayed) beside the queue: no required check reads its changes; covered by the result at 84b0e848, passed (3 run, 0 replayed)' ] ||
    fail "landing: gives '$got' for a landing beside the queue, which has no Sluice-Tested, not its Sluice-Result: CI would test it again and publish it not"
  got=$(result_of "$hand")
  [ -z "$got" ] ||
    fail "landing: gives '$got' for a push made by hand: CI would publish it untested"
fi

# Each job but landing and publish runs only where the landing gave no
# result, on a condition with no `||` that would run it for a landing
# too, and none runs a check, which the gate runs.
for name in $(jobs "$ci"); do
  case $name in landing | publish) continue ;; esac
  if job "$ci" "$name" | grep -Eq 'moon run|cargo |devenv shell|convco'; then
    fail "$name: runs a check, which the gate runs"
  fi
  condition=$(job "$ci" "$name" | sed -n 's/^    if: //p')
  case $condition in
  *"needs.landing.outputs.result == ''"*) ;;
  *) fail "$name: runs whatever the landing gave: its if holds no needs.landing.outputs.result == ''" ;;
  esac
  case $condition in
  *'||'*) fail "$name: runs on a condition with ||, which can test a landing again: $condition" ;;
  esac
done

# ci.yml's publish job.
publish=$(job "$ci" publish)
if [ -z "$publish" ]; then
  fail "ci.yml: has no job publish"
else
  printf '%s\n' "$publish" | grep -q '^    needs: landing$' ||
    fail "publish: needs no landing"
  printf '%s\n' "$publish" | grep -q "^    if: github.event_name == 'push' && needs.landing.outputs.result != ''$" ||
    fail "publish: runs on other than each push to main whose Sluice-Result the landing job gives"
  # Its one step is timber's action, which publishes the push's commit
  # and then follows each version the publish names.
  printf '%s\n' "$publish" | grep -Eq '^      - uses: boomdrivedev/timber-action@[^ /]+$' ||
    fail "publish: runs no boomdrivedev/timber-action, which publishes and then follows"
  steps=$(printf '%s\n' "$publish" | grep -c '^      - ')
  [ "$steps" -eq 1 ] ||
    fail "publish: runs $steps steps, where its one step is timber's action"
  printf '%s\n' "$publish" | grep -q '^      id-token: write$' ||
    fail "publish: is granted no id-token: write, the workflow identity it signs with"
  printf '%s\n' "$publish" | grep -q '^      group: timber-publish$' ||
    fail "publish: runs in no group of its own, timber-publish"
  printf '%s\n' "$publish" | grep -q '^      cancel-in-progress: false$' ||
    fail "publish: cancels a publish in progress"
  if printf '%s\n' "$publish" | grep -Eq 'moon run|cargo |nix build|devenv shell'; then
    fail "publish: runs a step of the build or of its tests"
  fi
fi
for name in $(jobs "$ci"); do
  [ "$name" = publish ] && continue
  if job "$ci" "$name" | grep -q '^      id-token: write$'; then
    fail "$name: is granted id-token: write, which only publish is"
  fi
done

[ "$status" -ne 0 ] || echo "release: sluice, its archives, the gates, the signers, the landing, the publish and the GitHub release are wired as the releases spec has them"
exit $status
