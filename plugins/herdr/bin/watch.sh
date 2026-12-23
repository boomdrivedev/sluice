#!/bin/sh
# shellcheck disable=SC1091,SC2154,SC2016 # jq programs; common.sh, sourced, sets root, lib, state, server and config.
# The plugin's one watcher for all of a user's herdr servers on a host.
# `--ensure` registers the server in its environment and wakes the
# lease's watcher where it lives and runs this plugin folder and version,
# else becomes the watcher itself: the command herdr started, herdr's own
# child for its life, which ends when that herdr server ends, and asks
# another server it serves to start the next watcher
# (`nothing-detached@f807c7f5fcea`). `--register`, a popup's, registers
# and wakes the watcher, and where none runs has the herdr server start
# one by the plugin's action `watch`; it never becomes the watcher.
# Running, it finds the repositories every server's panes are in, and
# runs each source once, its command and its reader, document.sh. A
# source that names its folders, the default one among them, is told each
# repository's folder on its input, `add <folder>`, and `remove <folder>`
# once no pane of any server is in it: one subscription for every
# repository. The first such source also follows the worktree of each
# folder a pane is in, `worktree <folder>`, and its reader keeps each
# worktree's line, from which the panes' repositories, tops and heads are
# read; no git runs. It keeps each server's sidebar, the forecasts and the
# tab-bar segment's lines current, until it serves no server.
# Between changes it waits on its tick's one sleep, and a tick forks
# nothing unless the shell's own tests find a change; it tests no
# worktree's head, which moves as a worktree's line. Changes that come
# close together are taken up as one, a run each two seconds at most.
# `--ticks N` stops it after N ticks, the first at its start (the tests).
set -u
. "$(dirname "$0")/../lib/common.sh"
. "$lib/panes.sh"
. "$lib/sources.sh"
. "$lib/lease.sh"
. "$lib/procs.sh"

lease=$state/watch.lease
tick=${SLUICE_HERDR_TICK:-15}
# The seconds from one run's start to the next's, at least (act).
apart=2
nl='
'
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/herdr-plugin.toml")

# The lease, read by the shell alone: the pid of the watcher holding it,
# that process's identity (lib/procs.sh), and the plugin folder and version
# it runs, so a reinstall replaces it. Nothing renews it.
read_lease() {
  lpid=
  lid=
  lroot=
  lversion=
  [ -f "$lease" ] || return 1
  # Each line as written: an identity read from ps may end in a space.
  {
    IFS= read -r lpid
    IFS= read -r lid
    IFS= read -r lroot
    IFS= read -r lversion
  } 2>/dev/null <"$lease"
  [ -n "$lpid" ]
}

# Whether the lease's process lives and is still the one it names. Where
# no process could be told from a later one given its pid when it took the
# lease (no ps, no /proc), its pid alone is read.
held() {
  read_lease || return 1
  case $lpid in *[!0-9]*) return 1 ;; esac
  kill -0 "$lpid" 2>/dev/null || return 1
  [ "$lid" = "pid:$lpid" ] || [ "$(identity "$lpid")" = "$lid" ]
}

# Held by a watcher of this plugin folder and version.
ours() {
  held && [ "$lroot" = "$root" ] && [ "$lversion" = "$version" ]
}

# Register the server in the environment: its socket's path, its
# herdr, and a hard link to its socket where the filesystem allows one,
# which tells a server started later at the same path from it. A server is
# served while its folder holds `socket`. One registered at a socket other
# than its link's is another server, which starts with nothing set, so the
# watcher sets every token in it. Under the lock, so a watcher dropping
# the server at that moment cannot remove what is written. `due`, written
# after `socket`, is the watcher's marker that the server asked to be read.
register() {
  take_lock || return 1
  mkdir -p "$server"
  sock=${HERDR_SOCKET_PATH:-}
  if [ -n "$sock" ] && [ -e "$sock" ] && ! [ "$sock" -ef "$server/link" ]; then
    [ -e "$server/link" ] && rm -f "$server/tokens.json" "$server/panes.json"
    rm -f "$server/link"
    ln "$sock" "$server/link" 2>/dev/null
  fi
  printf '%s\n' "${HERDR_BIN_PATH:-}" >"$server/herdr"
  printf '%s\n' "$sock" >"$server/socket.tmp.$$" && mv -f "$server/socket.tmp.$$" "$server/socket"
  : >"$server/due"
  drop_lock
}

# The tab-bar segment runs from the host's state, which outlives a
# reinstall; the plugin's own directory does not. The watcher refreshes the
# copy as it starts, and an ensure leaves it. The segment reads the
# folders and the lines the watcher writes beside it, and runs nothing.
# Each file replaced in one step, since herdr may be running it.
copy_segment() {
  mkdir -p "$state/segment/bin" "$state/segment/lib"
  for f in bin/segment.sh lib/folders.sh; do
    cp "$root/$f" "$state/segment/$f.tmp.$$" && mv -f "$state/segment/$f.tmp.$$" "$state/segment/$f"
  done
}

case ${1:-} in
--ensure | --register)
  register
  touch "$state/nudge"
  # The lease's watcher, woken, reads this server's panes at once.
  if ours && kill -USR1 "$lpid" 2>/dev/null; then exit 0; fi
  if [ "$1" = --register ]; then
    # None runs: the herdr server starts one as its own child, by the
    # plugin's action, so none is the child of a popup that closes.
    [ -n "${HERDR_SOCKET_PATH:-}" ] &&
      hd plugin action invoke watch --plugin "${HERDR_PLUGIN_ID:-agentplot.sluice}" >/dev/null 2>&1
    exit 0
  fi
  # None: this command is the watcher, herdr's child, which herdr runs
  # with no wait for its end; what it says goes to the log.
  exec </dev/null >>"$state/watch.log" 2>&1
  shift
  ;;
esac

# The process that started this watcher: the herdr server whose command it
# is. Read by the shell's `kill -0` alone, at each tick and wake.
started_by=$PPID

# An ensure's signal, trapped before the lease can name this watcher.
woke=0
trap 'woke=1' USR1

ticks=-1
[ "${1:-}" = --ticks ] && ticks=$2

