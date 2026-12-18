#!/bin/sh
# shellcheck disable=SC2016 # jq's and the workflows' own $ names, read as text.
# How a landing of main becomes a release of sluice and of its site, held
# to the requirements of the `releases` spec: it reads .config/timber.toml,
# .config/sluice.toml and .github/workflows in the tree at <root>, the
# repository by default, and the tasks of cli and site as `moon query
# tasks` gives them in this repository, and fails one line
# `release: <what>` per finding:
#
# - .github/workflows holds sluice.yml, sluice-pr.yml and timber.yml, and
#   no other file: sluice's pool, a pull request's run on it, and
#   timber's one workflow
#   (`every-merge-and-each-deploy-runs-one-timber-workflow@9bd399a55c1e`,
#   `sluice-runs-in-a-workflow-by-its-own-action@e0bc9dd12448`), so no
#   change puts a workflow of its own back;
# - the components `sluice`, prefix `v`, whose outputs are the two Linux
#   archives, and `site`, prefix `site-v`, whose output is the site's
#   archive, and no other: each output packed as `file`, made by its task,
#   and each input of that task among its component's paths;
# - every branch's gate requires #check-static and #check-fast, main's on
#   macos-arm64, and none requires a slow tier, check-tools or check-e2e;
#   main's gate requires each archive's task on its own system, which only
#   the pool has a runner for and deneb's signer does not claim, and no
#   dist task of cli whose archive the release does not publish; no
#   bolt's gate requires them
#   (`each-gate-requires-the-layers-that-the-changes-risk-tier-asks-for@635eacb32908`);
#   main's gate requires nix:build, on its hosts alone, on a system the
#   pool has no runner for;
# - the pool's workflows name no environment and no secret, the App's key
#   among them;
# - the pool's checks job pushes each build's cache entry as the
#   repository's own step, timber's action's push given the checkout that
#   sluice's action names
#   (`timbers-action-pushes-a-checks-jobs-cache-entries@537375c8d33a`);
# - timber's acceptance requires the verdict of each archive's task by
#   `forge`, the workflow identity sluice's [signers.forge] names, and
#   main's provenance of every artifact, which tells each archive's
#   output, so each is asked its own task's verdict alone
#   (`the-policy-names-the-artifacts-each-claim-is-asked-of`), and `main`
#   is timber.yml's on main, claiming provenance and promotion alone;
# - timber.yml has one job, run on each push of main, whose one step is
#   timber's action, granted the workflow's identity, one at a time with
#   none cancelled; it builds and tests nothing;
# - the installation `github` follows beta, applied by GitHub Actions, to
#   a GitHub release whose assets are the archives; the site's `live`
#   follows beta, applied by GitHub Actions through cloudflare_workers.
#
# The TOML files are read by the nix devenv.nix pins, offline and
# read-only against a dummy store, as nix/check.sh reads the flake; the
# workflows by their text, job by job; actionlint, under root:format,
# reads their keys and shell. jq is devenv's.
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
# The tasks of cli and of site, one object of each project's.
tasks=$(
  cd "$here" &&
    { moon query tasks --project cli && moon query tasks --project site; } |
    jq -s '{tasks: (map(.tasks) | add)}'
) || {
  fail "moon query tasks --project cli and --project site failed"
  exit 1
}
workflows=$root/.github/workflows
pool=$workflows/sluice.yml
timber_yml=$workflows/timber.yml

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

# The workflows: sluice's pool, a pull request's run on it, and timber's
# one workflow, each written by its tool's setup, and no other file.
held='sluice-pr.yml
sluice.yml
timber.yml'
for file in "$workflows"/* "$workflows"/.[!.]*; do
  [ -e "$file" ] || continue
  name=${file##*/}
  printf '%s\n' "$held" | grep -Fqx -- "$name" ||
    echo "release: .github/workflows: holds $name, where it holds sluice.yml, sluice-pr.yml and timber.yml alone"
done >"$scratch/workflows"
said "$scratch/workflows"
printf '%s\n' "$held" | while read -r name; do
  [ -f "$workflows/$name" ] ||
    echo "release: .github/workflows: holds no $name"
done >"$scratch/held"
said "$scratch/held"

# The archives: each `<component> <output> <task> <system>`. sluice
# publishes no macOS archive: deneb, the Mac that would build it, has no
# store to push its cache entry to (.config/timber.toml).
archives='sluice sluice-x86_64-linux.tar.gz cli:dist-x86_64-linux linux-x64
sluice sluice-aarch64-linux.tar.gz cli:dist-aarch64-linux linux-arm64
site site.tar.gz site:archive linux-x64'

# The components: each `<name> <prefix>`.
components='sluice v
site site-v'

# The components.
declared=$(of "$timber" '[.component[]?.name] | join(" ")')
[ "$declared" = "sluice site" ] ||
  fail "component: .config/timber.toml declares ${declared:-no component}, where it declares sluice and site"
