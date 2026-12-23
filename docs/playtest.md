# Building and playtesting Road Crossing

## Build on Linux

Use stable Rust with rustup, Clippy and rustfmt, Bash, just, jq, zip and a JDK. The performance checks also use awk, uv and Python 3.9 or newer. Install Android SDK Platform 34 or newer, Build Tools 35 or newer, Platform Tools and NDK 28. Set `ANDROID_HOME` if the SDK is outside `~/Android/Sdk`. Set `ANDROID_NDK_HOME` to select a specific NDK. The tested build used JDK 21, Platform 36, Build Tools 36.0.0 and NDK 28.2.13676358.

```sh
just setup
just check
just build
just build x86_64
```

The two builds produce optimized APKs in `dist/`. They use a local Android debug key. Keep it if you want to install updates over the same game and preserve its saved data.

Choose an isolated emulator or test phone from `adb devices`. Set `SERIAL` to its serial number. On an x86_64 emulator run

```sh
adb -s "$SERIAL" install -r dist/road-crossing-x86_64.apk
just run "$SERIAL"
just capture "$SERIAL" launch
```

Use `dist/road-crossing-arm64-v8a.apk` on ARM64. The capture recipe needs `agent-snip` and checks the foreground app. It saves native PNGs under `.state/screenshots/`. Keep captures, recordings and signing keys local.

## Reproduce a run

```sh
adb -s "$SERIAL" logcat -d -s gpui-android | grep 'Run seed=' | tail -1
```

The launch log gives the course seed and start time in Unix milliseconds. When reproducing a failure in a Rust test, use the same game revision, seed and initial best. Changes to course generation can give the same seed a different route. Advance the simulation by elapsed **foreground** milliseconds between gestures, including the time spent watching the start. Replay taps at release and swipes when they cross 24 dp. Use the pause and resume actions to preserve the countdown. A retry draws another seed from the previous one.

`just test` runs the host suite. Use `just test-affected <base-commit>` for local changes. For coverage, install cargo-llvm-cov and the llvm-tools-preview rustup component, then run `just coverage`. This checks the host library against 90% line and function thresholds. Android input delivery, lifecycle, GPUI presentation, file persistence and AAudio output need the device checks below.

## Check frame rate and memory

`just check` includes `just perf`. It runs the following checks without connecting to a device.

| Command | Measurement | Limits |
| --- | --- | --- |
| `just perf-frames` | Release simulation and software rendering at 720 × 1280 | At least 60 fps, 95th percentile ≤ 16.67 ms, mean allocations ≤ 1,280 KiB/frame |
| `just perf-frames` | Same run at 1080 × 2342 | At least 30 fps, 95th percentile ≤ 33.33 ms, mean allocations ≤ 3,072 KiB/frame |
| `just perf-memory` | Peak sampled resident memory of the 1080 × 2342 replay process | At most 48 MiB |
| `just perf` | Both checks and Android timestamp parser tests | Reject stale, incomplete, unordered and over-budget samples |

Each replay draws 272 frames over 34 seconds of game time. Inputs run at their exact simulation times between draws. The player crosses roads and rivers, reaches row 30, then steps into a train. A different outcome fails the run. The fixed 125 ms sampling step selects scenes independently of wall time. Host throughput excludes GPUI upload, Android presentation and audio. The memory check samples the looping executable every 50 ms for five seconds after a 200 ms warmup. It excludes the compiler and sampler.

Use `just perf-frames 3` to print three runs in order and the minimum, median and maximum at each resolution. Every run must meet the limits. The benchmark counts bytes requested from the Rust allocator, including the full requested size of each reallocation. It includes the first frame and divides the total by the number of draws. Only the benchmark installs this counter. Use `just perf-memory` for memory resident in the process.

To include the installed Android build, keep the game visible and animated on the selected device. The untouched starting scene works for a hands-off check. Run either command below.

```sh
just perf-android "$SERIAL"
PERF_SERIAL="$SERIAL" just check
```

