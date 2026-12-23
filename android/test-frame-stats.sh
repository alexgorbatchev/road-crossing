#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

# Folding can leave the previous display in SurfaceFlinger's list.
history() {
    echo "LAYER $1"
    echo 16666667
    echo "0 $2 1"
    echo 0 9223372036854775807 1
}
for side in first last; do
    result=$({
        if [[ $side == first ]]; then history inner 2000000000; fi
        history outer 1000000000
        history empty 0
        if [[ $side == last ]]; then history inner 2000000000; fi
    } | awk -f android/presented-layer.awk)
    [[ $result == 'inner 2000000000' ]]
done
for stamp in 0 1000000000; do
    status=0
    { history outer "$stamp"; history inner "$stamp"; } |
        awk -f android/presented-layer.awk 2>/dev/null || status=$?
    [[ $status == 2 ]]
done

# One old frame, one at the cutoff, 21 fresh frames and two pending buffers.
# Only the middle column is actual presentation time. One frame takes 40 ms.
fixture() {
    echo 16666667
    echo 0 500000000 1
    echo 0 1000000000 1
    for i in {1..21}; do
        if (( i == 15 )); then
            echo END_WINDOW
            echo 16666667
            echo 0 1280000000 1
            echo 0 1300000000 1
        fi
        echo "0 $((1000000000 + i * 20000000 + (i >= 10) * 20000000)) 1"
    done
    echo 0 0 1
    echo 0 9223372036854775807 1
    echo END_WINDOW
    echo 'TOTAL PSS: 122880 TOTAL RSS: 178000'
}

check() {
    local status=0 result
    result=$(awk -v start=1000000000 -v min_fps=30 -v max_mib=160 -v windows=2 "${@:3}" -f android/frame-stats.awk 2>&1) || status=$?
    if [[ $status != "$1" || $result != *"$2"* ]]; then
        echo "Expected $1 and '$2', got $status and '$result'" >&2
        exit 1
    fi
}

fixture | check 0 '20 intervals at 60.0 Hz, 47.6 fps, median 20.00 ms, p95 20.00 ms, max 40.00 ms, 1 late, 120.0 MiB PSS'
fixture | check 1 'Android limits' -v min_fps=50
fixture | check 1 'Android limits' -v max_mib=119
fixture | check 2 'Too few new frames' -v start=1440000000
fixture | check 2 'Missing initial' -v start=0
fixture | sed '$d' | check 2 'did not report app memory'
fixture | sed '1s/.*/invalid/' | check 2 'Invalid refresh'
# Correct total number of headers, but both belong to the same window.
fixture | sed -e '1p' -e '2,$ { /^16666667$/d; }' | check 2 'Invalid refresh'
fixture | sed 's/1440000000/1320000000/' | check 2 'presentation order'
fixture | sed -E '/0 1(3[2-9]|4)[0-9]+ 1/d' | check 2 'Too few new frames'
fixture | sed '1s/16666667/8333333/' | check 2 'Invalid refresh'
# If SurfaceFlinger's circular history wraps between reads, whole frames
# can disappear from the count even though remaining times look valid.
fixture | sed '/^0 1000000000 1$/d' | check 2 'history wrapped'
fixture | sed '/^END_WINDOW$/,$ { /^0 1300000000 1$/d; }' | check 2 'history wrapped'
echo 'Android frame statistics passed'
