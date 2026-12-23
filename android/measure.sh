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
layers=$(device dumpsys SurfaceFlinger --list | awk -v app="$activity" '
    { sub(/^RequestedLayerState[{]/, ""); sub(/[ }].*/, "") }
    $0 == app || (index($0, app "#") == 1 && substr($0, length(app)+2) ~ /^[0-9]+$/) {print}
')
if [[ -z $layers ]]; then
    echo 'No Road Crossing presentation surface found' >&2
    exit 2
fi
# Android can keep a detached cover surface and its old frame history
# after unfolding. Choose one surface before sampling, never mix histories.
selected=$(
    while IFS= read -r candidate; do
        echo "LAYER $candidate"
        device dumpsys SurfaceFlinger --latency "$candidate" </dev/null || exit 2
    done <<< "$layers" | awk -f android/presented-layer.awk
)
read -r layer start <<< "$selected"
{
    # Leave room for ADB overhead in the 128-entry history, even at 240 Hz.
    for _ in 1 2 3 4 5 6 7 8; do
        sleep 0.375
        device dumpsys SurfaceFlinger --latency "$layer"
        echo END_WINDOW
    done
    foreground
    device dumpsys meminfo "$pkg"
} | awk -v start="$start" -v min_fps=30 -v max_mib=160 -v windows=8 -f android/frame-stats.awk
