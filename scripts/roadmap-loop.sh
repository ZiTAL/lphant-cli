#!/usr/bin/env bash
# Cierre autónomo del roadmap: una tarea de NEXT.md por iteración.
# Se detiene en ROADMAP_DONE, ante SUPERVISION_NEEDED, bloqueo o fallos.
#
# Uso:
#   scripts/roadmap-loop.sh            # arranca en primer plano
#   nohup setsid scripts/roadmap-loop.sh >/dev/null 2>&1 &   # desacoplado
#
# Variables:
#   ROOT, BRANCH, MAX_ITER, MAX_BLOCKS, ITER_TIMEOUT
set -uo pipefail

ROOT=${ROOT:-/home/projects/lphant-cli}
cd "$ROOT" || exit 1

BRANCH=${BRANCH:-main}
MAX_ITER=${MAX_ITER:-30}
MAX_BLOCKS=${MAX_BLOCKS:-3}
ITER_TIMEOUT=${ITER_TIMEOUT:-3600}
LOG="$ROOT/roadmap-loop.log"
REPORT="$ROOT/roadmap-loop-report.md"
PROMPT="$ROOT/scripts/roadmap-loop-prompt.md"

if [[ -n "$(git status --porcelain --untracked-files=no)" ]]; then
    echo "working tree is dirty; commit or stash before starting the loop" | tee -a "$LOG"
    exit 1
fi

if ! command -v opencode >/dev/null 2>&1; then
    echo "opencode CLI not found" | tee -a "$LOG"
    exit 1
fi

if [[ ! -f "$PROMPT" || ! -f "$ROOT/NEXT.md" ]]; then
    echo "missing NEXT.md or loop prompt" | tee -a "$LOG"
    exit 1
fi

git checkout -B "$BRANCH" >>"$LOG" 2>&1

last_sentinel=""
write_report() {
    local reason=$1
    {
        echo "# Informe del bucle de cierre"
        echo
        echo "- Fecha: $(date -Is)"
        echo "- Rama: $BRANCH"
        echo "- Motivo de parada: $reason"
        echo "- HEAD: $(git rev-parse --short HEAD)"
        if [[ -n "$last_sentinel" ]]; then
            echo "- Sentinela: $last_sentinel"
        fi
        echo
        echo "## Últimos commits"
        echo '```'
        git log --oneline -12
        echo '```'
        echo
        echo "## Tareas pendientes (NEXT.md)"
        echo '```'
        grep -F -- '- [ ]' NEXT.md || echo "(ninguna)"
        echo '```'
        echo
        echo "## Notas de supervisión"
        if [[ -n "$last_sentinel" ]]; then
            echo "$last_sentinel"
        else
            echo "(sin bloqueos de supervisión)"
        fi
    } >"$REPORT"
}

blocks=0
for ((i = 1; i <= MAX_ITER; i++)); do
    echo "=== iteration $i $(date -Is) ===" | tee -a "$LOG"

    output=$(timeout "$ITER_TIMEOUT" opencode run --auto --agent build \
        "$(cat "$PROMPT")" 2>&1)
    status=$?
    printf '%s\n' "$output" | tee -a "$LOG"

    if grep -Eq '^ROADMAP_DONE[[:space:]]*$' <<<"$output"; then
        echo "roadmap complete after $i iteration(s)" | tee -a "$LOG"
        write_report "completado"
        exit 0
    fi

    if grep -Eq '^SUPERVISION_NEEDED: ' <<<"$output"; then
        last_sentinel=$(grep -Em1 '^SUPERVISION_NEEDED: ' <<<"$output")
        echo "supervision needed; stopping: $last_sentinel" | tee -a "$LOG"
        write_report "supervisión necesaria: $last_sentinel"
        exit 4
    fi

    if grep -Eq '^TASK_BLOCKED: ' <<<"$output"; then
        last_sentinel=$(grep -Em1 '^TASK_BLOCKED: ' <<<"$output")
        echo "task blocked; stopping: $last_sentinel" | tee -a "$LOG"
        write_report "tarea bloqueada: $last_sentinel"
        exit 4
    fi

    if grep -Eq '^TASK_DONE: ' <<<"$output"; then
        blocks=0
    else
        blocks=$((blocks + 1))
        echo "no progress sentinel (status=$status, $blocks/$MAX_BLOCKS)" | tee -a "$LOG"
    fi

    if ((blocks >= MAX_BLOCKS)); then
        echo "stopping after $blocks consecutive failures" | tee -a "$LOG"
        write_report "bloqueado tras $blocks fallos consecutivos sin sentinela"
        exit 2
    fi
done

echo "max iterations ($MAX_ITER) reached" | tee -a "$LOG"
write_report "máximo de iteraciones"
exit 3
