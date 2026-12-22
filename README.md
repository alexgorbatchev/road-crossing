`Road Crossing` is a single-player Android game for quick, one-handed runs. Guide a fox courier across traffic, rivers and railways and try to beat your best score. The game began as a hackweek challenge at an SF AI meetup.

**[Download for Android (ARM64 APK)](https://github.com/alexgorbatchev/road-crossing/releases/download/v1.0.2/road-crossing-arm64-v8a.apk)** · Android 8.0 or later · [Release notes for 1.0.2](https://github.com/alexgorbatchev/road-crossing/releases/tag/v1.0.2)

<p>
  <a href="docs/screenshots/traffic.png"><img src="docs/screenshots/traffic.png" width="32%" alt="The fox waits on the grass as cars and vans pass on the first road"></a>
  <a href="docs/screenshots/river.png"><img src="docs/screenshots/river.png" width="32%" alt="The fox crosses a river with moving logs and stepping stones in level 2"></a>
  <a href="docs/screenshots/train.png"><img src="docs/screenshots/train.png" width="32%" alt="The fox waits at a red signal as a train approaches from the right in level 3"></a>
</p>

# What It Does

- **Play anywhere on the field.** Tap to hop forward or swipe in any of four directions. Keep your thumb away from the next hazard.
- **Read the traffic.** Watch the gaps, ride moving logs and wait for trains to clear. Lights and arrows carry the warnings when sound is off.
- **Beat your own record.** Each new row reached safely scores one point. Retry gives you a fresh course and keeps your best.

# How It Works

1. Start on grass and watch the lanes ahead. Your first valid gesture moves the fox.
2. Hop into the side of a car or truck and the fox stumbles back without scoring. A bumper hit or any train hit ends the run, even in midair.
3. Land on a bank to wait, a log to ride the current or a stone to stay put. A hop over water is safe until landing.
4. Tap pause or press Back during a run. Resume gives you three seconds to read the frozen scene.
5. On a loss, check the cause and final score. Tap **Retry** to start again.

# How it Really Works

1. The course changes each run. The first two steps are clear, rivers begin after row 15 and the first train crosses just beyond row 30.
2. Your score tracks the farthest safe landing. You can retreat two rows without losing points. Revisiting a row earns nothing.
3. A new level begins every 15 points. The speed limit stops rising at level 6. Later levels vary the layout and timing.
4. The game works offline. It saves your best and sound preference in private app storage. Switching apps pauses play. If Android terminates the process, the next launch starts a new run.

# Prerequisites

- An ARM64 Android device or an x86_64 [Android emulator](https://developer.android.com/studio/run/emulator) with Android 8.0 or later and OpenGL ES 3.0 support.
- [Android SDK Platform Tools](https://developer.android.com/tools/releases/platform-tools) only if you install over USB or on an emulator.

# Installation

On an ARM64 phone, [download the APK](https://github.com/alexgorbatchev/road-crossing/releases/download/v1.0.2/road-crossing-arm64-v8a.apk), open it and tap **Install**. If Android asks, allow your browser or file manager to install the app.

For USB installation, enable USB debugging and set `SERIAL` to the device ID shown by `adb devices`. From the download directory, run

```sh
adb -s "$SERIAL" install -r road-crossing-arm64-v8a.apk
```

For an emulator, [download the x86_64 APK](https://github.com/alexgorbatchev/road-crossing/releases/download/v1.0.2/road-crossing-x86_64.apk) and use the emulator's serial number.

```sh
adb -s "$SERIAL" install -r road-crossing-x86_64.apk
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
