#!/usr/bin/env bash
# gpu-vram-guard.sh: prevents llama-server processes from
# silently overflowing the 24 GB GPU VRAM into host GTT RAM
# (1 tok/s). Wired on a systemd timer (deploy/systemd/
# gpu-vram-guard.timer, Lane 5 item 9).
#
# Usage:
#   gpu-vram-guard.sh [--dry-run]
#
# Policy:
# - Enumerate every running llama-server process and inspect its -m model.
# - Dedup: if >= 2 processes load the same large model (*Glimmer*, *27B*,
#   *30B*, *70B*, or model file >= 4 GiB), terminate any non-Docker
#   (host/nohup) duplicate cleanly (TERM, wait 3s, KILL). Docker
#   processes are the managed services and are never killed.
# - Total budget (Lane 5 item 9, Critic 7, 2026-12-07): the dedup
#   rule alone would not have caught the 2026-12-04 incident, where
#   five DIFFERENT models filled the card together. After dedup, if
#   total VRAM used is at or over VRAM_BUDGET_PCT of the card
#   (default 90), terminate host (non-Docker) llama-server
#   processes, largest model file first, re-measuring after each
#   one, until the card is under budget or only Docker processes
#   remain. A card still at or over VRAM_WARN_PCT (default 96)
#   after every killable process is gone emits the high-pressure
#   WARN with all active llama-server PIDs and models.
#
# Knobs (environment, with defaults, never compiled in):
#   VRAM_BUDGET_PCT   total budget that triggers budget kills (90)
#   VRAM_WARN_PCT     pressure warning threshold after kills (96)
#   PROC_ROOT         process tree root (/proc); the fixture
#                     test overrides it
#   DRM_ROOT          DRM sysfs root (/sys/class/drm); the
#                     fixture test overrides it

set -u

DRY_RUN=0
if [ "${1:-}" = "--dry-run" ]; then
    DRY_RUN=1
fi

VRAM_BUDGET_PCT=${VRAM_BUDGET_PCT:-90}
VRAM_WARN_PCT=${VRAM_WARN_PCT:-96}
PROC_ROOT=${PROC_ROOT:-/proc}
DRM_ROOT=${DRM_ROOT:-/sys/class/drm}

ts() {
    date -u +"%Y-%m-%dT%H:%M:%SZ"
}

read_vram() {
    vram_used=$(cat "$DRM_ROOT"/card*/device/mem_info_vram_used 2>/dev/null | head -n 1 || echo 0)
    vram_total=$(cat "$DRM_ROOT"/card*/device/mem_info_vram_total 2>/dev/null | head -n 1 || echo 0)
    vram_pct=0
    if [ "${vram_total:-0}" -gt 0 ]; then
        vram_pct=$(( (vram_used * 100) / vram_total ))
    fi
}
read_vram
# Dry-run projection: starts at the measured usage and
# kill_one subtracts each would-kill model's file size.
projected_used=$vram_used

declare -A model_pids
declare -A pid_is_docker
declare -A pid_model_path
declare -A pid_model_size