printf '%s\n' "$components" | while read -r component prefix; do
  [ "$(of "$timber" '[.component[]? | select(.name == $v)] | length' "$component")" = 1 ] || continue
  named=$(of "$timber" '.component[] | select(.name == $v) | .prefix // ""' "$component")
  [ "$named" = "$prefix" ] ||
    echo "release: component $component: its prefix is ${named:-none}, where it is $prefix"
  outputs=$(printf '%s\n' "$archives" | awk -v c="$component" '$1 == c { print $2 }')
  of "$timber" '.component[] | select(.name == $v) | .outputs[]?' "$component" | while read -r output; do
    printf '%s\n' "$outputs" | grep -Fqx -- "$output" ||
      echo "release: component $component: names the output $output, which is none of its archives"
  done
done >"$scratch/components"
said "$scratch/components"
printf '%s\n' "$archives" | while read -r component output task system; do
  [ "$(of "$timber" '[.component[]? | select(.name == $v)] | length' "$component")" = 1 ] || continue
  paths=$(of "$timber" '.component[] | select(.name == $v) | .paths[]?' "$component")
  [ "$(of "$timber" '[.component[] | select(.outputs // [] | index($v) != null) | .name] | join(" ")' "$output")" = "$component" ] ||
    echo "release: component $component: names no output $output"
  [ "$(of "$timber" '[.component[] | select(.projections[$v]? == "file")] | length' "$output")" = 1 ] ||
    echo "release: component $component: packs $output as no file"
  named=$(of "$timber" '.build.outputs[$v].task // ""' "$output")
  [ "$named" = "$task" ] ||
    echo "release: [build.outputs.\"$output\"] names ${named:-no task}, where $task makes it"
  project=${named%%:*}
  id=${named#*:}
  if [ "$id" = "$named" ] || [ "$(of "$tasks" ".tasks[\"$project\"][\$v] != null" "$id")" != true ]; then
    echo "release: [build.outputs.\"$output\"] names ${named:-no task}, which is no task of ${task%%:*}"
    continue
  fi
  # Each input the task reads, as a component's path: moon's own
  # configuration and what the task leaves out aside.
  of "$tasks" ".tasks[\"$project\"][\$v].inputs[] | (.file // .glob)" "$id" | while read -r input; do
    case $input in
    '!'* | /.moon/*) continue ;;
    esac
    path=${input#/}
    path=${path%/\*}
    printf '%s\n' "$paths" | grep -Fqx -- "$path" ||
      echo "release: $named reads $path, which is not among the paths of the component $component"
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
built=$(printf '%s\n' "$archives" | cut -d ' ' -f 3)
of "$sluice" '.branches.main.required // [] | .[] | select(startswith("cli:dist-"))' | while read -r task; do
  printf '%s\n' "$built" | grep -Fqx -- "$task" ||
    echo "release: main: requires $task, whose archive the release does not publish"
done >"$scratch/unpublished"
said "$scratch/unpublished"
printf '%s\n' "$archives" | while read -r component output task system; do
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
# The flake's package, on main's hosts alone: no pool's setup installs
# Nix, so main runs nix:build on its own systems, none of which the pool
# has a runner for.
[ "$(of "$sluice" '.branches.main.required // [] | index("nix:build") != null')" = true ] ||
  fail "main: requires no nix:build, the flake's package"
on=$(of "$sluice" '.branches.main.systems_for["nix:build"] // .branches.main.systems // [] | join(" ")')
for system in $on; do
  [ -z "$(of "$sluice" '.pools.forge.runners[$v] // ""' "$system")" ] ||
    fail "pools.forge: has a runner for $system, which main runs nix:build on, where it runs on the hosts alone"
done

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
https://github.com/*/*/.github/workflows/timber.yml@refs/heads/main) ;;
*) fail "main: timber's signer main is ${main:-no workflow}, where it is .github/workflows/timber.yml@refs/heads/main" ;;
esac
[ "$(of "$timber" '.signers.main.kinds // [] | sort | join(" ")')" = "promotion provenance" ] ||
  fail "main: claims $(of "$timber" '.signers.main.kinds // [] | join(", ")'), where it claims provenance and promotion alone"
[ "$(of "$timber" '[.acceptance.require[]? | select(.kind == "provenance" and .signers == ["main"])] | length')" = 1 ] ||
  fail "acceptance: requires no provenance by main, which tells each archive's output"
printf '%s\n' "$archives" | while read -r component output task system; do
  [ "$(of "$timber" '.signers.forge.checks // [] | index($v) != null' "$task")" = true ] ||
    echo "release: forge: claims no verdict of $task"
  [ "$(of "$timber" '[.acceptance.require[]? | select(.kind == "verdict" and .check == $v and .signers == ["forge"])] | length' "$task")" = 1 ] ||
    echo "release: acceptance: requires no verdict of $task by forge"
done >"$scratch/signers"
said "$scratch/signers"

