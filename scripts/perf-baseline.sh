#!/bin/bash
# Measure the performance baseline of the application shell.
#
# Prints the time from launch to the first rendered frame and the CPU the
# process used while its window sat idle, then exits non-zero if either misses
# the budget in docs/superpowers/specs (section 7): first frame under one
# second, idle CPU under 1%.
#
# The application's window appears on screen for about ten seconds.
#
# Usage: scripts/perf-baseline.sh
set -euo pipefail

cd "$(dirname "$0")/.."

FIRST_FRAME_BUDGET_MS=1000
IDLE_CPU_BUDGET=1.0
WARMUP_SECONDS=5
IDLE_WINDOW_SECONDS=5

cargo build --release -p onerust-ui --bin onerust

LOG=$(mktemp -t onerust-perf)
APP=""
cleanup() {
    [ -n "$APP" ] && kill "$APP" 2>/dev/null || true
    [ -n "$APP" ] && wait "$APP" 2>/dev/null || true
    rm -f "$LOG"
}
trap cleanup EXIT

ONERUST_PERF_LOG=1 ./target/release/onerust 2>"$LOG" &
APP=$!

FIRST_FRAME_MS=""
for _ in $(seq 1 200); do
    FIRST_FRAME_MS=$(sed -n 's/^onerust-perf first-frame-ms=//p' "$LOG" | head -1)
    if [ -n "$FIRST_FRAME_MS" ]; then
        break
    fi
    sleep 0.05
done

if [ -z "$FIRST_FRAME_MS" ]; then
    echo "FAIL: the application did not report a first frame within 10 seconds"
    exit 1
fi

# CPU time the process has used so far, in hundredths of a second. The share it
# uses over a quiet window is its idle load; `ps` reports a decaying average
# instead, which still carries the start-up cost.
cpu_time() {
    ps -o time= -p "$1" | awk -F '[:.]' '{ print ($1 * 60 + $2) * 100 + $3 }'
}

sleep "$WARMUP_SECONDS"
START=$(cpu_time "$APP")
sleep "$IDLE_WINDOW_SECONDS"
END=$(cpu_time "$APP")
IDLE_CPU=$(awk -v used="$END" -v start="$START" -v seconds="$IDLE_WINDOW_SECONDS" \
    'BEGIN { printf "%.2f", (used - start) / seconds }')

echo "first-frame-ms=$FIRST_FRAME_MS (budget $FIRST_FRAME_BUDGET_MS)"
echo "idle-cpu=${IDLE_CPU}% over ${IDLE_WINDOW_SECONDS}s (budget $IDLE_CPU_BUDGET%)"

STATUS=0
if awk -v ms="$FIRST_FRAME_MS" -v budget="$FIRST_FRAME_BUDGET_MS" 'BEGIN { exit ms < budget }'; then
    echo "FAIL: the first frame took longer than the budget"
    STATUS=1
fi
if awk -v cpu="$IDLE_CPU" -v budget="$IDLE_CPU_BUDGET" 'BEGIN { exit cpu < budget }'; then
    echo "FAIL: idle CPU is over the budget"
    STATUS=1
fi
exit "$STATUS"