# Whether this system lets a process be told apart from one given its pid
# later: not where ps cannot run and there is no /proc (sluice's sandbox on
# macOS, where ps is refused).
me=$(identity $$)
if [ "$me" = "pid:$$" ]; then knowable=false; else knowable=true; fi
unchecked=false

# The server it was started from is served, as an ensure would have it.
register

# Take the lease, unless a live watcher of this folder and version holds
# it. One of another folder or version gives way once it reads the lease
# naming another pid.
take_lock || exit 0
if ours; then
  drop_lock
  exit 0
fi
printf '%s\n%s\n%s\n%s\n' $$ "$me" "$root" "$version" >"$lease.tmp.$$" && mv -f "$lease.tmp.$$" "$lease"
drop_lock
copy_segment
say "watching (pid $$)"
[ "$knowable" = true ] ||
  say "cannot tell a process from a later one given its pid here (no ps, no /proc); the lease names this watcher by its pid alone"

# A source's subshell, this watcher's own child, kept with its identity
# (lib/procs.sh) for a later watcher to check. While this watcher lives it
# needs none: an unreaped child keeps its pid, so kill -0 cannot mistake
# another process for it.
remember() {
  printf '%s\tchild:%s\n' "$1" "$(identity "$1")" >>"$2"
}

# A pid kept alone, at its fork, given its identity; dropped if it has
# ended already, so the pid is never taken for whoever gets it next. Where
# no identity can be read it stays as it was.
settle() {
  if kill -0 "$1" 2>/dev/null; then id=$(identity "$1"); else id=; fi
  [ "$id" = "pid:$1" ] && return 0
  awk -F '\t' -v p="$1" -v id="$id" '
    $1 == p && index($2, "pid:" p ":") == 1 { if (id != "") print p "\t" id; next }
    { print }' "$2" >"$2.tmp.$$" &&
    mv -f "$2.tmp.$$" "$2"
}

# Each process in a dead watcher's pids file that is still the one it
# recorded. Where none can be checked, none is: an unknown pid is never
# ended, and that is said once.
listed() {
  [ "$knowable" = true ] || return 0
  while IFS='	' read -r p id; do
    same_process "$p" "${id#child:}" && echo "$p"
  done <"$1"
}

end_listed() {
  for p in $(listed "$1"); do kill "$p" 2>/dev/null; done
}

unknowable() {
  [ "$knowable" = false ] && [ "$unchecked" = false ] || return 0
  unchecked=true
  say "cannot tell an ended watcher's sources from other processes here (no ps, no /proc); left alone"
}

# This watcher's own: its children by kill -0 alone; a source under one of
# them by its identity, or, where none can be read, while that child lives.
own_listed() {
  child=false
  while IFS='	' read -r p id; do
    case $id in child:*) kill -0 "$p" 2>/dev/null && child=true ;; esac
  done <"$1"
  while IFS='	' read -r p id; do
    case $id in
    child:*) kill -0 "$p" 2>/dev/null && echo "$p" ;;
    *) if same_process "$p" "$id" || { [ "$knowable" = false ] && [ "$child" = true ] && kill -0 "$p" 2>/dev/null; }; then echo "$p"; fi ;;
    esac
  done <"$1"
}

# This watcher's sources, apart from any other's. A watcher killed outright
# never ran its stop: its sources are ended here, and forgotten.
runs=$state/run/$$
for d in "$state"/run/*; do
  [ -d "$d" ] || continue
  p=${d##*/}
  [ "$p" = $$ ] && continue
  kill -0 "$p" 2>/dev/null && continue
  unknowable
  for f in "$d"/*.pids; do
    [ -e "$f" ] && end_listed "$f"
  done
  rm -rf "$d"
done
mkdir -p "$runs"

# A former version's state of the host: the reads of whether a repository
# had records, and the blamed tests it learned from sluice, which the
# documents carry now.
rm -rf "$state/probe" "$state/failed"

# A former version's watchers, one for each server, each with its lease
# and state in its server's folder. Their leases go now, each under
# its own lock, so each gives way within its second; once every holder has
# ended, or after two ticks, the sources a killed one listed are ended by
# their identity and each server's former folders go, its watch.log kept.
olds='docs told told.d checks probe want run failed problem nudge dirty no-sha256 probe.err told-unwritable watch.lease lease.lock'
former=false
formers=
for d in "$state"/servers/*; do
  for f in $olds; do [ -e "$d/$f" ] && former=true; done
  [ -f "$d/watch.lease" ] || continue
  p=
  read -r p _ 2>/dev/null <"$d/watch.lease"
  formers="$formers $p"
  host_lock=$lock
  lock=$d/lease.lock
  take_lock && taken=true || taken=false
  rm -f "$d/watch.lease"
  [ "$taken" = true ] && drop_lock
  lock=$host_lock
done

clear_formers() {
  for d in "$state"/servers/*/run/*; do
    [ -d "$d" ] || continue
    unknowable
    for f in "$d"/*.pids; do
      [ -e "$f" ] && end_listed "$f"
    done
  done
  for d in "$state"/servers/*; do
    for f in $olds; do
      [ -e "$d/$f" ] && rm -rf "${d:?}/$f"
    done
  done
  say "a former version's watchers have given way; each server's former state removed, its watch.log kept"
  former=false
}

# Whether every former holder has ended.
formers_ended() {
  for p in $formers; do
    case $p in '' | *[!0-9]*) continue ;; esac
    kill -0 "$p" 2>/dev/null && return 1
  done
  return 0
}

# End this watcher's sources and give up its lease. A signal's trap runs
# it between any two commands, as a function that turned globbing off or
# set IFS may have left them: both are set back first, so the sources'
# files are found.
stop() {
  set +f
  unset IFS
  for p in ${timer:-} ${pause:-}; do kill "$p" 2>/dev/null; done
  for f in "$runs"/*.pids; do
    [ -e "$f" ] || continue
    for p in $(own_listed "$f"); do kill "$p" 2>/dev/null; done
  done
  rm -rf "$runs" "$state/dirty.$$"
  if take_lock; then
    read_lease && [ "$lpid" = $$ ] && rm -f "$lease"
    drop_lock
  fi
}

# A stop that a signal asks for while the watcher starts a process waits
# until the process is kept: a process forked and not yet kept would
# outlive the watcher, and a source's command, waiting for its input,
# would wait for ever. `starting` holds the stop; `started` runs it, if
# one was asked meanwhile.
starting=false
stop_asked=false
trap 'if [ "$starting" = true ]; then stop_asked=true; else stop; exit 0; fi' INT TERM
trap stop EXIT
started() {
  starting=false
  [ "$stop_asked" = true ] || return 0
  stop
  exit 0
}

# Whether a server's socket is gone, or is a file other than its link's.
gone() {
  gone_s=
  read -r gone_s 2>/dev/null <"$1/socket"
  [ -n "$gone_s" ] || return 1
  [ ! -e "$gone_s" ] || { [ -e "$1/link" ] && ! [ "$gone_s" -ef "$1/link" ]; }
}

# A server no longer served: its registration goes, with what was set in it
# and its panes; a former version's watch.log stays.
unregister() {
  rm -rf "$1/socket" "$1/herdr" "$1/link" "$1/tokens.json" "$1/seq" "$1/panes.json" "$1/due"
  rmdir "$1" 2>/dev/null
  eval "missed_${1##*/}=0"
}