# The installations.
github='.installations.sluice.github'
[ "$(of "$timber" "$github.channel // \"\"")" = beta ] ||
  fail "installations.sluice.github: follows $(of "$timber" "$github.channel // \"no channel\""), where it follows beta"
[ "$(of "$timber" "$github.runs.ci // \"\"")" = github-actions ] ||
  fail "installations.sluice.github: is applied by $(of "$timber" "$github.runs.ci // \"nothing\""), where GitHub Actions applies it"
[ "$(of "$timber" "$github.target.github_release.credential // \"\"")" = sluice-releases ] ||
  fail "installations.sluice.github: its GitHub release names no credential sluice-releases"
printf '%s\n' "$archives" | while read -r component output task system; do
  [ "$component" = sluice ] || continue
  [ "$(of "$timber" "$github.target.github_release.assets // [] | index(\$v) != null" "$output")" = true ] ||
    echo "release: installations.sluice.github: its GitHub release holds no $output"
done >"$scratch/installation"
said "$scratch/installation"
live='.installations.site.live'
[ "$(of "$timber" "$live.channel // \"\"")" = beta ] ||
  fail "installations.site.live: follows $(of "$timber" "$live.channel // \"no channel\""), where it follows beta"
[ "$(of "$timber" "$live.runs.ci // \"\"")" = github-actions ] ||
  fail "installations.site.live: is applied by $(of "$timber" "$live.runs.ci // \"nothing\""), where GitHub Actions applies it"
[ "$(of "$timber" "$live.target | keys? // [] | join(\" \")")" = cloudflare_workers ] ||
  fail "installations.site.live: deploys through $(of "$timber" "$live.target | keys? // [\"nothing\"] | join(\", \")"), where it deploys through cloudflare_workers"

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

# The pool's checks job, as `sluice init actions` names it: its own step
# pushes each build's cache entry, by timber's action's push given the
# checkout that sluice's action names.
if [ -f "$pool" ]; then
  own=$(job "$pool" checks | awk '
    /# sluice: your own steps/ { on = 1; next }
    /# sluice: end of your own steps/ { exit }
    on { print }
  ')
  printf '%s\n' "$own" | grep -Eq '^ *- uses: boomdrivedev/timber-action/push@[^ ]+$' ||
    fail "sluice.yml: the checks job's own steps run no boomdrivedev/timber-action/push"
  printf '%s\n' "$own" | grep -Fq 'checkout: ${{ steps.sluice.outputs.checkout }}' ||
    fail "sluice.yml: the checks job's push is given no checkout of sluice's action, steps.sluice.outputs.checkout"
fi

# The pool's workflows hold no environment and no secret: the sign job
# signs with its own identity and writes nothing, and the host that leads
# the branch records the run (`the-leading-host-records-a-pools-signed-result`).
for name in sluice.yml sluice-pr.yml; do
  [ -f "$workflows/$name" ] || continue
  grep -En '^ *environment:|secrets\.' "$workflows/$name" | while IFS=: read -r line text; do
    echo "release: $name: line $line names an environment or a secret, which no pool's workflow holds: ${text#"${text%%[! ]*}"}"
  done
done >"$scratch/keys"
said "$scratch/keys"

# timber.yml: one job, run on each push of main, whose one step is
# timber's action, which publishes the push's commit and follows each
# version the publish names, or applies the installation a dispatch
# names. It alone is granted the workflow's identity, which signs as
# timber's `main`, and its runs go one at a time, none cancelled.
if [ -f "$timber_yml" ]; then
  names=$(jobs "$timber_yml" | tr '\n' ' ')
  [ "$names" = "timber " ] ||
    fail "timber.yml: runs the jobs ${names% }, where it runs one, timber"
  awk '
    /^on:$/ { on = 1; next }
    on && /^[a-z]/ { exit }
    on && /^  push:$/ { push = 1; next }
    on && /^  [a-z_]+:/ { push = 0 }
    push && /^    branches: / { print }
  ' "$timber_yml" | grep -Eq '^    branches: \[(main|main, .*)\]$' ||
    fail "timber.yml: runs on no push of main"
  timber_job=$(job "$timber_yml" timber)
  printf '%s\n' "$timber_job" | grep -Eq '^      - uses: boomdrivedev/timber-action@[^ /]+$' ||
    fail "timber.yml: its job runs no boomdrivedev/timber-action, which publishes and then follows"
  steps=$(printf '%s\n' "$timber_job" | grep -c '^      - ')
  [ "$steps" -eq 1 ] ||
    fail "timber.yml: its job runs $steps steps, where its one step is timber's action"
  printf '%s\n' "$timber_job" | grep -q '^      id-token: write$' ||
    fail "timber.yml: its job is granted no id-token: write, the workflow identity it signs with"
  printf '%s\n' "$timber_job" | grep -q '^      cancel-in-progress: false$' ||
    fail "timber.yml: its job cancels a run in progress"
fi

[ "$status" -ne 0 ] || echo "release: the workflows, sluice and its site, their archives, the gates, the signers, timber's workflow, the GitHub release and the site's Worker are wired as the releases spec has them"
exit $status
