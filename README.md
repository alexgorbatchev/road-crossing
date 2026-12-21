# Road Crossing

Road Crossing began as a hackweek challenge at an SF AI meetup. The goal is a single-player Android game with sound and local score tracking.

This initial project opens an empty portrait GPUI Mobile window. The [gameplay design](gameplay.md) covers movement, hazards, scoring and audio.

## Build

On Linux, install stable Rust with rustup, Clippy and rustfmt, Bash, just, jq, zip, JDK 17+, Android SDK Platform 34 or newer, Build Tools 35 or newer, platform tools and NDK 28. Set `ANDROID_HOME` if the SDK is outside `~/Android/Sdk`. Set `ANDROID_NDK_HOME` to select a specific NDK.

Run `just setup`, then `just check`. Run `just build` for ARM64 phones or `just build x86_64` for an emulator. Both produce debug-signed APKs in `dist/` using an optimized native build. Keep the generated debug key local. It is only for development.

## Inspect on an emulator

With an isolated emulator running, replace SERIAL with its ID from `adb devices`.

```sh
adb -s SERIAL install -r dist/road-crossing-x86_64.apk
adb -s SERIAL shell am start -W -n io.github.alexgorbatchev.roadcrossing/dev.gpui.mobile.GpuiInputActivity
just capture SERIAL launch
```

Capture requires agent-snip on PATH. It checks the foreground app and writes timestamped PNGs under `.state/screenshots/`. Use lowercase state names with hyphens. Run `just clean` to remove build outputs while retaining evidence and the debug key.
