#!/bin/sh
# shellcheck disable=SC2016 # The files' own $ names, planted as text.
# The cases of check-release.sh, which root:release-cases runs, one for
# each break of the scenarios of the `releases` spec: each runs sh
# check-release.sh over a scratch copy of the files it reads, with one
# break planted, and reads its exit and its words; cli's tasks are this
# repository's. The tree's own files pass. It prints each failure as one
# line, release-cases: <case>: <what>, exits non-zero where any case
# fails, and says every case holds otherwise. check-changes-cases.sh is
# the pattern.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cases=0
failed=0

# A case's tree: a copy of each file check-release.sh reads.
fresh() {
  cases=$((cases + 1))
  tree=$scratch/$cases
  mkdir -p "$tree/.config" "$tree/.github/workflows"
  for file in .config/timber.toml .config/sluice.toml .github/workflows/sluice.yml .github/workflows/sluice-pr.yml .github/workflows/timber.yml; do
    cp "$here/$file" "$tree/$file"
  done
}

# check-release.sh run over the case's tree: its exit and its words.
check() {
  status=0
  sh "$here/check-release.sh" "$tree" >"$tree.out" 2>&1 </dev/null || status=$?
  out=$(cat "$tree.out")
}

# A failure of the case `$1`, saying `$2`, where the test after them fails.
expect() {
  named=$1
  what=$2
  shift 2
  if ! "$@"; then
    echo "release-cases: $named: $what"
    failed=1
  fi
}

# `$1` holds `$2`.
says() {
  case $1 in *"$2"*) ;; *) return 1 ;; esac
}

# The file `$1` of the case's tree as the awk program `$2` writes it.
edit() {
  awk "$2" "$tree/$1" >"$tree/$1.planted"
  mv "$tree/$1.planted" "$tree/$1"
}

named="The tree as it lands"
fresh
check
expect "$named" "check-release.sh exits $status: $out" [ "$status" -eq 0 ]
expect "$named" "it says not that the release is wired: $out" \
  says "$out" "are wired as the releases spec has them"

named="A fourth workflow"
fresh
printf 'name: ci\non: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: nix build\n' >"$tree/.github/workflows/ci.yml"
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the fourth workflow: $out" \
  says "$out" "release: .github/workflows: holds ci.yml, where it holds sluice.yml, sluice-pr.yml and timber.yml alone"

named="A workflow missing"
fresh
rm "$tree/.github/workflows/sluice-pr.yml"
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the missing workflow: $out" \
  says "$out" "release: .github/workflows: holds no sluice-pr.yml"

named="A task moon lacks"
fresh
edit .config/timber.toml '{ sub(/task = "cli:dist-x86_64-linux"/, "task = \"cli:dist-x86-linux\""); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the output and the task: $out" \
  says "$out" 'release: [build.outputs."sluice-x86_64-linux.tar.gz"] names cli:dist-x86-linux, which is no task of cli'

named="An input outside the component"
fresh
edit .config/timber.toml '$0 != "  \"plugins/**\"," { print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the task and plugins/**: $out" \
  says "$out" "release: cli:dist-x86_64-linux reads plugins/**, which is not among the paths of the component sluice"

named="An input outside the site"
fresh
edit .config/timber.toml '$0 != "  \"docs/diagrams/sluice.py\"," { print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the task and the diagram: $out" \
  says "$out" "release: site:archive reads docs/diagrams/sluice.py, which is not among the paths of the component site"