for pid_dir in "$PROC_ROOT"/[0-9]*; do
    pid=${pid_dir##*/}
    [ -r "$pid_dir/cmdline" ] || continue
    cmd=$(tr '\0' ' ' < "$pid_dir/cmdline" 2>/dev/null || true)
    case "$cmd" in
        *llama-server*) ;;
        *) continue ;;
    esac

    model=""
    set -- $cmd
    while [ $# -gt 0 ]; do
        if [ "$1" = "-m" ] || [ "$1" = "--model" ]; then
            shift
            model="${1:-}"
            break
        fi
        shift
    done
    [ -n "$model" ] || continue

    base=$(basename "$model")
    is_docker=0
    if grep -qaE 'docker|containerd' "$pid_dir/cgroup" 2>/dev/null; then
        is_docker=1
    fi

    pid_is_docker["$pid"]=$is_docker
    pid_model_path["$pid"]="$model"
    pid_model_size["$pid"]=$(stat -c%s "$model" 2>/dev/null || echo 0)
    model_pids["$base"]="${model_pids[$base]:-} $pid"
done

killed=0
# killed_pids records every process the guard terminated (or,
# in dry-run, would terminate), so the budget pass never
# counts the same process twice.
declare -A killed_pids

kill_one() {
    # $1 = pid, $2 = reason line prefix, $3 = model label
    local pid=$1 prefix=$2 model=$3
    if [ "$DRY_RUN" -eq 1 ]; then
        echo "$(ts) INFO dry_run_would_kill pid=$pid model=$model reason=$prefix"
        projected_used=$(( projected_used - ${pid_model_size[$pid]:-0} ))
        if [ "${vram_total:-0}" -gt 0 ]; then
            vram_pct=$(( (projected_used * 100) / vram_total ))
        fi
    else
        echo "$(ts) WARN ${prefix} pid=$pid model=$model"
        kill "$pid" 2>/dev/null || true
        sleep 3
        if kill -0 "$pid" 2>/dev/null; then
            kill -9 "$pid" 2>/dev/null || true
        fi
        killed=$((killed + 1))
    fi
    killed_pids["$pid"]=1
}

for base in "${!model_pids[@]}"; do
    pids=(${model_pids[$base]})
    [ "${#pids[@]}" -ge 2 ] || continue

    is_large=0
    case "$base" in
        *Glimmer*|*glimmer*|*27B*|*27b*|*30B*|*30b*|*70B*|*70b*) is_large=1 ;;
    esac
    if [ "$is_large" -eq 0 ]; then
        sample_pid=${pids[0]}
        if [ "${pid_model_size[$sample_pid]:-0}" -ge 4294967296 ]; then
            is_large=1
        fi
    fi
    [ "$is_large" -eq 1 ] || continue

    echo "$(ts) WARN duplicate_large_model model=$base pids=${pids[*]} vram_pct=${vram_pct}%"
    for pid in "${pids[@]}"; do
        if [ "${pid_is_docker[$pid]}" -eq 0 ]; then
            kill_one "$pid" "killing_host_duplicate_llama" "$base"
        fi
    done
done

# Total budget pass: host processes only, largest model
# first, re-measuring after each kill. In dry-run nothing
# is signalled and the projection (projected_used, kept
# current by kill_one) subtracts each would-kill model's
# file size from the measured usage, which is the honest
# lower bound of what the kill would free.
if [ "$DRY_RUN" -eq 0 ]; then
    read_vram
    projected_used=$vram_used
fi
while [ "$vram_pct" -ge "$VRAM_BUDGET_PCT" ]; do
    next_pid=""
    next_size=-1
    for pid in "${!pid_model_path[@]}"; do
        [ "${pid_is_docker[$pid]}" -eq 0 ] || continue
        [ -z "${killed_pids[$pid]:-}" ] || continue
        if [ "${pid_model_size[$pid]}" -gt "$next_size" ]; then
            next_size=${pid_model_size[$pid]}
            next_pid=$pid
        fi
    done
    [ -n "$next_pid" ] || break
    echo "$(ts) WARN vram_over_budget vram_pct=${vram_pct}% budget_pct=${VRAM_BUDGET_PCT}% used=${vram_used} total=${vram_total}"
    kill_one "$next_pid" "killing_host_over_budget_llama" "$(basename "${pid_model_path[$next_pid]}")"
    if [ "$DRY_RUN" -eq 0 ]; then
        read_vram
    fi
done

if [ "$vram_pct" -ge "$VRAM_WARN_PCT" ]; then
    echo "$(ts) WARN high_vram_pressure vram_pct=${vram_pct}% used=${vram_used} total=${vram_total} killed=${killed}"
    for pid in "${!pid_model_path[@]}"; do
        echo "$(ts) INFO active_llama pid=$pid docker=${pid_is_docker[$pid]} model=${pid_model_path[$pid]}"
    done
else
    echo "$(ts) INFO gpu_vram_ok vram_pct=${vram_pct}% killed=${killed}"
fi
