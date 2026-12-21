#!/bin/sh
# The cases of check-versions.sh, which root:versions-cases runs, one for
# each way a tree carries sluice's version or tags and releases one of its
# own (`no-file-of-a-tree-carries-a-version`): each runs sh
# check-versions.sh over a scratch copy of the files it reads, with one
# break planted, and reads its exit and its words. The tree's own files,
# Cargo.lock among them, pass. It prints each failure as one line,
# versions-cases: <case>: <what>, exits non-zero where any case fails, and
# says every case holds otherwise. check-changes-cases.sh is the pattern.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cases=0
failed=0

# A case's tree: a copy of each file check-versions.sh reads, and
# Cargo.lock, which it never reads.
fresh() {
  cases=$((cases + 1))
  tree=$scratch/$cases
  mkdir -p "$tree"
  (cd "$here" && for file in Cargo.toml Cargo.lock crates/*/Cargo.toml \
    .claude-plugin/marketplace.json plugins/*/.claude-plugin/plugin.json \
    plugins/*/herdr-plugin.toml cliff.toml .github/workflows/*; do
    [ -f "$file" ] || continue
    mkdir -p "$tree/$(dirname "$file")"
    cp "$file" "$tree/$file"
  done)
}

# check-versions.sh run over the case's tree: its exit and its words.
check() {
  status=0
  sh "$here/check-versions.sh" "$tree" >"$tree.out" 2>&1 </dev/null || status=$?
  out=$(cat "$tree.out")
}

# A failure of the case `$1`, saying `$2`, where the test after them fails.
expect() {
  named=$1
  what=$2
  shift 2
  if ! "$@"; then
    echo "versions-cases: $named: $what"
    failed=1
  fi
}

# `$1` holds `$2`.
says() {
  case $1 in *"$2"*) ;; *) return 1 ;; esac
}

# The file `$1` of the case's tree with `$2` put on a line of its own after
# its first line that is `$3`.
plant() {
  awk -v after="$3" -v line="$2" '
    { print }
    !done && $0 == after { print line; done = 1 }
  ' "$tree/$1" >"$tree/$1.planted"
  mv "$tree/$1.planted" "$tree/$1"
}

named="The tree as it lands"
fresh
check
expect "$named" "check-versions.sh exits $status: $out" [ "$status" -eq 0 ]
expect "$named" "it says not that no file gives a version: $out" \
  says "$out" "no file of the tree gives sluice's version"

named="A plugin manifest that gives a version"
fresh
manifest=plugins/sluice-board/.claude-plugin/plugin.json
jq '. + {version: "0.1.0"}' "$tree/$manifest" >"$tree/$manifest.planted"
mv "$tree/$manifest.planted" "$tree/$manifest"
check
expect "$named" "check-versions.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the file and 0.1.0: $out" \
  says "$out" "versions: $manifest: gives the version 0.1.0"

named="A crate that gives a version"
fresh
plant crates/sluice-core/Cargo.toml 'version = "0.0.0"' '[package]'
check
expect "$named" "check-versions.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the file: $out" \
  says "$out" 'versions: crates/sluice-core/Cargo.toml: gives version = "0.0.0" in [package]'

named="A herdr manifest that gives a version"
fresh
herdr=plugins/herdr/herdr-plugin.toml
sed 's/^version = "unversioned"$/version = "0.0.0"/' "$tree/$herdr" >"$tree/$herdr.planted"
mv "$tree/$herdr.planted" "$tree/$herdr"
check
expect "$named" "check-versions.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the file and 0.0.0: $out" \
  says "$out" "versions: $herdr: gives version = \"0.0.0\""

named="A changelog for git-cliff to write"
fresh
plant cliff.toml 'output = "CHANGELOG.md"' '[changelog]'
check
expect "$named" "check-versions.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not cliff.toml and the output: $out" \
  says "$out" 'versions: cliff.toml: [changelog] names output = "CHANGELOG.md"'

named="A workflow that tags"
fresh
workflow=.github/workflows/timber.yml
cat >>"$tree/$workflow" <<'EOF'

  tag:
    runs-on: ubuntu-latest
    steps:
      - run: git tag "$TAG"
EOF
# shellcheck disable=SC2016 # The workflow's own $TAG, read as text.
line=$(grep -nF 'git tag "$TAG"' "$tree/$workflow" | cut -d: -f1)
check
expect "$named" "check-versions.sh exits $status" [ "$status" -ne 0 ]
expect "$named" "it names not the workflow and the line: $out" \
  says "$out" "versions: $workflow: line $line makes a tag: - run: git tag \"\$TAG\""

if [ "$failed" -ne 0 ]; then
  exit 1
fi
echo "versions-cases: every case holds"