named="A dist task deneb could take"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  !(table == "[signers.sessions]" && $0 == "systems = [\"macos-arm64\"]") { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not sessions and linux-x64: $out" \
  says "$out" "release: sessions claims linux-x64, so deneb could build cli:dist-x86_64-linux"

named="The macOS archive on deneb's system"
fresh
edit .config/sluice.toml '{ sub(/^"cli:dist-aarch64-darwin" = \["pool-macos-arm64"\]$/, "\"cli:dist-aarch64-darwin\" = [\"macos-arm64\"]"); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not cli:dist-aarch64-darwin and pool-macos-arm64: $out" \
  says "$out" "release: main: runs cli:dist-aarch64-darwin on macos-arm64, where it runs on pool-macos-arm64"

named="A bolt's gate without the macOS archive"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  !(table == "[branches.\"bolt/*\"]" && $0 == "  \"cli:dist-aarch64-darwin\",") { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not bolt/* and cli:dist-aarch64-darwin: $out" \
  says "$out" "release: bolt/*: requires no cli:dist-aarch64-darwin, so a merge into bolt/* builds no sluice-aarch64-darwin.tar.gz"

named="An unknown archive among the outputs"
fresh
edit .config/timber.toml '
  { print }
  $0 == "outputs = [" { print "  \"sluice-x86_64-darwin.tar.gz\"," }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the unknown archive: $out" \
  says "$out" "release: component sluice: names the output sluice-x86_64-darwin.tar.gz, which is none of its archives"

named="An unpublished archive in main's gate"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  table == "[branches.main]" && /^require = \[/ { sub(/^require = \[/, "require = [\"cli:dist-x86_64-darwin\", ") }
  { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the unpublished archive's task: $out" \
  says "$out" "release: main: requires cli:dist-x86_64-darwin, whose archive the release does not publish"

named="Another workflow as the verdicts' signer"
fresh
edit .config/timber.toml '{ sub(/workflows\/sluice\.yml@refs\/heads\/main/, "workflows/ci.yml@refs/heads/main"); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not forge and both workflows: $out" \
  says "$out" "release: forge: timber's verdicts' signer is https://github.com/boomdrivedev/sluice/.github/workflows/ci.yml@refs/heads/main, and sluice's pool signs as .github/workflows/sluice.yml@refs/heads/main"

named="An acceptance that asks no provenance"
fresh
edit .config/timber.toml '{ sub(/kind = "provenance"/, "kind = \"review\""); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not main's provenance: $out" \
  says "$out" "release: acceptance: requires no provenance by main, which tells each archive's output"

named="Another workflow as main's signer"
fresh
edit .config/timber.toml '{ sub(/workflows\/timber\.yml@refs\/heads\/main/, "workflows/ci.yml@refs/heads/main"); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not main and both workflows: $out" \
  says "$out" "release: main: timber's signer main is https://github.com/boomdrivedev/sluice/.github/workflows/ci.yml@refs/heads/main, where it is .github/workflows/timber.yml@refs/heads/main"

named="The flake's package on the pool"
fresh
edit .config/sluice.toml '{ sub(/^runners = \{ pool-macos-arm64 = /, "runners = { macos-arm64 = \"macos-15\", pool-macos-arm64 = "); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the pool's runner of nix:build's system: $out" \
  says "$out" "release: pools.forge: has a runner for macos-arm64, which main runs nix:build on, where it runs on the hosts alone"

named="timber.yml by steps of its own"
fresh
edit .github/workflows/timber.yml '
  $0 == "    steps:" { print; print "      - run: timber follow"; next }
  { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the job's two steps: $out" \
  says "$out" "release: timber.yml: its job runs 2 steps, where its one step is timber's action"

named="A second job in timber.yml"
fresh
printf '  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: nix build\n' >>"$tree/.github/workflows/timber.yml"
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not both jobs: $out" \
  says "$out" "release: timber.yml: runs the jobs timber build, where it runs one, timber"

named="timber.yml without the identity"
fresh
edit .github/workflows/timber.yml '$0 != "      id-token: write" { print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the identity: $out" \
  says "$out" "release: timber.yml: its job is granted no id-token: write, the workflow identity it signs with"

named="A push of another checkout"
fresh
edit .github/workflows/sluice.yml '{ sub(/checkout: \$\{\{ steps\.sluice\.outputs\.checkout \}\}/, "checkout: ."); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the push's checkout: $out" \
  says "$out" "release: sluice.yml: the checks job's push is given no checkout of sluice's action"

named="A bolt's gate without the fast tier"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  !(table == "[branches.\"bolt/*\"]" && $0 == "  \"#check-fast\",") { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not bolt/* and #check-fast: $out" \
  says "$out" "release: bolt/*: requires no #check-fast"

named="A bolt's gate without an archive"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  !(table == "[branches.\"bolt/*\"]" && $0 == "  \"site:archive\",") { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not bolt/* and site:archive: $out" \
  says "$out" "release: bolt/*: requires no site:archive, so a merge into bolt/* builds no sluice-site.tar.gz"

named="A bolt's archive on no system of its own"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  !(table == "[branches.\"bolt/*\".systems_for]" && /^"cli:dist-x86_64-linux" = /) { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not bolt/*, the task and linux-x64: $out" \
  says "$out" "release: bolt/*: runs cli:dist-x86_64-linux on no system of its own, where it runs on linux-x64"

named="A bolt's gate that trusts no forge"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  table == "[branches.\"bolt/*\"]" && /^trust = / { $0 = "trust = [\"sessions\"]" }
  { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not bolt/* and forge: $out" \
  says "$out" "release: bolt/*: trusts no forge, whose verdicts of the archives it requires"

named="A slow tier in main's gate"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  table == "[branches.main]" && /^require = \[/ { sub(/^require = \[/, "require = [\"#check-e2e\", ") }
  { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not main and #check-e2e: $out" \
  says "$out" "release: main: requires #check-e2e, a slow tier, which no gate runs"

if [ "$failed" -ne 0 ]; then
  exit 1
fi
echo "release-cases: every case holds"
