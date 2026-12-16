#!/bin/sh
# No file of sluice's tree carries sluice's version
# (`no-file-of-a-tree-carries-a-version`), and only timber's publish names,
# tags and releases one
# (`a-version-is-timbers-name-for-a-landing-and-beta-and-stable-share-it`,
# `a-release-commit-is-an-option-that-writes-only-git-cliffs-outputs`). It
# reads the tree at <root>, the repository by default, and fails one line
# `versions: <file>: <what>` per finding:
#
# - a `version` in Cargo.toml's [workspace.package] or [package], or in a
#   crate's [package];
# - a `version` in a plugin's plugin.json, or in an entry of the
#   marketplace;
# - a herdr manifest whose `version` is not `unversioned`, the word that
#   names none, which herdr needs in place of a version;
# - a cliff.toml whose [changelog] names an `output`, a file for git-cliff
#   to write, which would make sluice take a release commit;
# - a workflow line that makes a tag, pushes one, makes a GitHub release or
#   runs set-version.sh. A comment, and a line that lists tags, are no
#   finding.
#
# Cargo.lock is cargo's own record: it gives 0.0.0 for a crate whose
# manifest gives no version, and is not read. jq is devenv's.
#
# Usage: check-versions.sh [<root>]
set -u
root=${1:-$(cd "$(dirname "$0")" && pwd)}
cd "$root" || exit 1
status=0

# A finding: the file $1 and what it gives, $2.
found() {
  echo "versions: $1: $2" >&2
  status=1
}

# The line that gives a `version` key in the table $2 of the TOML file $1,
# the table as its header writes it with no spaces; nothing where it gives
# none. `version.workspace = true` gives one too, the workspace's.
version_in() {
  awk -v table="$2" '
    /^[[:space:]]*\[/ {
      section = $0
      gsub(/[[:space:]]/, "", section)
      next
    }
    section == table && /^[[:space:]]*version[[:space:]]*[.=]/ {
      line = $0
      sub(/^[[:space:]]*/, "", line)
      print line
      exit
    }
  ' "$1"
}

# Cargo's manifests: the workspace's, and each crate's.
for manifest in Cargo.toml crates/*/Cargo.toml; do
  [ -f "$manifest" ] || continue
  for table in '[workspace.package]' '[package]'; do
    given=$(version_in "$manifest" "$table")
    [ -z "$given" ] || found "$manifest" "gives $given in $table"
  done
done

# The plugins' manifests and the marketplace.
for manifest in plugins/*/.claude-plugin/plugin.json; do
  [ -f "$manifest" ] || continue
  given=$(jq -r '.version // empty' "$manifest") || {
    found "$manifest" "could not be read"
    continue
  }
  [ -z "$given" ] || found "$manifest" "gives the version $given"
done
marketplace=.claude-plugin/marketplace.json
if [ -f "$marketplace" ]; then
  named=$(jq -r '.plugins[]? | select(has("version")) | "\(.name) \(.version)"' "$marketplace") || {
    found "$marketplace" "could not be read"
  }
  printf '%s\n' "${named:-}" | while read -r name given; do
    [ -n "$name" ] || continue
    echo "versions: $marketplace: gives $name the version $given" >&2
  done
  [ -z "${named:-}" ] || status=1
fi

# A herdr manifest's version, which herdr requires, names none.
for manifest in plugins/*/herdr-plugin.toml; do
  [ -f "$manifest" ] || continue
  given=$(version_in "$manifest" '')
  case $given in
  'version = "unversioned"') ;;
  '') found "$manifest" 'gives no version, where herdr needs one: give version = "unversioned"' ;;
  *) found "$manifest" "gives $given, where it gives version = \"unversioned\"" ;;
  esac
done

# git-cliff writes no file of the tree.
if [ -f cliff.toml ]; then
  output=$(awk '
    /^[[:space:]]*\[/ {
      section = $0
      gsub(/[[:space:]]/, "", section)
      next
    }
    section == "[changelog]" && /^[[:space:]]*output[[:space:]]*=/ {
      line = $0
      sub(/^[[:space:]]*/, "", line)
      print line
      exit
    }
  ' cliff.toml)
  [ -z "$output" ] || found cliff.toml "[changelog] names $output, a file for git-cliff to write"
fi

# No workflow makes a tag, pushes one, makes a GitHub release or writes a
# version: each such line of the workflow $1, its number and what it does.
made() {
  awk '
    /^[[:space:]]*#/ { next }
    /git tag([[:space:]]|$)/ && !/git tag[[:space:]]+(--list|-l|--sort|--points-at|--contains|--no-contains|--merged|--no-merged)([[:space:]=]|$)/ {
      what = "makes a tag"
    }
    !what && /git push.*(refs\/tags\/|--tags|--follow-tags)/ { what = "pushes a tag" }
    !what && /gh release/ && !/gh release[[:space:]]+(view|list|download)([[:space:]]|$)/ {
      what = "makes a GitHub release"
    }
    !what && /set-version/ { what = "runs set-version.sh" }
    what {
      line = $0
      sub(/^[[:space:]]*/, "", line)
      print "line " NR " " what ": " line
      what = ""
    }
  ' "$1"
}
for workflow in .github/workflows/*.yml .github/workflows/*.yaml; do
  [ -f "$workflow" ] || continue
  lines=$(made "$workflow")
  [ -n "$lines" ] || continue
  printf '%s\n' "$lines" | while IFS= read -r line; do
    echo "versions: $workflow: $line" >&2
  done
  status=1
done

[ "$status" -ne 0 ] || echo "versions: no file of the tree gives sluice's version, and no workflow tags or releases"
exit $status