# What a reading of the panes of the server in folder $1, made through
# `as`, said of it, by its status $2: 3, no answer (herdr did not list
# them), else an answer. One that has not answered twice in a row is
# dropped, under the lock where it can be had, and 1 returned.
answered() {
  an_k=${1##*/}
  if [ "$2" -ne 3 ]; then
    eval "missed_$an_k=0"
    return 0
  fi
  eval "missed_$an_k=\$((\${missed_$an_k:-0} + 1))"
  eval "an_m=\$missed_$an_k"
  [ "$an_m" -ge 2 ] || return 0
  say "the herdr server at $as_s does not answer; no longer served"
  take_lock && an_t=true || an_t=false
  unregister "$1"
  [ "$an_t" = true ] && drop_lock
  return 1
}

# Each server served, tested at a tick by builtins alone: its socket still
# there and still the file its link is. One whose socket is gone or
# another's is dropped under the lock, if it still is, so a server
# registered again at that moment is kept. A server with no socket's path,
# the tests' stand-in run outside herdr, is asked for its panes, since
# nothing else can tell it gone.
check_servers() {
  for c in "$state"/servers/*; do
    [ -f "$c/socket" ] || continue
    if gone "$c" && take_lock; then
      if gone "$c"; then
        say "the herdr server at $gone_s has stopped; no longer served"
        unregister "$c"
        drop_lock
        continue
      fi
      drop_lock
    fi
    [ -n "$gone_s" ] && continue
    if as "$c" hd pane list >/dev/null 2>&1; then answered "$c" 0; else answered "$c" 3; fi
  done
}

# The watcher lives while it serves a server: once every server's socket
# is gone or another's, or none answers, it stops, with its sources.
enough() {
  for en_f in "$state"/servers/*/socket; do
    [ -f "$en_f" ] && return 0
  done
  say "no herdr server left to serve; stopping"
  exit 0
}

# Set the tokens of the server in folder $1 by tokens.sh with its flags,
# from its panes as kept. With --read it reads them first, and that
# pane list is the call that tells whether the server answers.
tokens_of() {
  tk_d=$1
  shift
  as "$tk_d" sh "$root/bin/tokens.sh" "$@"
  tk_st=$?
  case " $* " in *" --read "*) answered "$tk_d" "$tk_st" ;; esac
}

