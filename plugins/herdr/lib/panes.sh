# shellcheck shell=sh disable=SC2154,SC2016 # jq programs; common.sh sets lib, state and config.
# herdr's panes as the plugin needs them: each with its folder, the top of
# the worktree it is in, that worktree's repository, and the branch its
# `sluice_branch` token names, which any source may set; with --front,
# whether it is the pane in front of the user (it, its tab and its
# workspace all focused). A folder's top and repository come from its
# worktree's line, which the source that follows it sends and the reader
# keeps in the state's worktrees/; a folder whose line has not come has
# neither, and the next line fills them in. No git runs (the change
# `sluices-clients-reach-sluice-host-alone`). Sourced.

nl_p='
'

# Prints [{pane_id, tab_id, workspace_id, cwd, top, repo, named}], each
# with `front` too under --front, for the server in the environment; []
# and 1 when herdr does not list the panes. Only with --front are tabs and
# workspaces listed too, which a landing's toast alone reads.
panes_json() {
  pj_front=false
  if [ "${1:-}" = --front ]; then
    pj_front=true
    shift
  fi
  pj_raw=$(hd pane list 2>/dev/null) || {
    echo '[]'
    return 1
  }
  pj_tabs='{}'
  pj_spaces='{}'
  if [ "$pj_front" = true ]; then
    pj_tabs=$(hd tab list 2>/dev/null) || pj_tabs='{}'
    pj_spaces=$(hd workspace list 2>/dev/null) || pj_spaces='{}'
  fi
  # The worktree lines kept, for jq to read raw, globbed whether or not
  # the caller has globbing off.
  case $- in *f*) pj_off=true ;; *) pj_off=false ;; esac
  set +f
  set -- "$state"/worktrees/*
  [ "$pj_off" = false ] || set -f
  [ -e "$1" ] || set -- /dev/null
  pj_out=$(jq -n -R -c --argjson p "$pj_raw" --argjson t "$pj_tabs" --argjson w "$pj_spaces" \
    --argjson front "$pj_front" '
    ([inputs | try fromjson catch null | objects | select(.folder | type == "string")
      | {(.folder): {top, repo: .repository}}] | add // {}) as $where
    | ([$t.result.tabs // [] | .[] | select(.focused) | .tab_id]) as $ft
    | ([$w.result.workspaces // [] | .[] | select(.focused) | .workspace_id]) as $fw
    | [ $p.result.panes // [] | .[] | (.foreground_cwd // .cwd) as $d | .tab_id as $tab | .workspace_id as $ws
        | {pane_id, tab_id, workspace_id, cwd: $d,
           top: (if $d | type == "string" then $where[$d].top else null end),
           repo: (if $d | type == "string" then $where[$d].repo else null end),
           named: (.tokens.sluice_branch // null | if type == "string" then gsub("[[:cntrl:]]"; "") else null end
             | if . == "" then null else . end)}
        + (if $front then {front: (.focused == true and ($ft | index($tab)) != null and ($fw | index($ws)) != null)}
           else {} end) ]' "$@" 2>/dev/null)
  # A line removed after it was listed is read as gone (jq's 2).
  case $? in 0 | 2) ;; *) pj_out= ;; esac
  if [ -z "$pj_out" ]; then
    echo '[]'
    return 1
  fi
  printf '%s\n' "$pj_out"
}

# Replace the panes kept in folder $1 with the line $2, unless they are
# that line already.
put_panes() {
  pp_l=
  if [ -f "$1/panes.json" ]; then { IFS= read -r pp_l <"$1/panes.json"; } 2>/dev/null; fi
  [ "$2" = "$pp_l" ] && return 0
  { printf '%s\n' "$2" >"$1/panes.json.tmp.$$" && mv -f "$1/panes.json.tmp.$$" "$1/panes.json"; } 2>/dev/null
}

# Read the panes of the server in the environment and keep them in its
# folder $1 (D6), replaced only when they changed; 1, and nothing kept,
# when herdr does not list them.
keep_panes() {
  kp_p=$(panes_json) || return 1
  put_panes "$1" "$kp_p"
}

# The panes kept in the server folder $1 given the top and repository of
# the worktree lines kept now, replaced only where that changes them: a
# line that came is read into the panes without asking herdr again.
join_panes() {
  jp_l=
  if [ -f "$1/panes.json" ]; then { IFS= read -r jp_l <"$1/panes.json"; } 2>/dev/null; fi
  [ -n "$jp_l" ] || return 0
  jp_d=$1
  case $- in *f*) jp_off=true ;; *) jp_off=false ;; esac
  set +f
  set -- "$state"/worktrees/*
  [ "$jp_off" = false ] || set -f
  [ -e "$1" ] || set -- /dev/null
  jp_n=$(jq -n -R -c --arg k "$jp_l" '
    ([inputs | try fromjson catch null | objects | select(.folder | type == "string")
      | {(.folder): {top, repo: .repository}}] | add // {}) as $where
    | $k | fromjson | map(if (.cwd | type) == "string" then .top = $where[.cwd].top | .repo = $where[.cwd].repo else . end)' \
    "$@" 2>/dev/null)
  # A line removed after it was listed is read as gone (jq's 2).
  case $? in 0 | 2) ;; *) return 0 ;; esac
  [ -n "$jp_n" ] && put_panes "$jp_d" "$jp_n"
  return 0
}

# Keep, for the segment and the popup, the folders of the lines $1, a
# folder and its repository tab-separated each, the repository empty for a
# folder in no repository, as lib/folders.sh reads them: each folder with
# its repository's key. Replaced only when it changes.
keep_folders() {
  kf_out=
  kf_keys=
  kf_ifs=$IFS
  IFS=$nl_p
  set -f
  for kf_l in $1; do
    kf_f=${kf_l%%	*}
    kf_r=${kf_l#*	}
    kf_k=
    if [ -n "$kf_r" ]; then
      case "$nl_p$kf_keys" in
      *"$nl_p$kf_r	"*)
        kf_k=${kf_keys#*"$nl_p$kf_r	"}
        kf_k=${kf_k%%"$nl_p"*}
        ;;
      *)
        kf_k=$(name_of "$kf_r")-$(sum "$kf_r")
        kf_keys="$kf_keys$nl_p$kf_r	$kf_k"
        ;;
      esac
    fi
    kf_out="$kf_out$kf_f	$kf_k$nl_p"
  done
  set +f
  IFS=$kf_ifs
  kf_was=
  if [ -f "$state/segment/folders" ]; then
    while IFS= read -r kf_l || [ -n "$kf_l" ]; do kf_was="$kf_was$kf_l$nl_p"; done <"$state/segment/folders"
  fi
  [ "$kf_out" = "$kf_was" ] && return 0
  [ -d "$state/segment" ] || mkdir -p "$state/segment"
  { printf '%s' "$kf_out" >"$state/segment/folders.tmp.$$" && mv -f "$state/segment/folders.tmp.$$" "$state/segment/folders"; } 2>/dev/null
}

# Bring a pane forward: an agent's pane by `agent focus`, which brings its
# tab and workspace with it; any other by its workspace, then its tab.
focus_pane() {
  # $1 pane_id, $2 tab_id, $3 workspace_id
  hd agent focus "$1" >/dev/null 2>&1 && return 0
  hd workspace focus "$3" >/dev/null 2>&1
  hd tab focus "$2" >/dev/null 2>&1
}
