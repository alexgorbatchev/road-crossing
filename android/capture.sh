#!/usr/bin/env bash
set -euo pipefail
serial=${1:?device serial required}
state=${2:?state name required}
[[ $state =~ ^[a-z0-9][a-z0-9-]*$ ]] || { echo 'Use lowercase words and hyphens' >&2; exit 2; }
focus=$(adb -s "$serial" shell dumpsys window)
grep -Eq 'mCurrentFocus=.* io.github.alexgorbatchev.roadcrossing/' <<< "$focus" || {
    echo 'Bring Road Crossing to the foreground first' >&2
    exit 1
}
mkdir -p .state/screenshots
output=".state/screenshots/$state-$(date -u +%Y%m%dT%H%M%S%NZ).png"
agent-snip screen capture --adb "$serial" -o "$output"
agent-snip image info "$output"