# The tokens of every server, or, with --dirty, of each with a pane in a
# repository in $dirty_repos, in one tokens.sh, which reads the documents
# and the checks once for them all.
each_tokens() {
  et_dirty=${1:-}
  set --
  for et_d in "$state"/servers/*; do
    [ -f "$et_d/socket" ] || continue
    [ "$et_dirty" != --dirty ] || in_repos "$et_d" || continue
    set -- "$@" "$et_d"
  done
  [ $# -eq 0 ] || sh "$root/bin/tokens.sh" "$@"
  return 0
}

# Read the panes of the server in folder $1 and keep them there,
# counting a list herdr did not give.
read_of() {
  if as "$1" keep_panes "$1"; then answered "$1" 0; else answered "$1" 3; fi
}

# The one line of the panes kept for the server in folder $1, in $line_v,
# read by the shell: "" where none are kept.
line_of() {
  line_v=
  if [ -f "$1/panes.json" ]; then { IFS= read -r line_v <"$1/panes.json"; } 2>/dev/null; fi
  return 0
}

# Whether the server in folder $1 shows a token of the plugin's: a value in
# the one line of its tokens.json that is not empty, read by the shell.
shows() {
  sh_l=
  IFS= read -r sh_l 2>/dev/null <"$1/tokens.json"
  case $sh_l in *':"'[!\"]*) return 0 ;; esac
  return 1
}

# Whether the server in folder $1 keeps a pane in one of the repositories
# in $dirty_repos, by the shell on its one line of panes: a repository
# whose path JSON would escape, or none named, is taken as one it has a
# pane in.
in_repos() {
  line_of "$1"
  [ -n "$line_v" ] || return 1
  ir=1
  ir_ifs=$IFS
  IFS=$nl
  set -f
  for ir_r in $dirty_repos; do
    case $ir_r in
    - | *[\"\\]* | *[[:cntrl:]]*) ir=0 ;;
    *) case $line_v in *"\"repo\":\"$ir_r\""*) ir=0 ;; *) ir=1 ;; esac ;;
    esac
    [ "$ir" = 0 ] && break
  done
  set +f
  IFS=$ir_ifs
  return "$ir"
}

# The repositories of the documents kept since the last taking, a line
# each in $dirty_repos, as their readers wrote them to `dirty`; 1 where
# none was kept. Taken by one mv, so a reader's line written as it is read
# is left for the next.
take_dirty() {
  dirty_repos=
  [ -e "$state/dirty" ] || return 1
  mv -f "$state/dirty" "$state/dirty.$$" 2>/dev/null || return 1
  while IFS= read -r td_l || [ -n "$td_l" ]; do
    dirty_repos="$dirty_repos${td_l:--}$nl"
  done <"$state/dirty.$$"
  [ -n "$dirty_repos" ] || dirty_repos=-$nl
  return 0
}

# Run one source as two processes, each the watcher's child, started
# apart so that the watcher knows each one's pid: its command, in the
# plugin's config directory, and its reader, document.sh, which reads the
# command's output from a named pipe beside the run file, `.out`, keeps
# each document it prints, wakes the watcher for each kept, and marks the
# source ended at its input's end, for the next tick to start it again.
# Both are kept as they start, under a held stop, so a stop at any moment
# ends both. The command is kept by its pid alone too, and given its
# identity by the watcher itself at its next tick (settle_started), with
# no process started for it, for a later watcher to know it once it has
# become the command. A source that names its folders reads a named pipe
# beside its run file, `.in`, which the watcher holds open for writing on
# the descriptor $4 while the source runs, so its input stays open between
# looks; any other's input is closed. Neither process holds another
# source's descriptor. No open of the watcher's waits for another process:
# under dash, a wake's signal fails an open that waits, and the watcher
# ends.
start() {
  # $1 run file, $2 source name, $3 argv as JSON, $4 descriptor, "" for none
  run=$1
  name=$2
  argv=$3
  st_fd=$4
  st_in=/dev/null
  if [ -n "$st_fd" ]; then
    eval "exec $st_fd>&-"
    rm -f "$run.in"
    if ! mkfifo "$run.in"; then
      say "cannot make $run.in; $name is not started"
      return 1
    fi
    st_in=$run.in
    # Held for reading and writing as the source starts, an open that
    # waits for no reader. The command, given it at its fork, finds a
    # writer as it opens its input, even where the watcher has ended.
    eval "exec $st_fd<>\"\$run.in\""
  fi
  rm -f "$run.out"
  if ! mkfifo "$run.out"; then
    say "cannot make $run.out; $name is not started"
    return 1
  fi
  starting=true
  (
    exec 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&-
    cd "$config" || exit 1
    eval "set -- $(printf '%s' "$argv" | jq -r 'map(@sh) | join(" ")')"
    exec "$@"
  ) <"$st_in" >"$run.out" &
  st_cmd=$!
  sh "$root/bin/document.sh" "$name" "$run" $$ 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&- <"$run.out" &
  st_rdr=$!
  printf '%s\tpid:%s:%s\n' "$st_cmd" "$st_cmd" $$ >>"$run.pids"
  remember "$st_cmd" "$run.pids"
  remember "$st_rdr" "$run.pids"
  if [ -n "$st_fd" ]; then
    # Then for writing alone, so a write fails once the command has
    # ended. This open waits for no reader either: the descriptor it
    # replaces is one.
    eval "exec $st_fd>\"\$run.in\""
    eval "fd_${run##*/}=$st_fd"
  fi
  started
  return 0
}

# Write the line $2 on the input of the source of run file $1, in a
# subshell, so a source that ended ends that subshell and not the watcher;
# where the write fails, the source is marked ended for the next tick to
# start it again.
send() {
  eval "sd_fd=\${fd_${1##*/}:-}"
  if [ -n "$sd_fd" ] && (eval "printf '%s\\n' \"\$2\" >&$sd_fd") 2>/dev/null; then return 0; fi
  { : >"$1.ended"; } 2>/dev/null
  return 1
}

# Close the input the watcher holds of every source.
close_inputs() {
  exec 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&-
}

alive() {
  [ -f "$1.pids" ] || return 1
  [ -n "$(own_listed "$1.pids")" ]
}

# Whether a source is to be started: its reader marked it ended when the
# look began, or none of its processes runs.
dead() {
  case $ended in *" ${1##*/} "*) return 0 ;; esac
  ! alive "$1"
}

# The lines of the list $1 but the line $2, in dl_out.
drop_line() {
  dl_out=
  dl_ifs=$IFS
  case $- in *f*) dl_f=true ;; *) dl_f=false ;; esac
  IFS=$nl
  set -f
  for dl_l in $1; do
    [ "$dl_l" = "$2" ] || dl_out="$dl_out$dl_l$nl"
  done
  [ "$dl_f" = true ] || set +f
  IFS=$dl_ifs
}

# The folders followed on the input of the source of run file $1, a line
# each in its file `.follows`, which its reader reads, in fl_v.
follows_of() {
  fl_v=
  [ -f "$1.follows" ] || return 0
  while IFS= read -r fl_l || [ -n "$fl_l" ]; do fl_v="$fl_v$fl_l$nl"; done <"$1.follows"
}

# Keep the folders followed on the input of the source of run file $1 as
# the lines $2, written before what they ask is sent, so the reader keeps
# the line that answers it.
put_follows() {
  { printf '%s' "$2" >"$1.follows.tmp.$$" && mv -f "$1.follows.tmp.$$" "$1.follows"; } 2>/dev/null
}

