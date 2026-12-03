#!/bin/sh
# shellcheck disable=SC1091,SC2154,SC2016 # jq programs; common.sh, sourced, sets root, lib, state and config.
# The ahead tokens' forecasts: for each worktree a pane of any herdr
# server is in, by the panes each server's folder keeps (D6), with commits
# ahead of the branch it would land on and nothing else to show, how many,
# and, when its head, the branch's revision or the submissions waiting on
# it moved since the last forecast, a forecast asked again. Each worktree
# once, whichever servers' panes are in it (D10). The head and the count
# come from the worktree's line the reader keeps, its `head` and its
# `ahead` of the branch, and no git runs; one jq reads the state and
# compares what each forecast rests on, its key, with the record kept
# before anything is written, so a worktree that has not moved costs
# nothing more (the change `sluices-clients-reach-sluice-host-alone`). A
# forecast is asked on the subscription, never by a sluice of its own:
# this prints a line for each, its repository, branch and worktree
# tab-separated, which the watcher writes on the input of the source that
# serves the repository, and the source's reader keeps the forecast that
# comes back (the change
# `sluices-herdr-plugin-leaves-no-process-and-forecasts-from-its-subscription`,
# D2). Until it comes, the worktree's token says how many ahead alone. A
# record of a worktree no pane is in goes.
set -u
. "$(dirname "$0")/../lib/common.sh"
. "$lib/sources.sh"

cfg=$(read_sources)
case $cfg in *'"ahead_check":false'*) check=false ;; *) check=true ;; esac
set --
for f in "$state"/servers/*/panes.json "$state"/docs/*.json "$state"/docs/*.paths "$state"/worktrees/* "$state"/checks/*; do
  [ -e "$f" ] && set -- "$@" "$f"
done
[ $# -gt 0 ] || exit 0
# Each a line: `rm <file>`, a record to remove, or `put <worktree>
# <repository> <branch> <record>`, a forecast to record and ask, the
# record last, tab-separated.
rows=$(jqw -n -R -r --arg s "$state/" --argjson check "$check" --argjson now "${SLUICE_HERDR_NOW:-null}" '
  include "words";
  def gone($old): if $old then ["rm", $old.f] else empty end;
  ($now // (now | floor)) as $t
  | [inputs as $l | {f: (input_filename | ltrimstr($s)), v: ($l | try fromjson catch null)}] as $in
  | [$in[] | select(.f | test("^servers/[^/]+/panes\\.json$")) | .v | arrays | .[] | objects] as $panes
  | [$in[] | select(.f | test("^docs/[^/]+\\.json$")) | .v | objects] as $docs
  | ([$in[] | select(.f | test("^docs/[^/]+\\.paths$")) | .v | objects] | add // {}) as $paths
  | ([$in[] | select(.f | startswith("worktrees/")) | .v | objects | select(.folder | type == "string")
      | {(.folder): .}] | add // {}) as $lines
  | [$in[] | select(.f | startswith("checks/"))
      | select((.v | type) == "object" and (.v.path | type) == "string")] as $records
  | ([$records[] | {(.v.path): .}] | add // {}) as $was
  | [$panes[] | select(.top | type == "string")] | group_by(.top) as $groups
  | [$groups[] | .[0].top] as $tops
  | ($records[] | select(.v.path as $p | $tops | index($p) | not) | ["rm", .f]),
    ($groups[] | .[0].top as $top | .[0].repo as $repo | $was[$top] as $old
      | [$docs[] | select(.repository == $repo)] as $d
      # Every pane in it, in every server, with a branch named: their
      # tokens never say ahead.
      | if all(.named != null) or ($d | length) == 0 then gone($old)
        # Nothing to forecast while the worktree token is about a submission.
        elif $d | pane_token($top; $paths; null; $t; null) | test("^#") and (test("^#[0-9]+ landed ") | not) then gone($old)
        else
          # The branch it would land on: that of its latest submission,
          # else of its session, else the only branch there is.
          (([$paths | to_entries[] | select(.value.path == $top)] | sort_by(.key | tonumber) | last | .value.branch)
            // ([$d[].sessions[] | select(.worktree == $top) | .branch] | first)
            // (if ([$d[].branches[]] | length) == 1 then $d[0].branches[0].branch else null end)
            | . as $b | if $b == null then null else [$d[].branches[] | select(.branch == $b)] | first end
            | if . == null then null else {branch, at, ids: ([(.submissions // [])[].id] | sort)} end) as $pick
          # The line of a folder a pane of it is in.
          | ([.[] | .cwd | strings | $lines[.] | objects] | first) as $line
          | if $pick == null then gone($old)
            elif $line == null or ($line.head | type) != "string" then empty
            else (($line.ahead | objects // {})[$pick.branch] // 0) as $count
              | if ($count | type) != "number" or $count <= 0 then gone($old)
                else
                  # What the forecast rests on: a combination starting or
                  # ending moves the version of the branch, none of these.
                  "\($line.head) \($pick.at // "") \($pick.ids | tojson)" as $key
                  | if $old and $old.v.key == $key and $old.v.checked == $check then empty
                    else ["put", $top, $repo, $pick.branch,
                      ({path: $top, head: $line.head, key: $key, branch: $pick.branch, count: $count,
                        result: "none", with: [], paths: [], checked: $check} | tojson)] end
                end
            end
        end)
  | join("\t")' "$@" 2>/dev/null)
# A file removed after it was listed is read as gone (jq's 2); any other
# failure leaves the records as they are.
case $? in 0 | 2) ;; *) exit 0 ;; esac

tab='	'
old_ifs=$IFS
IFS='
'
set -f
for row in $rows; do
  case $row in
  rm"$tab"*) rm -f "$state/${row#rm"$tab"}" ;;
  put"$tab"*)
    row=${row#put"$tab"}
    top=${row%%"$tab"*}
    row=${row#*"$tab"}
    repo=${row%%"$tab"*}
    row=${row#*"$tab"}
    branch=${row%%"$tab"*}
    out=$(sum "$top")
    printf '%s\n' "${row#*"$tab"}" >"$state/checks/.$out.tmp.$$" && mv -f "$state/checks/.$out.tmp.$$" "$state/checks/$out"
    [ "$check" = true ] && printf '%s\t%s\t%s\n' "$repo" "$branch" "$top"
    ;;
  esac
done
set +f
IFS=$old_ifs
exit 0
