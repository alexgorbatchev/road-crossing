# Actual presentation is the middle column. Ignore pending and dropped frames.
$1 == "LAYER" { layer = $2; next }
layer && NF == 3 && $2 ~ /^[0-9]+$/ && $2 > 0 && $2 < 1e18 {
    if ($2 > latest) {
        latest = $2
        active = layer
        tied = 0
    } else if ($2 == latest && layer != active) tied = 1
}
END {
    if (!active || tied) {
        print "No unique latest Road Crossing presentation" > "/dev/stderr"
        exit 2
    }
    print active, latest
}