# What a look found no pane of any server in: each repository's
# folder is removed from the source that serves it, and its documents,
# learned worktrees and told list go with it, so its return is a first
# sight; a source is never stopped for want of panes.
gone_by() {
  for gb_f in "$runs"/*.folder; do
    [ -e "$gb_f" ] || continue
    gb_t=
    gb_r=
    {
      IFS= read -r gb_t
      IFS= read -r gb_r
    } 2>/dev/null <"$gb_f"
    case "$nl$found" in *"$nl$gb_r	"*) continue ;; esac
    leave "$gb_f" "$gb_t" "$gb_r"
  done
  return 0
}

# Remove the folder $2 of repository $3 from the source whose file of it
# is $1, which ends that folder's follow too, with its line, and forget the
# repository: every host's documents of it, by the key document.sh keeps
# them under, and its segment line.
leave() {
  lv_f=$1
  lv_t=$2
  lv_r=$3
  rm -f "$lv_f"
  lv_run=${lv_f%.*.folder}
  [ -e "$lv_run.ended" ] || send "$lv_run" "remove $lv_t"
  follows_of "$lv_run"
  case "$nl$fl_v" in
  *"$nl$lv_t$nl"*)
    drop_line "$fl_v" "$lv_t"
    put_follows "$lv_run" "$dl_out"
    ;;
  esac
  lv_s=$(name_of "$lv_r")-$(sum "$lv_r")
  set -- "$state/worktrees/$(sum "$lv_t")"
  for lv_f in "$state"/docs/*--"$lv_s".* "$state"/told/*--"$lv_s".json "$state/segment/$lv_s"; do
    [ -e "$lv_f" ] && set -- "$@" "$lv_f"
  done
  rm -f "$@"
  drop_line "$timed" "$lv_r"
  timed=$dl_out
  say "no pane is in $lv_r; its folder is off the subscription"
}

# Whether the repository $1 is to be added: unless sluice said it has no
# records there less than five minutes since, with no nudge after.
due_add() {
  da_m=$state/marks/$(sum "$1")
  da_l=
  IFS= read -r da_l 2>/dev/null <"$da_m"
  case $da_l in
  "none "*)
    [ $(($(now) - ${da_l#none })) -ge 300 ] || [ "$state/nudge" -nt "$da_m" ]
    return
    ;;
  esac
  return 0
}

# Follow on the input of the source of run file $1 the worktree of each
# folder of $follow, `worktree <folder>`, and end the follow of each it
# followed that is not among them, `remove <folder>`, unless a repository
# was added by that folder: that follow ends with the repository (leave).
# The folders followed are kept before the lines are sent.
follow_on() {
  fo_run=$1
  follows_of "$fo_run"
  fo_was=$fl_v
  fo_adds=
  for fo_f in "$fo_run".*.folder; do
    [ -e "$fo_f" ] || continue
    fo_t=
    IFS= read -r fo_t 2>/dev/null <"$fo_f"
    fo_adds="$fo_adds$fo_t$nl"
  done
  fo_now=
  fo_send=
  fo_ifs=$IFS
  IFS=$nl
  set -f
  for fo_f in $follow; do
    fo_now="$fo_now$fo_f$nl"
    case "$nl$fo_was" in *"$nl$fo_f$nl"*) ;; *) fo_send="${fo_send}worktree $fo_f$nl" ;; esac
  done
  for fo_f in $fo_was; do
    case "$nl$follow" in *"$nl$fo_f$nl"*) continue ;; esac
    case "$nl$fo_adds" in
    *"$nl$fo_f$nl"*) fo_now="$fo_now$fo_f$nl" ;;
    *) fo_send="${fo_send}remove $fo_f$nl" ;;
    esac
  done
  [ "$fo_now" = "$fo_was" ] || put_follows "$fo_run" "$fo_now"
  for fo_l in $fo_send; do
    send "$fo_run" "$fo_l" || break
  done
  set +f
  IFS=$fo_ifs
  return 0
}

# Sources, repositories and the worktrees followed, from every server's
# panes as kept and the worktree lines kept: when a server's panes
# read changed, a worktree's line came, at the popup's asking, and at a
# tick after a source ended. A folder a pane is in, or the popup asked
# for, is followed until its line comes; the line gives its repository,
# which is added by the top of its worktree. The folders the segment and
# the popup read are kept too.
look() {
  cfg=$(read_sources)
  # The sources whose readers marked them ended, those marks taken up.
  ended=' '
  set --
  for f in "$runs"/*.ended; do
    [ -e "$f" ] || continue
    set -- "$@" "$f"
    f=${f##*/}
    ended="$ended${f%.ended} "
  done
  [ $# -gt 0 ] && rm -f "$@"
  # Every server's kept panes, the lines kept, the popup's asks, each its
  # file and folder, and the folder each repository was added by. Whether
  # every server served has its panes kept and read whole, since only then
  # is a repository known to have no pane: a server whose list failed keeps
  # the panes it had.
  lk_all=true
  set --
  for lk_d in "$state"/servers/*; do
    [ -f "$lk_d/socket" ] || continue
    if [ -f "$lk_d/panes.json" ]; then set -- "$@" "$lk_d/panes.json"; else lk_all=false; fi
  done
  lk_n=$#
  for lk_f in "$state"/worktrees/*; do
    [ -e "$lk_f" ] && set -- "$@" "$lk_f"
  done
  [ $# -gt 0 ] || set -- /dev/null
  lk_wants=
  for lk_f in "$state"/want/*; do
    [ -e "$lk_f" ] || continue
    lk_w=
    IFS= read -r lk_w 2>/dev/null <"$lk_f"
    lk_wants="$lk_wants$lk_f	$lk_w$nl"
  done
  lk_adds=
  for lk_f in "$runs"/*.folder; do
    [ -e "$lk_f" ] || continue
    lk_t=
    lk_r=
    {
      IFS= read -r lk_t
      IFS= read -r lk_r
    } 2>/dev/null <"$lk_f"
    lk_adds="$lk_adds$lk_t	$lk_r$nl"
  done
  # Each a line: `r` a repository with a pane or asked for and the folder
  # to add it by, the top of its worktree; `f` a folder to follow; `w` an
  # ask answered, its file, and `p` one whose line has not come; `k` a
  # folder a pane is in whose line has come and its repository, empty for
  # none; `x` a line kept of a folder no longer followed.
  listed=$(jq -n -R -r --arg s "$state/" --arg wants "$lk_wants" --arg adds "$lk_adds" '
    def rows($t): $t | splits("\n") | select(length > 0) | split("\t");
    [inputs as $l | {f: (input_filename | ltrimstr($s)), v: ($l | try fromjson catch null)}] as $in
    | [$in[] | select(.f | test("^servers/[^/]+/panes\\.json$")) | .v | arrays | .[] | objects
        | select(.cwd | type == "string")] as $panes
    | [$in[] | select((.f | startswith("worktrees/")) and (.v | type) == "object" and (.v.folder | type) == "string")] as $kept
    | ([$kept[] | {(.v.folder): .v}] | add // {}) as $line
    | [rows($wants) | {file: .[0], dir: (.[1] // "")}] as $w
    | ([$panes[] | select(.repo) | {repo, add: (.top // .cwd)}]
        + [$w[] | $line[.dir] | objects | select(.repository | type == "string") | {repo: .repository, add: (.top // .folder)}]
        | unique_by(.repo)) as $found
    | ([$panes[].cwd] | unique) as $cwds
    | ($cwds + [$w[] | select($line[.dir] == null and .dir != "") | .dir] | unique) as $follow
    | ($follow + [$found[].add] + [rows($adds) | select(.[1] as $r | any($found[]; .repo == $r)) | .[0]]) as $keep
    | ($found[] | ["r", .repo, .add]),
      ($follow[] | ["f", .]),
      ($w[] | if $line[.dir] then ["w", .file] else ["p", .file] end),
      ($cwds[] | select($line[.]) | ["k", ., ($line[.].repository | strings // "")]),
      ($kept[] | select(.v.folder as $f | any($keep[]; . == $f) | not) | ["x", .f])
    | join("\t")' "$@" 2>/dev/null)
  # A line removed after it was listed is read as gone (jq's 2); any other
  # failure leaves the panes unread whole.
  case $? in 0 | 2) ;; *) lk_all=false ;; esac
  found=
  follow=
  known=
  prune=
  old_ifs=$IFS
  IFS=$nl
  set -f
  for line in $listed; do
    case $line in
    "r	"*) found="$found${line#r	}$nl" ;;
    "f	"*) follow="$follow${line#f	}$nl" ;;
    "w	"*) rm -f "${line#w	}" ;;
    # An ask whose folder is followed now waits for its line, apart from
    # the asks a wake takes up.
    "p	"*) case $line in *.pending) ;; *) mv -f "${line#p	}" "${line#p	}.pending" 2>/dev/null ;; esac ;;
    "k	"*) known="$known${line#k	}$nl" ;;
    "x	"*) prune="$prune$state/${line#x	}$nl" ;;
    esac
  done
  set +f
  IFS=$old_ifs
  [ "$lk_n" -gt 0 ] && [ "$lk_all" = true ] && gone_by
  # A sources.toml refused is said in the log and the popup, and no
  # source runs from it.
  problem=$(printf '%s' "$cfg" | jq -r '.refused // empty')
  n=$(printf '%s' "$cfg" | jq '.sources | length')
  i=0
  frun=
  ffirst=true
  while [ "$i" -lt "$n" ]; do
    s=$(printf '%s' "$cfg" | jq -c ".sources[$i]")
    i=$((i + 1))
    name=$(printf '%s' "$s" | jq -r .name)
    argv=$(printf '%s' "$s" | jq -c .command)
    run=$runs/$(sum "$name")
    if [ "$(printf '%s' "$s" | jq -r .folders)" != true ]; then
      dead "$run" && {
        rm -f "$run.pids"
        start "$run" "$name" "$argv" ""
      }
      continue
    fi
    if ! command -v sluice >/dev/null 2>&1; then
      problem=$(sluice_problem)
      continue
    fi
    # A descriptor of the watcher's own for each source that names its
    # folders, 3 to 9.
    fd=$((i + 2))
    if [ "$fd" -gt 9 ]; then
      say "$name: no more than seven sources name their folders; not started"
      continue
    fi
    if dead "$run"; then
      rm -f "$run.pids" "$run.ended"
      start "$run" "$name" "$argv" "$fd" || continue
      # The new subscription holds no folder: each the former one served
      # is added again, and each worktree it followed followed again.
      for f in "$run".*.folder; do
        [ -e "$f" ] || continue
        IFS= read -r ft 2>/dev/null <"$f"
        send "$run" "add $ft" || break
      done
      follows_of "$run"
      old_ifs=$IFS
      IFS=$nl
      set -f
      for ft in $fl_v; do
        send "$run" "worktree $ft" || break
      done
      set +f
      IFS=$old_ifs
    fi
    old_ifs=$IFS
    IFS=$nl
    for line in $found; do
      [ -n "$line" ] || continue
      r=${line%%	*}
      t=${line#*	}
      f=$run.$(sum "$r").folder
      [ -e "$f" ] && continue
      due_add "$r" || continue
      # Kept before the line is written, so the reader can tell the
      # folder's repository from its first document.
      printf '%s\n%s\n' "$t" "$r" >"$f"
      send "$run" "add $t" || {
        rm -f "$f"
        break
      }
    done
    IFS=$old_ifs
    # The first source that names its folders follows the panes' worktrees;
    # where it has ended, the next look, which starts it again, does.
    if [ "$ffirst" = true ]; then
      ffirst=false
      [ -e "$run.ended" ] || {
        frun=$run
        follow_on "$run"
      }
    fi
  done
  # The lines of folders followed no more go, where a source follows them.
  if [ -n "$frun" ] && [ -n "$prune" ]; then
    old_ifs=$IFS
    IFS=$nl
    set -f
    # shellcheck disable=SC2086 # the files, a line each
    rm -f $prune
    set +f
    IFS=$old_ifs
  fi
  keep_folders "$known"
  set_problem "$problem"
}

# Whether the server folder $1 is among the lines of $2.
among() {
  case "$nl$2" in *"$nl$1$nl"*) return 0 ;; esac
  return 1
}

# Ask each forecast of the lines $1, a repository, a branch and a
# worktree each, on the input of the source that serves the repository:
# `forecast <branch> <worktree>`, whose answer its reader keeps. One
# no source serves, or whose source has ended, has its forecast's record
# removed, so the next forecast asks it again.
ask_forecasts() {
  af_ifs=$IFS
  IFS=$nl
  set -f
  for af_l in $1; do
    af_r=${af_l%%	*}
    af_l=${af_l#*	}
    af_b=${af_l%%	*}
    af_t=${af_l#*	}
    af_run=
    set +f
    for af_f in "$runs"/*."$(sum "$af_r")".folder; do
      [ -e "$af_f" ] && af_run=${af_f%.*.folder} && break
    done
    set -f
    if [ -z "$af_run" ] || [ -e "$af_run.ended" ] || ! send "$af_run" "forecast $af_b $af_t"; then
      rm -f "$state/checks/$(sum "$af_t")"
    fi
  done
  set +f
  IFS=$af_ifs
  return 0
}

# Write the line the tab-bar segment prints for each repository of the
# lines $1, from its documents of every host, by the key document.sh keeps
# them under: replaced where it changed, gone where there is none to
# show. A repository whose line shows a combination's time under test is
# kept in $timed, for each tick to write it again, so the time moves
# within a tick.
write_segments() {
  ws_done=
  ws_ifs=$IFS
  IFS=$nl
  set -f
  for ws_r in $1; do
    case $ws_r in - | '') continue ;; esac
    case "$nl$ws_done" in *"$nl$ws_r$nl"*) continue ;; esac
    ws_done="$ws_done$ws_r$nl"
    ws_k=$(name_of "$ws_r")-$(sum "$ws_r")
    ws_f=$state/segment/$ws_k
    set +f
    set -- "$state"/docs/*--"$ws_k".json
    set -f
    ws_l=
    ws_t=false
    if [ -e "$1" ]; then
      # The line, then whether it shows a time under test.
      ws_o=$(jqw -s -r --arg r "$ws_r" --argjson now "${SLUICE_HERDR_NOW:-null}" 'include "words";
        ($now // (now | floor)) as $t | map(select(.repository == $r))
        | segment($t), (any(.[].branches[]; testing | any(.started | strings | since($t) != null)) | tostring)' \
        "$@" 2>/dev/null) || continue
      ws_l=${ws_o%"$nl"*}
      ws_t=${ws_o##*"$nl"}
    fi
    drop_line "$timed" "$ws_r"
    timed=$dl_out
    [ "$ws_t" = true ] && timed="$timed$ws_r$nl"
    if [ -z "$ws_l" ]; then
      [ -e "$ws_f" ] && rm -f "$ws_f"
      continue
    fi
    ws_was=
    { IFS= read -r ws_was <"$ws_f" || :; } 2>/dev/null
    [ "$ws_was" = "$ws_l" ] && continue
    [ -d "$state/segment" ] || mkdir -p "$state/segment"
    { printf '%s\n' "$ws_l" >"$ws_f.tmp.$$" && mv -f "$ws_f.tmp.$$" "$ws_f"; } 2>/dev/null
  done
  set +f
  IFS=$ws_ifs
  return 0
}

# Do what the reads and the markers ask. The panes of
# each server in $rd are read and kept; each server in $shown, the minute's
# pass, has its panes read and every token it shows set again, in one
# tokens.sh. Where a worktree's line came, every server's panes are given
# the lines kept. A look follows where a server's panes changed, a line
# came or $ac_look asks; a forecast, once for every server, where its
# panes changed or a document or a line was kept, whose repository's
# segment line is written; then the tokens of every server where panes
# changed, else of each with a pane in a repository whose document or line
# was kept. $ac_all has it do all of these as if every server's panes had
# changed. A run starts the pause that the next one waits for.
act() {
  starting=true
  sleep "$apart" &
  pause=$!
  started
  ac_panes=$ac_all
  ac_ifs=$IFS
  IFS=$nl
  set -f
  # shellcheck disable=SC2086 # the folders, a line each
  set -- $rd
  set +f
  IFS=$ac_ifs
  ac_done=
  for ac_d in "$@"; do
    [ -f "$ac_d/socket" ] || continue
    among "$ac_d" "$ac_done$shown" && continue
    ac_done="$ac_done$ac_d$nl"
    line_of "$ac_d"
    ac_b=$line_v
    read_of "$ac_d"
    line_of "$ac_d"
    [ "$line_v" = "$ac_b" ] || ac_panes=true
  done
  IFS=$nl
  set -f
  # shellcheck disable=SC2086 # the folders, a line each
  set -- $shown
  set +f
  IFS=$ac_ifs
  for ac_d in "$@"; do
    [ -f "$ac_d/socket" ] || continue
    line_of "$ac_d"
    ac_b=$line_v
    tokens_of "$ac_d" --read --refresh
    line_of "$ac_d"
    [ "$line_v" = "$ac_b" ] || ac_panes=true
  done
  ac_lines=false
  if [ -e "$state/worktrees.new" ]; then
    rm -f "$state/worktrees.new"
    ac_lines=true
    for ac_d in "$state"/servers/*; do
      [ -f "$ac_d/socket" ] || continue
      line_of "$ac_d"
      ac_b=$line_v
      join_panes "$ac_d"
      line_of "$ac_d"
      [ "$line_v" = "$ac_b" ] || ac_panes=true
    done
  fi
  enough
  if [ "$ac_panes" = true ] || [ "$ac_look" = true ] || [ "$ac_lines" = true ]; then look; fi
  ac_dirty=false
  take_dirty && ac_dirty=true
  if [ "$ac_dirty" = true ] || [ "$ac_all" = true ]; then
    ac_segs=$dirty_repos
    if [ "$ac_all" = true ]; then
      ac_ifs=$IFS
      IFS=$nl
      set -f
      for ac_l in $found; do ac_segs="$ac_segs${ac_l%%	*}$nl"; done
      set +f
      IFS=$ac_ifs
    fi
    write_segments "$ac_segs"
  fi
  if [ "$ac_panes" = true ] || [ "$ac_dirty" = true ]; then
    ask_forecasts "$(sh "$root/bin/forecast.sh")"
  fi
  if [ "$ac_panes" = true ]; then
    each_tokens
  elif [ "$ac_dirty" = true ]; then
    each_tokens --dirty
  fi
  return 0
}

# Each source's command kept by its pid alone as it started, given its
# identity by this watcher at the tick after, once it has become the
# command; no process is started for it. Where no identity can be read,
# none is tried.
settle_started() {
  [ "$knowable" = true ] || return 0
  for ss_f in "$runs"/*.pids; do
    [ -e "$ss_f" ] || continue
    ss_l=
    while IFS='	' read -r ss_p ss_id; do
      case $ss_id in "pid:$ss_p:"*) ss_l="$ss_l $ss_p" ;; esac
    done <"$ss_f"
    for ss_p in $ss_l; do settle "$ss_p" "$ss_f"; done
  done
  return 0
}

# Whether the herdr server that started this watcher still runs. Where it
# has ended, the watcher stops with its sources, and, where it serves
# another server, asks the first that answers to start the next watcher by
# the plugin's action `watch`, as that server's own child.
owned() {
  kill -0 "$started_by" 2>/dev/null && return 0
  say "the herdr server that started this watcher has ended; stopping"
  stop
  trap - EXIT INT TERM
  for ow_d in "$state"/servers/*; do
    [ -f "$ow_d/socket" ] || continue
    gone "$ow_d" && continue
    if as "$ow_d" hd plugin action invoke watch --plugin "${HERDR_PLUGIN_ID:-agentplot.sluice}" >/dev/null 2>&1; then
      say "the herdr server at $as_s starts the next watcher"
      break
    fi
  done
  exit 0
}

# Whether the lease names this watcher still: one that reads another pid
# there stops with its sources.
mine() {
  read_lease
  [ "$lpid" = $$ ] && return 0
  say "the lease names another watcher (${lpid:-none}); stopping"
  exit 0
}

# Whether an ensure or the popup asked for a reading since the last, their
# markers taken up: the folders of the servers whose ensure left `due`, a
# line each in $due, and whether the popup left a `want/<sum>`, in
# $ak_want, which the look reads.
asked() {
  due=
  ak_want=false
  set --
  for ak_f in "$state"/servers/*/due; do
    [ -e "$ak_f" ] || continue
    set -- "$@" "$ak_f"
    due="$due${ak_f%/due}$nl"
  done
  # An ask whose folder's line has not come waits for the line.
  for ak_f in "$state"/want/*; do
    case $ak_f in *.pending) continue ;; esac
    [ -e "$ak_f" ] && ak_want=true && break
  done
  [ $# -gt 0 ] && rm -f "$@"
  [ -n "$due" ] || [ "$ak_want" = true ]
}

# Whether anything waits for a run: a server whose ensure asked to be
# read, in $waiting, or a document or a worktree's line kept.
changed() {
  [ -n "$waiting" ] || [ -e "$state/dirty" ] || [ -e "$state/worktrees.new" ]
}

# Do what waits, in one run, where anything does.
catch_up() {
  changed || return 0
  rd=$waiting
  waiting=
  shown=
  ac_look=false
  ac_all=false
  act
}

# A wake. The popup's repository is looked for now. The servers whose
# ensure asked are read, and again at each of the next two ticks, so that
# what herdr is told of a pane just after it opens is read a whole tick
# after the ensure however soon the next tick comes; a document or a
# worktree's line kept has the tokens of the servers with a pane in its
# repository set, and what moved forecast: at once, or, within the pause
# since the last run, at its end, with whatever else comes by then. A
# source's end waits for the tick.
wake() {
  owned
  mine
  if asked; then
    waiting="$waiting$due"
    next1="$next1$due"
    next2="$next2$due"
    [ "$ak_want" = true ] && look
  fi
  [ -n "$pause" ] || catch_up
}

# A tick. The shell's own tests read its folder's manifest, the
# lease, each server's socket, the sources' ends and the markers; it forks
# for what they found changed, for the servers whose ensure asked to be
# read again at this tick, every fourth tick for the minute's pass of each
# server that shows a token, and while a segment line shows a time under
# test, to write it again. It tests no worktree's head: a head that moves
# comes as its worktree's line.
tock() {
  # Its folder's manifest gone or newer than its lease: the plugin was
  # reinstalled there, or a former version put back. The next server's
  # event starts the watcher of the folder installed.
  if [ ! -e "$root/herdr-plugin.toml" ] || [ "$root/herdr-plugin.toml" -nt "$lease" ]; then
    say "the plugin in $root was replaced or removed; stopping"
    exit 0
  fi
  owned
  mine
  settle_started
  if [ "$former" = true ] && { formers_ended || [ "$ticked" -ge 2 ]; }; then clear_formers; fi
  check_servers
  enough
  # A server read at a tick is read again at the next; one read at a wake,
  # at the next two.
  # What still waits for a run is taken up in this one.
  rd=$next1$waiting
  waiting=
  next1=$next2
  next2=
  # The first tick, at its start, takes nothing as kept: it looks, forecasts
  # and sets every server's tokens whatever its reads find.
  ac_look=false
  ac_all=false
  if [ "$ticked" -eq 0 ]; then
    ac_look=true
    ac_all=true
  fi
  if asked; then
    rd="$rd$due"
    next1="$next1$due"
    ac_look=$ak_want
  fi
  shown=
  if [ "$ticked" -gt 0 ] && [ $((ticked % 4)) -eq 0 ]; then
    for tk_d in "$state"/servers/*; do
      [ -f "$tk_d/socket" ] && shows "$tk_d" && shown="$shown$tk_d$nl"
    done
  fi
  for f in "$runs"/*.ended; do
    [ -e "$f" ] && ac_look=true && break
  done
  if [ -n "$rd$shown" ] || [ "$ac_look" = true ] || [ -e "$state/dirty" ] || [ -e "$state/worktrees.new" ]; then act; fi
  [ -z "$timed" ] || write_segments "$timed"
}

ticked=0
# The first tick, at its start, reads every server registered, as their
# ensures would have it, and the next reads them again.
for d in "$state"/servers/*; do
  [ -f "$d/socket" ] && : >"$d/due"
done
next1=
next2=
waiting=
timer=
pause=
timed=
found=
while :; do
  tock
  enough
  ticked=$((ticked + 1))
  [ "$ticks" -gt 0 ] && ticks=$((ticks - 1))
  if [ "$ticks" -eq 0 ]; then
    # A bounded run lets its sources finish before it stops, their inputs
    # closed; a signal ends the shell's wait, which is taken up again.
    close_inputs
    until wait; do :; done
    pause=
    each_tokens
    break
  fi
  # The tick's one sleep, waited on until it ends: a signal ends the wait
  # at once, the markers say what changed, and the wait is taken up again
  # on the same sleep.
  starting=true
  sleep "$tick" &
  timer=$!
  started
  while :; do
    if [ "$woke" = 1 ]; then
      woke=0
      wake
      enough
      continue
    fi
    # The pause since the last run, waited on first; at its end, what
    # came meanwhile is done in one run, by the tick itself where the
    # tick's sleep has ended too, so changes that never stop hold up
    # neither.
    if [ -n "$pause" ]; then
      wait "$pause"
      [ "$woke" = 1 ] && continue
      pause=
      kill -0 "$timer" 2>/dev/null || break
      catch_up
      enough
      continue
    fi
    wait "$timer"
    [ "$woke" = 1 ] || break
  done
  timer=
done
