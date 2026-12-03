#!/usr/bin/env bash
# PreToolUse on Bash: refuse a push, merge or ref update onto a branch
# sluice protects, naming `sluice submit` instead (rule core.4). sluice's
# own git hook refuses local updates already; this says why before git
# does, and covers a push to the remote and `gh pr merge`, which the local
# hook never sees. sluice's host process judges the call, through `sluice
# guard`; anything it cannot read is let through, and the git hook and the
# forge's ruleset still stand (the change
# `sluices-clients-reach-sluice-host-alone`, design "The Claude Code guard
# asks sluice host through `sluice guard`").
#
# bash 3.2. A call that names no push, merge, ref update or pull request
# merge starts no program: the input is read and tested with the shell's
# own `read` and `[[ =~ ]]`, in a loose form that also matches the JSON
# escapes of a newline or a tab between the words. A call that names one
# is handed whole to `sluice guard`, which this shell becomes.

set -u
input=
IFS= read -r -d '' input || true

gap='([[:space:]]|\\[nt])'
call="(^|[^[:alnum:]_-])(git$gap.*(push|merge|update-ref)|gh$gap+pr$gap+merge)"
[[ $input =~ $call ]] || exit 0
command -v sluice >/dev/null 2>&1 || exit 0
exec sluice guard <<<"$input"
