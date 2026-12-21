`Road Crossing` is a single-player Android game for quick, one-handed runs. Guide a fox courier across traffic, rivers and railways and try to beat your best score. The game began as a hackweek challenge at an SF AI meetup.

# What It Does

- **Play anywhere on the field.** Tap to hop forward or swipe in any of four directions. Keep your thumb away from the next hazard.
- **Read the traffic.** Watch the gaps, ride moving logs and wait for trains to clear. Lights and arrows carry the warnings when sound is off.
- **Beat your own record.** Each new row reached safely scores one point. Retry gives you a fresh course and keeps your best.

# How It Works

1. Start on grass and watch the lanes ahead. Your first valid gesture moves the fox.
2. Land on a bank to wait, a log to ride the current or a stone to stay put. A hop over water is safe until landing. A vehicle can hit you in the air.
3. Tap pause or press Back during a run. Resume gives you three seconds to read the frozen scene.
4. On a loss, check the cause and final score. Tap **Retry** to start again.

# How it Really Works

1. The course changes each run. The first two steps are clear, rivers begin after row 15 and the first train crosses just beyond row 30.
2. Your score tracks the farthest safe landing. You can retreat two rows without losing points. Revisiting a row earns nothing.
3. A new level begins every 15 points. The speed limit stops rising at level 6. Later levels vary the layout and timing.
4. The game works offline. It saves your best and sound preference in private app storage. Switching apps pauses play. If Android terminates the process, the next launch starts a new run.

# Prerequisites

- An ARM64 Android device or an x86_64 [Android emulator](https://developer.android.com/studio/run/emulator) with Android 8.0 or later and OpenGL ES 3.0 support.
- A matching APK and [Android SDK Platform Tools](https://developer.android.com/tools/releases/platform-tools) for installation over USB or on an emulator. See the [build and playtest guide](docs/playtest.md) to produce the APK.

# Installation

Set `SERIAL` to the device ID shown by `adb devices`. For an ARM64 phone with USB debugging enabled, run

```sh
adb -s "$SERIAL" install -r dist/road-crossing-arm64-v8a.apk
```

For an x86_64 emulator, use

```sh
adb -s "$SERIAL" install -r dist/road-crossing-x86_64.apk
```

# Quick Start

Open `Road Crossing` in the app launcher. Tap twice, waiting for each landing. The score reaches 2. Wait for a gap before the next tap. Swipe down to step back to safety.

# Configuration

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| Sound | On or off | On | Tap the speaker in the pause menu. Android's media volume controls the output. The choice survives a restart. |

# Gameplay

The [rules](gameplay.md) cover gesture timing, scoring, collision boundaries, signals and difficulty.

# License

The bundled [Fredoka typeface](https://github.com/google/fonts/tree/main/ofl/fredoka) is distributed under the [SIL Open Font License 1.1](assets/fredoka/OFL.txt).
