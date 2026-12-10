#!/usr/bin/env bash
# Unsupervised roadmap loop: one atomic NEXT.md task per iteration.
set -uo pipefail

ROOT=${ROOT:-/home/projects/lphant-cli}
cd "$ROOT"

BRANCH=${BRANCH:-roadmap-autoloop}
MAX_ITER=${MAX_ITER:-40}
MAX_FAILS=${MAX_FAILS:-3}
ITER_TIMEOUT=${ITER_TIMEOUT:-3600}
LOG="$ROOT/autoloop.log"
PROMPT="$ROOT/scripts/autoloop-prompt.md"

if [[ -n "$(git status --porcelain)" ]]; then
    echo "working tree is dirty; commit or stash before starting the loop" | tee -a "$LOG"
    exit 1
fi

if ! command -v opencode >/dev/null 2>&1; then
    echo "opencode CLI not found" | tee -a "$LOG"
    exit 1
fi

git checkout -B "$BRANCH" >>"$LOG" 2>&1

fails=0
for ((i = 1; i <= MAX_ITER; i++)); do
    echo "=== iteration $i $(date -Is) ===" | tee -a "$LOG"

    output=$(timeout "$ITER_TIMEOUT" opencode run --auto --agent build \
        "$(cat "$PROMPT")" 2>&1)
    status=$?
    printf '%s\n' "$output" | tee -a "$LOG"

    if grep -q 'ROADMAP_DONE' <<<"$output"; then
        echo "roadmap complete after $i iteration(s)" | tee -a "$LOG"
        exit 0
    fi

    if grep -q 'TASK_BLOCKED' <<<"$output"; then
        fails=$((fails + 1))
        echo "task blocked ($fails/$MAX_FAILS)" | tee -a "$LOG"
    elif grep -q 'TASK_DONE' <<<"$output"; then
        fails=0
    else
        fails=$((fails + 1))
        echo "no progress sentinel (status=$status, $fails/$MAX_FAILS)" | tee -a "$LOG"
    fi

    if ((fails >= MAX_FAILS)); then
        echo "stopping after $fails consecutive failures/blocks" | tee -a "$LOG"
        exit 2
    fi
done

echo "max iterations ($MAX_ITER) reached" | tee -a "$LOG"
exit 3