The device check reads SurfaceFlinger presentation timestamps every 375 ms for eight samples. Android may keep the previous display's history after a fold. The check selects the game surface with the most recent completed presentation and samples that surface throughout. It counts each new presentation once, skips pending buffers and reports intervals above 1.5 refresh periods as late. It requires at least 30 displayed fps and at most 160 MiB of app proportional set size (PSS). This includes Android, the rendering backend and the app's share of shared pages. A paused game, a hidden window, a gap in presentation history or missing latency data makes the sample invalid. The command leaves the installed package, game state and device settings alone.

Compare changes on the same machine, device, resolution and graphics backend. Alternate the two builds and compare repeated runs. For motion, start the device check just before crossing a busy stretch and keep moving throughout the sample. Leave other builds and screen recording stopped while measuring.

## What to measure

The [recording measurements](measurements.md) calibrate the camera and cadence. The [gameplay rules](../gameplay.md) define world distances, timings and the full playtest checklist.

| Check | Target and reason |
| --- | --- |
| Projection | At 720 × 1280 a forward step from the center moves 24 px right and 44.616 px up before camera motion. A slope of 0.266 gives 51 px between rows at a fixed horizontal position. Use a fixed 53 px column spacing at every depth. Center the view on the horizontal midpoint of the strip 2.5 rows ahead so the corners of all nine columns fit from two rows behind to seven ahead. |
| Scrolling | Watch a near flower and a distant tree through two safe forward hops. At 1080 px wide both should move 72 px left and about 134 px down. Their separation and size should stay constant. After the camera settles, sidestep or retreat one row and check that the ground stays still. Keep swiping down. The view should follow smoothly with one row of slack so the next landing stays visible. |
| Tracks | Check both edges and the center as the track scrolls past, with and without the warning. Each wooden tie should line up with a train axle. The rails and ties meet at a right angle in the track plane. Drawing a right angle on the flat screen ignores the camera tilt. Project each tie as a solid with the same local axes and scale as the train. |
| Character | Use the center of the paws for support and a half-tile square for collisions. The ears, pack and tail extend beyond this footprint. Rotate the head ahead of the body and carry the tail through the turn. Check the silhouette at takeoff, 100 ms and 200 ms. |
| Movement | A 200 ms arc and 67 ms recovery preserve the eight-frame rhythm at 30 fps. Buffer just one move in the last 100 ms. The 350 ms camera ease continues from the current view when hops overlap it. |
| Traffic | Check the complete moving rectangles in relative coordinates, including during recovery. A four-tile bumper gap at five tiles/s leaves 700 ms after subtracting the player width. Two hops occupy the lane for 327 ms, leaving a 373 ms window. |
| Side contact | Jump into a passing door. At 70 ms the fox reaches the panel. Look for three gold marks and a backward lean, then a landing at the starting spot at 200 ms. Check the score and try a buffered move. Repeat with a bumper arriving during the return. Only the bumper should end the run. |
| Generation | The pattern repeats every 6.5 s. Check candidate launches every 25 ms and certify the entire following 300 ms interval. Include sideways steps and recovery. Every reachable starting tile and arrival time must admit a crossing within eight seconds. After 16 failed candidates the generator adds an open bank. |
| Rivers | Count both logs and stones. Check every span of 15 rows for at most three water rows, with at least four dry rows between separate rivers. This keeps roads prominent even when two levels meet. With seeds 0–255 over rows 15–149, the revised mix reduced water from 9,861 to 3,694 of 34,560 rows. |
| River edges | Watch one- and two-row rivers through a full wake cycle (900 ms). The current and wakes must leave both shoreline stripes unbroken. Miss a support, then ride a log out of play. Check both modes. Ripples stay on the river and spray passes behind logs, stones and trees on the near bank. Drops in the air can rise in front of the far bank. |
| Water landings | At the first river, wait on the log and then the stone. Relative to the waterline on a 1080 px wide screen, the log dips about 12 px and rebounds 4–5 px over 252 ms. The stone dips about 7 px and rebounds 3 px over 190 ms. Both settle before the fastest repeat landing at 267 ms. Check that the paws and contact shadow follow the surface, the waterline stays put and adjacent supports remain level. Pause during a dip, then try a buffered hop, a sideways landing and a miss. Only a safe landing starts a bounce. |
| Difficulty | The banks at rows 15 and 30 lead into the first logs and train track respectively. Check the level banner only once on retreat and return. Normal traffic crosses nine tiles in 4.5 s at level 1 and 2 s from level 6. Speeds cap at row 75. Row 90 advances to level 7 without accelerating existing traffic. |
| Signals | The first bell leads entry by 1.5 s. The second follows 500 ms later. The rails lose their glow 250 ms before entry. The light and direction stay on until the tail clears 1.75 s after entry. Warnings sound from two rows behind the camera target through seven ahead, including on the return trip. For a distant mast hidden by the score or screen edge, a light and arrow follow the slope of that track. Check that the arrow stays clear of adjacent tracks. |

