default:
    @just --list

setup:
    rustup target add aarch64-linux-android x86_64-linux-android
    cargo fetch --locked

fmt:
    cargo fmt

fmt-check:
    cargo fmt --check

lint $target="aarch64-linux-android":
    bash -ec 'source android/env.sh; cargo clippy --release --locked --target "$target" -- -D warnings'

test:
    cargo test --locked

check: fmt-check lint test

build $abi="arm64-v8a":
    bash android/package.sh "$abi"

capture $serial $state:
    bash android/capture.sh "$serial" "$state"

clean:
    cargo clean
    rm -rf dist
