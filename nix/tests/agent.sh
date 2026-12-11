#!/bin/sh
# The agent's cases on nix-darwin, which nix/check.sh test runs beside the
# evaluated ones and the activation's. It is given two files, the agent's
# line with the module's package and with none, as nix/tests/default.nix
# gives them, and runs a line by sh -c in a scratch folder of its own for
# each case: The program in place, A first switch and No package. Linux has
# no wait4path, so `/bin/wait4path /nix/store` is replaced by `true`, and
# /run/current-system by a scratch link. The program is a stand-in that
# writes its arguments to a file and exits 7, and the line's PATH holds
# sleep alone, so no case runs the host's own sluice. It prints each failure
# as one line, nix: agent: <case>: <what>, and nothing where every case
# holds.
set -eu

if [ $# -ne 2 ]; then
  echo "usage: sh nix/tests/agent.sh <the line with the package> <the line with none>" >&2
  exit 2
fi
packaged=$(cat "$1")
unpackaged=$(cat "$2")
wait4path='/bin/wait4path /nix/store'
system=/run/current-system

dir=
cases=0
shell=$(command -v sh)
# The status the stand-in exits with, which the line exits with too.
stands=7

# A case's folder: its stand-in, which writes its arguments to `ran`.
fresh() {
  cases=$((cases + 1))
  dir=$scratch/$cases
  mkdir -p "$dir/bin"
  : >"$dir/out"
  : >"$dir/err"
  cat >"$dir/stand-in" <<EOF
#!$shell
printf '%s\n' "\$*" >>'$dir/ran'
exit $stands
EOF
  chmod +x "$dir/stand-in"
}

# `$1` with each `$2` in it replaced by `$3`.
replaced() {
  printf '%s\n' "$1" | FROM=$2 TO=$3 awk '{
    out = ""
    while ((i = index($0, ENVIRON["FROM"])) > 0) {
      out = out substr($0, 1, i - 1) ENVIRON["TO"]
      $0 = substr($0, i + length(ENVIRON["FROM"]))
    }
    print out $0
  }'
}

# The line `$1` started by sh -c in the case's folder, with the PATH `$2`.
# Its status is written to `status` once it ends.
start() {
  (
    cd "$dir"
    PATH=$2 "$shell" -c "$1" >"$dir/out" 2>"$dir/err" &
    echo $! >"$dir/pid"
    code=0
    wait $! || code=$?
    echo "$code" >"$dir/status"
  ) &
}

# The case's line stopped where it still runs, and its subshell waited for.
stop() {
  if [ -n "$dir" ] && [ -s "$dir/pid" ] && ! ended; then
    kill "$(cat "$dir/pid")" 2>/dev/null || true
  fi
  wait
}

ended() {
  [ -s "$dir/status" ]
}
spoke() {
  [ -s "$dir/out" ] || [ -s "$dir/err" ] || ended
}
# Whether the test after `$1` holds within `$1` tenths of a second.
within() {
  tenths=$1
  shift
  until "$@"; do
    if [ "$tenths" -le 0 ]; then
      return 1
    fi
    sleep 0.1
    tenths=$((tenths - 1))
  done
}

# What the line has said, its status where it ended, and what the stand-in
# was run with.
heard() {
  out=$(cat "$dir/out")
  said=$(cat "$dir/out" "$dir/err" | paste -s -d ';' -)
  status=$(cat "$dir/status" 2>/dev/null || true)
  ran=$(cat "$dir/ran" 2>/dev/null || true)
}

# A failure of the case `$1`, saying `$2`, where the test after them fails.
expect() {
  named=$1
  what=$2
  shift 2
  if ! "$@"; then
    echo "nix: agent: $named: $what"
  fi
}
not() {
  ! "$@"
}
holds() {
  case $1 in *"$2"*) ;; *) return 1 ;; esac
}

# The line `$1` of the case `$2` with the store's wait replaced by true and
# /run/current-system by the case's link, in `line`.
prepare() {
  expect "$2" "the line runs no $wait4path: $1" holds "$1" "$wait4path"
  line=$(replaced "$1" "$wait4path" true)
  line=$(replaced "$line" "$system" "$dir/current-system")
}

scratch=$(mktemp -d)
trap 'stop; rm -rf "$scratch"' EXIT
# The line's tools: sleep alone.
mkdir "$scratch/tools"
ln -s "$(command -v sleep)" "$scratch/tools/sleep"

named="The program in place"
fresh
mkdir -p "$dir/after/sw/bin"
ln -s "$dir/stand-in" "$dir/after/sw/bin/sluice"
ln -s "$dir/after" "$dir/current-system"
expect "$named" "the line runs no $system/sw/bin/sluice: $packaged" \
  holds "$packaged" "$system/sw/bin/sluice"
prepare "$packaged" "$named"
start "$line" "$scratch/tools"
within 20 ended || true
heard
expect "$named" "the line did not end within two seconds: $said" ended
expect "$named" "the stand-in ran with \"$ran\", not daemon" [ "$ran" = daemon ]
expect "$named" "the line exits $status, not the stand-in's $stands: $said" \
  [ "$status" = "$stands" ]
expect "$named" "the line says \"$said\"" [ -z "$said" ]
stop

named="A first switch"
fresh
mkdir -p "$dir/before/sw/bin" "$dir/after/sw/bin"
ln -s "$dir/stand-in" "$dir/after/sw/bin/sluice"
ln -s "$dir/before" "$dir/current-system"
prepare "$packaged" "$named"
start "$line" "$scratch/tools"
waiting="sluice daemon: waiting for $dir/current-system/sw/bin/sluice, which a switch puts in place"
# What it has said, then a check again a second later.
within 50 spoke || true
sleep 1.2
heard
expect "$named" "the line ended with $status before the switch put sluice in place: $said" \
  not ended
expect "$named" "the stand-in ran with \"$ran\" before the switch put sluice in place" \
  [ -z "$ran" ]
expect "$named" "the line says \"$said\", not once \"$waiting\"" [ "$out" = "$waiting" ]
ln -sfn "$dir/after" "$dir/current-system"
within 20 ended || true
heard
expect "$named" "the line did not end within two seconds of the switch: $said" ended
expect "$named" "the stand-in ran with \"$ran\", not daemon" [ "$ran" = daemon ]
expect "$named" "the line exits $status, not the stand-in's $stands: $said" \
  [ "$status" = "$stands" ]
expect "$named" "the line says \"$said\", not once \"$waiting\"" [ "$said" = "$waiting" ]
stop

named="No package"
fresh
prepare "$unpackaged" "$named"
start "$line" "$dir/bin:$scratch/tools"
waiting="sluice daemon: waiting for sluice on the PATH"
within 50 spoke || true
sleep 1.2
heard
expect "$named" "the line ended with $status before its PATH found sluice: $said" not ended
expect "$named" "the stand-in ran with \"$ran\" before its PATH found sluice" [ -z "$ran" ]
expect "$named" "the line says \"$said\", not once \"$waiting\"" [ "$out" = "$waiting" ]
ln -s "$dir/stand-in" "$dir/bin/sluice"
within 20 ended || true
heard
expect "$named" "the line did not end within two seconds of sluice on its PATH: $said" ended
expect "$named" "the stand-in ran with \"$ran\", not daemon" [ "$ran" = daemon ]
expect "$named" "the line exits $status, not the stand-in's $stands: $said" \
  [ "$status" = "$stands" ]
expect "$named" "the line says \"$said\", not once \"$waiting\"" [ "$said" = "$waiting" ]
stop