## Inspect the Android build

On a phone with a camera cutout, compare a cold launch with a launch after changing display size. Scenery should reach the top edge in both views. Check that the score and pause button clear the cutout and system bars. Compare frame rate at the same size. A black strip above the game can indicate a smaller surface that requires extra composition.

On an isolated emulator, pause a run and change the simulated display cutout in Developer options. Restore the original cutout. The same run should stay visible and paused through both changes. Resume, complete a hop and check that the game still accepts input.

1. Capture the launch, first hop, a road, a log ride, a train warning and the next level. Check all corners, the score, a stationary hold, extra fingers, cancellation and a swipe across pause. Try the 150 ms and 180 ms follow-up taps in the gameplay checklist.
2. At native size check beveled edges and the contact points of paws, tires, tree trunks and stones. The darker verges mark the limits of play. Watch for shadows crossing a foreground roof, filling open water around a stone or separating from their objects during camera motion. Repeat at short and tall portrait aspect ratios.
3. Pause halfway through a train warning. Capture the same view twice several seconds apart, ignoring changes in Android's clock. Resume through 3, 2, 1. Check the remaining warning time and test leaving the app during a hop, a countdown and an impact.
4. Capture a splash, traffic impact and train impact. Check the result after 500 ms. Retry with a fresh touch. Tie a saved best, then start a new process and verify the record. Cancel and confirm a restart separately.
5. Play once muted, then relaunch. Check the sound setting, score and visible arrows. Restore sound and change Android's media volume. Record the device audio together with video for the timing checks.

### Updates

Installed copies read `update.json` from the latest GitHub release, so every release needs one. Sign both APKs with the release key first. Then describe exactly those files and attach the result to the release with them.

```sh
just manifest notes.md road-crossing-arm64-v8a.apk road-crossing-x86_64.apk
```

1. Install the previous release and set a best. After publishing, open the game, start a run and pause it. The game should not have looked for anything yet. Tap **Check for updates**. It should name both versions. Close the menu, finish the run and retry. Check for **Update** on the starting field.
   Repeat with the latest release installed and expect **Up to date**. Repeat without a network and expect **Check failed**. Resume and pause again. Both answers should be gone.
2. Open the card and tap **Update**. Leave the settings screen without allowing installs, then return and allow them. The update should continue by itself or from the button.
3. Cancel a download and start it again. Turn off the network during another and check for a clear message.
4. Let it finish. Open the game and check the version, best and sound setting.

### Two players on a foldable

1. Set a solo best and retry. Check the cover screen for the normal solo controls. Unfold before the first hop and tap **2 Players**. Check all three choices, return to Solo and reopen the menu.
   At 390 dpi, verify that 1920 × 2560 and 2560 × 1920 both allow play. Add one pixel to the longer side and check that play stays suspended until the window fits again.
