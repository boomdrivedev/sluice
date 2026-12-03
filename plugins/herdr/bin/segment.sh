#!/bin/sh
# shellcheck disable=SC1091 # lib/folders.sh, sourced beside it.
# The tab-bar segment: the queue of the focused pane's repository on one
# line, worded as the Claude Code board's band; nothing while there is no
# queue. Run by herdr's `tab_bar_right` every few seconds, from the copy
# the watcher keeps in the host's state, with the focused pane's directory
# as cwd, whichever herdr server runs it. It starts no program: with the
# shell's `read` and expansions alone it finds the folder that holds its
# directory among the folders the watcher keeps, the longest, and prints
# the line the watcher wrote for that folder's repository from the
# subscription (the change `sluices-clients-reach-sluice-host-alone`). A
# folder the watcher has not read prints nothing.
set -u
# The copy lives in <state>/segment/bin, so the host's state is where it
# is, and nothing of the environment but HOME and PATH is read (D12). The
# plugin's own folder, which has its manifest, is told the state by herdr.
case $0 in */*) bin=${0%/*} ;; *) bin=. ;; esac
case $bin in
*/bin) here=${bin%/bin} ;;
bin) here=. ;;
*) here=$bin/.. ;;
esac
if [ -f "$here/herdr-plugin.toml" ]; then
  state=${HERDR_PLUGIN_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/herdr-agentplot.sluice}
else
  case $here in
  */segment) state=${here%/segment} ;;
  segment) state=. ;;
  *) state=$here/.. ;;
  esac
fi
. "$here/lib/folders.sh"

# The directory as the shell has it, else without its links, as herdr may
# name a pane's folder either way.
dir=${SLUICE_HERDR_DIR:-$PWD}
if ! folder_key "$dir" "$state/segment/folders"; then
  [ -z "${SLUICE_HERDR_DIR:-}" ] && cd -P . 2>/dev/null && [ "$PWD" != "$dir" ] || exit 0
  folder_key "$PWD" "$state/segment/folders" || exit 0
fi
[ -n "$fk_key" ] || exit 0
line=
{ IFS= read -r line <"$state/segment/$fk_key" || :; } 2>/dev/null
[ -z "$line" ] || printf '%s\n' "$line"
