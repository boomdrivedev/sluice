# shellcheck shell=sh disable=SC2034 # fk_key, read by the scripts that source this.
# The folders the watcher keeps in <state>/segment/folders, one line
# `<folder><tab><key>` for each folder a pane of a served herdr server is
# in whose worktree's line has come: the key of its repository, its name,
# a dash and the checksum of its path, as the documents are kept under
# (key_of in common.sh), or nothing for a folder in no repository. A
# folder whose line has not come is not listed: the watcher has not read
# it. Read here with the shell's builtins alone, since the tab-bar segment
# sources this and starts no program (the change
# `sluices-clients-reach-sluice-host-alone`). Sourced.

# The key of the listed folder that holds the directory $1, in the folders
# file $2: the longest that does, in fk_key; 1 where none holds it.
folder_key() {
  fk_key=
  fk_len=-1
  fk_tab='	'
  [ -f "$2" ] || return 1
  while IFS= read -r fk_l || [ -n "$fk_l" ]; do
    case $fk_l in *"$fk_tab"*) ;; *) continue ;; esac
    fk_f=${fk_l%%"$fk_tab"*}
    case $fk_f in
    /) fk_p=/ ;;
    *) fk_p=$fk_f/ ;;
    esac
    case $1 in "$fk_f" | "$fk_p"*) ;; *) continue ;; esac
    [ "${#fk_f}" -gt "$fk_len" ] || continue
    fk_len=${#fk_f}
    fk_key=${fk_l#*"$fk_tab"}
  done <"$2"
  [ "$fk_len" -ge 0 ]
}
