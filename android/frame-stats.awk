# SurfaceFlinger reports desired, actual and ready timestamps in ns. The
# second column can contain zero or INT64_MAX for unpresented buffers.
function fail(reason) {
    print reason > "/dev/stderr"
    exit 2
}
function percentile(p) {
    return intervals[int((count * p + 99) / 100)]
}
BEGIN { cutoff = start }
/^END_WINDOW$/ {
    if (headers != complete + 1) invalid = 1
    if (last <= cutoff) stale = 1
    if (!overlap) wrapped = 1
    overlap = 0
    cutoff = last
    complete++
    next
}
NF == 1 && $1 ~ /^[0-9]+$/ && complete < windows {
    if (refresh && refresh != $1) invalid = 1
    refresh = $1 + 0
    headers++
}
$1 == "TOTAL" && $2 == "PSS:" && $3 ~ /^[0-9]+$/ { pss = $3 / 1024 }
complete < windows && NF == 3 && $2 == cutoff { overlap = 1 }
complete < windows && NF == 3 && $1 ~ /^[0-9]+$/ && $2 ~ /^[0-9]+$/ && $3 ~ /^[0-9]+$/ && $2 > cutoff && $2 < 1e18 {
    if (!first) first = $2
    if (last) {
        if ($2 <= last) unordered = 1
        ms = ($2 - last) / 1e6
        if (ms * 1e6 > 1.5 * refresh) late++
        # These short samples fit in a small sorted list for percentiles.
        for (i = ++count; i > 1 && intervals[i-1] > ms; i--) {
            intervals[i] = intervals[i-1]
        }
        intervals[i] = ms
    }
    last = $2
}
END {
    if (start !~ /^[0-9]+$/ || start <= 0) fail("Missing initial presentation timestamp")
    if (refresh <= 0 || invalid || headers != windows || complete != windows || unordered)
        fail("Invalid refresh period or presentation order")
    if (stale || count < 10) fail("Too few new frames. Keep the game running and unpaused.")
    if (wrapped) fail("Presentation history wrapped between reads. Try a faster device connection.")
    if (pss <= 0) fail("Android did not report app memory")
    fps = 1e9 * count / (last - first)
    printf "%d intervals at %.1f Hz, %.1f fps, median %.2f ms, p95 %.2f ms, max %.2f ms, %d late, %.1f MiB PSS\n", \
        count, 1e9 / refresh, fps, percentile(50), percentile(95), intervals[count], late, pss
    if (fps < min_fps || pss > max_mib) {
        printf "Android limits: at least %.1f fps and at most %.1f MiB PSS\n", min_fps, max_mib > "/dev/stderr"
        exit 1
    }
}