2. Choose **Co-op**. Tap twice on the left. Only the fox should be ready. Ready the rabbit on the right and try swiping early. Check the three-second countdown, the zero score and clearance around the ears, labels and system controls.
3. Hop the fox ahead. The score should stay at zero until the rabbit lands. Swipe two fingers across the middle in opposite directions. Lift one while the other keeps moving. Each character should follow its original finger once. Swap places, retreat and check that returning to the same row earns nothing.
4. Let one player wait. Move the other to the limit and check the partner prompt on grass. Watch a van pass in front of a player. The hidden part of the character should show through the van while the shadow stays on the ground. Catch up, cross a road, share a log and land on separate stones. Make sure both players can move off hazards and that only occupied supports bounce. Lose during the other player’s hop. Check that the survivor holds still through the impact and **Try Again** resets both players.
5. Choose **Race**. Check the mint and gold labels, the divider and matching hazard positions. Move the two foxes independently, pause from both sides and lose while ahead. Match the displayed target with the surviving fox and check both verdicts. Repeat with a tie and a rematch.
6. In each mode, rotate, switch apps and fold during a hop in separate trials. Check the cover score, reopen and resume. Nothing should move until the new countdown ends. Cancel an exit, then confirm it. Verify the solo record and saved sound setting after relaunch.
7. Listen for centered countdown tones, separate left and right hops, a higher rabbit hop and audible warnings during overlapping sounds. Repeat muted. Run the device performance check with both players moving.

### Optional bloody mode

Pause before the first hop. Compare the unchanged view after four taps on the heading with the red heading after the fifth. Tap five more times to restore the original menu. Break a four-tap sequence with a swipe, a long press, a touch outside the heading and a focus change in separate trials. One more tap should have no effect.

Enable the mode and resume. Check the red pause button and the normal side bump. Capture a fatal bumper hit, a train, a missed landing and a log drifting out of play. Check the direction of travel, the two different river animations, the sound of each hit and the 1.2 s delay before Retry. Keep a finger down across the transition. Only a fresh tap should retry. Check a muted run, retry and restart, then close the app process and launch again. The original menu should return with the saved best and sound setting.

Check the additions that come with it.

1. Hop into the side of three moving vehicles. The fox loses an ear, the tail and the pack in that order and leaves red prints. Try a fourth. Start a new run and check that everything grew back.
2. Lose on a road. Check the report against the visible score and vehicle. Open **Killcam** and compare the last hop with the original. The impact should come from the same side at the same spot. Leave it with a tap, Back and Home in separate trials.
3. Tap **Drive it**. Hold and release across the whole screen and check that the foxes react. The instructions should hold still and leave for good after the first release. Follow one fox across the road and back, then hit one and check that the remains stay. Let the 30 seconds run out. Lose in water and check that only **Killcam** is offered.
4. Start again and look for the stain, chalk and cross at the place of the last death. Drown once and find a fin in the next river. Close the process, relaunch and enable the mode. Both should still be there. Turn the mode off and check that they disappear.
5. Tap **Nine Lives** before the first hop. Lose a fox on the road and check that the traffic behind the body stops while the next fox starts at row 0. Pass between two parked vehicles. Drown a fox and land on it with the next one. Lose all nine, then check the switch after **Retry**.
6. On an unfolded screen, turn the mode on before choosing **Co-op**. Land on your partner and check that they slide one tile. Shove them into traffic, drag the body to a bank and check that they get up. Lose both and check the result.

## Listen to the cues

Render 16.6 seconds of the production stereo mixer without a device. This example needs FFmpeg.

```sh
mkdir -p .state
cargo run --locked --release --example listen | \
  ffmpeg -f f32le -ar 48000 -ac 2 -i - .state/listen.wav
```

The sample starts with a bump. Listen for takeoff, the record chime, wood, stone and grass landings, passing traffic, water, the drift tick and the double bell. A train passes before the three default impacts. At 9.0 seconds the four optional effects begin in order of traffic, train, missed landing and drift. A torn ear, a wet landing, a shove and a revival follow from 14.2 seconds.

Compare the recording's first hop and warning onsets against the visible events using the audio and video timestamps. Check the quieter landing sounds under the engine and the bell over simultaneous hops. Inspect both channels for clipping. Pause and mute should leave silence, with no backlog of sounds after the countdown. The Android stream starts with two bursts of buffering and grows by one burst on an underrun. A one-burst test produced underruns on the emulator. Digital capture measures the mixed stream. Speaker latency and acoustic balance require a physical device.
