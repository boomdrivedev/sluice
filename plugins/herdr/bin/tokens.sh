#!/bin/sh
# shellcheck disable=SC1091,SC2154,SC2016 # jq programs; common.sh, sourced, sets root, lib, state, server and config.
# The sidebar of herdr's servers: the `sluice` token on each pane whose
# worktree has something to say, `sluice_q` on each workspace with a
# queue, from each server's panes as kept and the host's documents. The
# servers are those of the folders named, else the one in the environment.
# One jq reads every document, check and server's files, so a run starts
# the same few processes however many the host keeps; then a server costs
# its own few, and one herdr call for each token, only where a token
# changed. Reports only what changed, unless --refresh, which reports every
# token again so its time to live starts over. --read reads the panes of
# the server in the environment and keeps them first, as the minute's pass
# does.
set -u
. "$(dirname "$0")/../lib/common.sh"
. "$lib/panes.sh"

refresh=false
read=false
while [ $# -gt 0 ]; do
  case $1 in
  --refresh) refresh=true ;;
  --read) read=true ;;
  *) break ;;
  esac
  shift
done
ttl=${SLUICE_HERDR_TTL_MS:-120000}
tab='	'
nl='
'
named=true
if [ $# -eq 0 ]; then
  named=false
  # What was last set in this server, its sequence and its panes are its own.
  mkdir -p "$server"
  # A server that does not list its panes is set nothing, and what was set in
  # it stays as kept; 3 tells the watcher it did not answer.
  if [ "$read" = true ]; then keep_panes "$server" || exit 3; fi
  set -- "$server"
fi
folders=
for d in "$@"; do folders="$folders$d$nl"; done

# The files, in the order the jq takes them: each document and its learned
# submissions, each check, then each server's panes and the tokens last set
# in it. Each is followed by lib/between.txt, a line no JSON holds, so a
# file torn anywhere, its last newline gone, never runs into the next; one
# that is not there is read as empty.
between=$lib/between.txt
set --
docs=0
for f in "$state"/docs/*.json; do
  [ -e "$f" ] || continue
  p=${f%.json}.paths
  [ -e "$p" ] || p=/dev/null
  set -- "$@" "$f" "$between" "$p" "$between"
  docs=$((docs + 1))
done
checks=0
for f in "$state"/checks/*; do
  [ -e "$f" ] || continue
  set -- "$@" "$f" "$between"
  checks=$((checks + 1))
done
old_ifs=$IFS
IFS=$nl
set -f
for d in $folders; do
  for f in "$d/panes.json" "$d/tokens.json"; do
    [ -e "$f" ] || f=/dev/null
    set -- "$@" "$f" "$between"
  done
done

# What to do, a line each, tab-separated, the server by its place among the
# folders: `<n> set <pane|workspace> <id> <token> <value>`, a token to
# report, cleared where the value is empty; then `<n> keep <tokens>`, what
# is then set in that server.
out=$(jqw -R -s -r --argjson docs "$docs" --argjson checks "$checks" --argjson all "$refresh" \
  --argjson now "${SLUICE_HERDR_NOW:-null}" 'include "words";
  # A file as the one value it holds, null where it is torn or empty.
  def read: try fromjson catch null;
  ($now // (now | floor)) as $t
  | split("\n=== the next file ===\n") as $f
  | ([range($docs) | {doc: ($f[. * 2] | read), paths: ($f[. * 2 + 1] | read | objects // {})}
      | select((.doc | type) == "object" and (.doc.repository | type) == "string"
          and all(.doc | .branches, .sessions, .previews; type == "array"))]) as $kept
  | (reduce $kept[] as $k ({}; .[$k.doc.repository] += [$k.doc])) as $by_repo
  # The submissions learned of each repository, from every document of it.
  | (reduce $kept[] as $k ({}; .[$k.doc.repository] += $k.paths)) as $paths
  | ([$f[$docs * 2:$docs * 2 + $checks][] | read | objects | select(.path | type == "string")
      | {(.path): .}] | add // {}) as $check
  | $f[$docs * 2 + $checks:-1] as $servers
  | range($servers | length / 2) as $n
  | ($servers[$n * 2] | if . == "" then [] else read end | arrays) as $panes
  | ($servers[$n * 2 + 1] | read | objects // {}) as $last
  | { panes: ([$panes[] | select(.top) | . as $p | ($by_repo[$p.repo // ""] // []) as $d
        | {(.pane_id): (if ($d | length) == 0 then ""
            else $d | pane_token($p.top; $paths[$p.repo]; $check[$p.top]; $t; $p.named) end)}] | add // {}),
      spaces: ([$panes | group_by(.workspace_id)[] | .[0].workspace_id as $w
        | [map(.repo // "") | unique[] | $by_repo[.] // [] | .[]]
        | {($w): queue_token}] | add // {}) } as $want
  | [ ({kind: "pane", token: "sluice", want: $want.panes, last: ($last.panes // {})},
       {kind: "workspace", token: "sluice_q", want: $want.spaces, last: ($last.spaces // {})})
      | . as $k | .want | to_entries[]
      | select(($k.last[.key] // "") != .value or ($all and .value != ""))
      | [$n, "set", $k.kind, .key, $k.token, .value] | @tsv ] as $set
  | $set[], if ($set | length) > 0 or $want != $last then "\($n)\tkeep\t\($want | tojson)" else empty end' \
  "$@" 2>/dev/null)
# A file removed after it was listed is read as empty (jq's 2).
case $? in 0 | 2) ;; *) exit 1 ;; esac

# Do the lines of server $1, whose folder is $2, in its environment: every
# token under one sequence, one more than the last, then what is set, kept.
report() {
  rp_seq=
  for rp_l in $out; do
    case $rp_l in "$1$tab"*) rp_l=${rp_l#*"$tab"} ;; *) continue ;; esac
    case $rp_l in
    keep"$tab"*)
      printf '%s\n' "${rp_l#*"$tab"}" >"$2/.tokens.json.tmp.$$" && mv -f "$2/.tokens.json.tmp.$$" "$2/tokens.json"
      continue
      ;;
    esac
    if [ -z "$rp_seq" ]; then
      [ -f "$2/seq" ] && read -r rp_seq <"$2/seq"
      rp_seq=$((${rp_seq:-0} + 1))
      echo "$rp_seq" >"$2/seq"
    fi
    rp_l=${rp_l#*"$tab"}
    rp_kind=${rp_l%%"$tab"*}
    rp_l=${rp_l#*"$tab"}
    rp_id=${rp_l%%"$tab"*}
    rp_l=${rp_l#*"$tab"}
    rp_token=${rp_l%%"$tab"*}
    rp_value=${rp_l#*"$tab"}
    if [ -n "$rp_value" ]; then
      hd "$rp_kind" report-metadata "$rp_id" --source agentplot.sluice --seq "$rp_seq" --ttl-ms "$ttl" --token "$rp_token=$rp_value" >/dev/null 2>&1
    else
      hd "$rp_kind" report-metadata "$rp_id" --source agentplot.sluice --seq "$rp_seq" --clear-token "$rp_token" >/dev/null 2>&1
    fi
  done
}

i=0
for d in $folders; do
  case "$nl$out" in
  *"$nl$i$tab"*) if [ "$named" = true ]; then as "$d" report "$i" "$d"; else report "$i" "$d"; fi ;;
  esac
  i=$((i + 1))
done
set +f
IFS=$old_ifs
exit 0
