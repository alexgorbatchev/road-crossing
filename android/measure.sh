#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
serial=${1:?device serial required}
pkg=io.github.alexgorbatchev.roadcrossing
activity=$pkg/dev.gpui.mobile.CrossingActivity
device() { adb -s "$serial" shell "$@"; }

foreground() {
    local focus
    focus=$(device dumpsys window)
    grep -F 'mCurrentFocus=' <<< "$focus" | grep -Fq " $pkg/" || {
        echo 'Bring Road Crossing to the foreground first' >&2
        exit 2
    }
}

foreground
layer=$(device dumpsys SurfaceFlinger --list | awk -v app="$activity" '
    { sub(/^RequestedLayerState[{]/, ""); sub(/[ }].*/, "") }
    index($0, app "#") == 1 || $0 == app {print}
')
if [[ $layer != "$activity" && ! ${layer#"$activity"} =~ ^#[0-9]+$ ]]; then
    echo 'Expected a single active Road Crossing presentation surface' >&2
    exit 2
fi
latency() { device dumpsys SurfaceFlinger --latency "$layer"; }
start=$(latency | awk 'NF==3 && $2 ~ /^[0-9]+$/ && $2 > 0 && $2 < 1e18 { last = $2 } END { printf "%.0f", last }')
if [[ $start == 0 ]]; then
    echo 'Android reported no presentation history for the game' >&2
    exit 2
fi
{
    # Leave room for ADB overhead in the 128-entry history, even at 240 Hz.
    for _ in 1 2 3 4 5 6 7 8; do
        sleep 0.375
        latency
        echo END_WINDOW
    done
    foreground
    device dumpsys meminfo "$pkg"
} | awk -v start="$start" -v min_fps=30 -v max_mib=160 -v windows=8 -f android/frame-stats.awk
