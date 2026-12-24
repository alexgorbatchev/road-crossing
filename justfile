default:
    @just --list

setup:
    rustup target add aarch64-linux-android x86_64-linux-android
    cargo fetch --locked

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

lint $target="aarch64-linux-android":
    bash -ec 'source android/env.sh; cargo clippy --release --locked --target "$target" -- -D warnings'

lint-host:
    cargo clippy --workspace --all-targets --locked -- -D warnings

[positional-arguments]
test *args:
    cargo test --workspace --locked "$@"

# Select host tests using both sides of renames and any new, untracked inputs.
test-affected $base="":
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -z $base ]]; then base=$(git merge-base HEAD origin/main); fi
    changes=$(git diff --name-only --no-renames "$base" --)
    new=$(git ls-files --others --exclude-standard)
    declare -A selected=()
    all=false
    while IFS= read -r path; do
        case "$path" in
            ""|*.md|docs/*|glossary/*|examples/glossary/*|.gitignore|assets/fredoka/OFL.txt) ;;
            src/android.rs|src/playback.rs|android/*)
                echo "$path uses the Android device checks" ;;
            src/*/tests.rs)
                module=${path#src/}
                selected[${module%%/*}]=1 ;;
            src/art/*|assets/fredoka/*) selected[art]=1 ;;
            src/input.rs|src/input/*) selected[input]=1; selected[art]=1; selected[sound]=1 ;;
            Cargo.*|src/lib.rs|src/course.rs|src/game.rs|src/sound.rs|justfile)
                echo "$path affects the shared crate"
                all=true ;;
            *)
                echo "$path has unknown impact in road-crossing"
                all=true ;;
        esac
    done <<< "$changes"$'\n'"$new"
    if "$all"; then
        echo "Selecting all road-crossing tests"
        exec just test
    elif (( ${#selected[@]} == 0 )); then
        echo "No host tests affected"
    else
        filters=()
        for module in "${!selected[@]}"; do filters+=("$module::tests"); done
        echo "Selecting ${filters[*]}"
        exec just test --lib -- "${filters[@]}"
    fi

coverage:
    cargo llvm-cov --locked --lib --ignore-filename-regex '/tests(\.rs$|/)' --fail-under-lines 90 --fail-under-functions 90

# Measure rendering, missed frame budgets and allocation traffic on the host.
perf-frames $runs="1":
    cargo run --locked --release --example performance -- "$runs"

# Collect RSS for the game process alone, excluding Cargo and the sampler.
perf-memory:
    #!/usr/bin/env bash
    set -euo pipefail
    executable=$(cargo build --release --locked --example performance --message-format=json-render-diagnostics | jq -er 'select(.target.name == "performance" and .executable) | .executable')
    uv run --no-project python3 -I scripts/profile/measure.py --isolate-env --memmap \
        --warmup 0.2 --duration 5 --interval 0.05 --max-rss 48MiB -- "$executable" --loop

# Measure a running game without changing devices, relaunching or sending input.
perf-android $serial:
    bash android/measure.sh "$serial"

# Set PERF_SERIAL to include fresh Android presentations and app memory.
perf: perf-frames perf-memory
    bash android/test-frame-stats.sh
    @if [ -n "${PERF_SERIAL:-}" ]; then just perf-android "$PERF_SERIAL"; fi

# Photograph the interface again, or only the entries with the given codes.
[positional-arguments]
glossary *codes:
    node glossary/refresh.mjs "$@"

# Check that glossary entries, captures and media agree, without rendering.
glossary-check:
    node glossary/refresh.mjs --offline

# Draw glossary scenes: `list`, or `capture DIRECTORY [SCENE...]`.
[positional-arguments]
scenes *args:
    cargo run --quiet --locked --release --example glossary -- "$@"

check: fmt-check lint lint-host test glossary-check perf

build $abi="arm64-v8a":
    bash android/package.sh "$abi"

# Describe signed release APKs for installed copies of the game. Attach
# dist/update.json to the same GitHub release.
[positional-arguments]
manifest notes *apks:
    #!/usr/bin/env bash
    set -euo pipefail
    notes=$1; shift
    metadata=$(cargo metadata --locked --format-version 1)
    version=$(jq -er '.packages[] | select(.name=="road-crossing") | .version' <<< "$metadata")
    updater=$(jq -er '.packages[] | select(.name=="gpui-mobile-updater") | .manifest_path' <<< "$metadata")
    mkdir -p dist
    bash "$(dirname "$updater")/scripts/manifest.sh" --notes "$notes" --output dist/update.json \
        --base-url "https://github.com/alexgorbatchev/road-crossing/releases/download/v$version" "$@"
    cat dist/update.json

# Launch the installed APK on the selected device.
[positional-arguments]
run serial *args:
    serial=$1; shift; adb -s "$serial" shell am start -W -n io.github.alexgorbatchev.roadcrossing/dev.gpui.mobile.CrossingActivity "$@"

capture $serial $state:
    bash android/capture.sh "$serial" "$state"

clean:
    cargo clean
    rm -rf dist
