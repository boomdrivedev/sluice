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
  for file in .config/timber.toml .config/sluice.toml .github/workflows/ci.yml .github/workflows/sluice.yml; do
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

named="A task moon lacks"
fresh
edit .config/timber.toml '{ sub(/task = "cli:dist-x86_64-linux"/, "task = \"cli:dist-x86-linux\""); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the output and the task: $out" \
  says "$out" 'release: [build.outputs."sluice-x86_64-linux.tar.gz"] names cli:dist-x86-linux, which is no task of cli'

named="An input outside the component"
fresh
edit .config/timber.toml '$0 != "  \"schema/**\"," { print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the task and schema/**: $out" \
  says "$out" "release: cli:dist-x86_64-linux reads schema/**, which is not among the component's paths"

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

named="A macOS archive among the outputs"
fresh
edit .config/timber.toml '
  /^outputs = \[/ { sub(/^outputs = \[/, "outputs = [\"sluice-aarch64-darwin.tar.gz\", ") }
  { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the macOS archive: $out" \
  says "$out" "release: component: names the output sluice-aarch64-darwin.tar.gz, which is none of the release's archives"

named="A macOS archive in main's gate"
fresh
edit .config/sluice.toml '
  /^\[/ { table = $0 }
  table == "[branches.main]" && /^required = \[/ { sub(/^required = \[/, "required = [\"cli:dist-aarch64-darwin\", ") }
  { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the macOS archive's task: $out" \
  says "$out" "release: main: requires cli:dist-aarch64-darwin, whose archive the release does not publish"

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

named="A test job given the identity"
fresh
edit .github/workflows/ci.yml '
  { print }
  $0 == "  fast:" { print "    permissions:"; print "      id-token: write" }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not fast: $out" \
  says "$out" "release: fast: is granted id-token: write, which only publish is"

named="A landing job that reads Sluice-Tested"
fresh
edit .github/workflows/ci.yml '{
  t = "/^Sluice-Result: /{s///p;q;}"
  i = index($0, t)
  if (i) $0 = substr($0, 1, i - 1) "s/^Sluice-Tested: //p" substr($0, i + length(t))
  print
}'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the landing beside the queue: $out" \
  says "$out" "release: landing: gives '' for a landing beside the queue, which has no Sluice-Tested, not its Sluice-Result"

named="A test job run for a landing too"
fresh
edit .github/workflows/ci.yml '
  /^  [a-z][a-z0-9_-]*:$/ { job = $0 }
  job == "  fast:" && /^    if: / { $0 = $0 " || always()" }
  { print }
'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not fast and its ||: $out" \
  says "$out" "release: fast: runs on a condition with ||, which can test a landing again"

named="A publish of a landing through the queue alone"
fresh
edit .github/workflows/ci.yml '{
  t = "needs.landing.outputs.result != "
  i = index($0, t)
  if (i) $0 = substr($0, 1, i - 1) "needs.landing.outputs.tested != " substr($0, i + length(t))
  print
}'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not publish: $out" \
  says "$out" "release: publish: runs on other than each push to main whose Sluice-Result the landing job gives"

named="Two TIMBER tags that differ"
fresh
edit .github/workflows/ci.yml '{ sub(/TIMBER: github:boomdrivedev\/timber\/v[0-9.]*$/, "TIMBER: github:boomdrivedev/timber/v0.1.0"); print }'
check
expect "$named" "check-release.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not both tags: $out" \
  says "$out" "and ci.yml's publish job at github:boomdrivedev/timber/v0.1.0"

if [ "$failed" -ne 0 ]; then
  exit 1
fi
echo "release-cases: every case holds"
