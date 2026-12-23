# Road Crossing gameplay

Cross a changing course alone, as a team or in a race on one Android device. The [motion and timing report](docs/measurements.md) and [frame data](docs/frame-measurements.csv) document observations separately. The [build and playtest guide](docs/playtest.md) explains how to check the chosen controls, hitboxes, level progression and sounds.

## The objective

Get as far as possible in one continuous run. Each new row you reach safely earns one point. You have one life. There is no finish line, countdown between stages or score multiplier.

Start on a grassy bank. Watch the lanes ahead, find a gap and tap to hop. Sometimes the best move is sideways to line up with a log, or backward to wait for a train. The camera follows your progress, so you can return to the start without losing points.

## Start and controls

The game opens in solo play. Phones use portrait orientation. A large, nearly square inner screen works in either orientation. The starting view shows the course, a fox, a score of zero, the saved best and a short prompt to tap or swipe. Traffic and water move while you watch. The character is safe until the first move. The first valid move both starts the run and moves the character.

The whole game surface acts as an invisible controller. A tap near the bottom corner does the same thing as a tap over the character or score. Players can swipe anywhere on the playfield and keep their thumbs clear of approaching hazards. Show no joystick or direction buttons. Only the pause button and the optional **2 Players**, **Nine Lives** and **Update** buttons intercept touches on the starting field. Keep the pause target at least 48 × 48 dp and clear of the score, cutout and system bars. Android retains its system gestures. Put the sound toggle in the pause menu.

| Gesture | Result |
| --- | --- |
| Tap anywhere on the playfield | Hop one row forward. |
| Swipe up or down | Hop one row forward or backward. |
| Swipe left or right | Hop one column along the current row. |
| Hold still | Wait indefinitely on safe ground. On a log, travel with it. |
| Tap pause during play | Freeze the run and open the pause menu. |

Directions follow the grid. Up means toward the far bank even though the lanes slope across the display. The character faces the last accepted direction. There are no diagonal moves, double jumps or automatic repeated hops.

- In solo play, track the first finger only. Ignore additional fingers until all fingers lift. Cancellation discards any uncommitted gesture. A move already launched completes normally.
- A release within 250 ms counts as a tap if the finger stayed less than 24 dp from its starting point. A longer stationary press does nothing.
- Reaching 24 dp of straight-line displacement commits one swipe immediately. Use the axis with the larger absolute displacement, favoring vertical movement on a tie. Lifting that finger cannot also trigger a tap.
- A touch belongs to the surface where it starts. Dragging across pause during a swipe cannot open the menu. On pause, resume, loss or retry, discard unfinished gestures and wait for all fingers to lift before accepting new input.
- Use a 200 ms hop followed by 67 ms of recovery on the landing tile. The fastest repeat interval is 267 ms, close to the observed eight-frame bursts. Ignore moves committed in the first 167 ms after takeoff. During the remaining 100 ms, queue the first direction and discard later inputs. At 267 ms validate the queued move from the current position and launch it if legal. A log carries its rider during recovery. Vehicle contact and drift still apply. Clear the queue on pause, loss or restart.

## Leaving the game

Ignore Android Back on every screen. Its swipe from the side edges is too easy to trigger while hopping. Every menu needs its own way back. **Exit** in the solo pause menu goes to the home screen and leaves the run paused. Android's Home gesture does the same from anywhere.

Ask Android to pass on swipes that start at the side edges in the 200 dp under the player's thumbs, so they move the character. Elsewhere on the edge Android takes the swipe, and nothing happens.

## Updates

The game looks for a new version only when the player asks. The last control in the solo pause menu shows the installed version and checks for a newer one. It reports its progress in place: checking, up to date, failed, or the new version next to the installed one. Drop an up-to-date or failed answer when the menu closes.

Keep offering a version that was found until it is installed or replaced. Besides the pause menu, show **Update** on the solo starting field. Never show it during a run, on a result card or in a two-player mode.

Either button opens a card with both versions and the release notes. Freeze the game while the card is open. An update runs only while its card is open. If a run is paused behind the card, say that updating ends it. **Not Now** and **Cancel** stop the update and return to the pause menu or the field. Nothing can stop it once Android is installing. Before asking Android for permission, explain why. Name the cause of a failure and offer to try again.

## Two players

Offer **2 Players** on the starting bank before the first move when the shorter side of the window is at least 600 dp and the longer side is at most 4/3 of it. This gives each player at least 300 dp across and room to see approaching traffic. Use the available window size so the option also works on similar foldables and tablets.

Let players choose **Co-op**, **Race** or **Solo**. Each player taps their half to get ready. Freeze the course for a shared three-second countdown and ignore early moves. Each half tracks its first finger until it lifts, even if it travels across the middle. Keep movement buffers and collisions independent.

### Co-op

The left half controls the fox, starting in column 3. The right half controls the rabbit in column 5. Both see the same world and can swap places, share a stone or ride the same moving log. Ease the shared camera through half a row per forward hop per player. Keep both characters visible on the widest supported screen. Show a translucent silhouette when a passing van or train hides a player on the row behind it.

Award one team point for each row both players have reached safely at least once. For example, a fox at a best of 8 and a rabbit at a best of 6 have a team score of 6. Show the team level when the second player reaches a multiple of 15. Neither player loses points by retreating.

Before a player leaves grass, check that both players could reach the banks at either end of their crossings without getting more than six rows apart. If moving farther apart would break that limit, give a bump and show **Wait for Fox** or **Wait for Rabbit** for one second. Always let a player in traffic or on water move to safety.

One shared life ends on the first fatal contact unless [bloody mode](#bloody-co-op) is on. Freeze the other player in place, let the impact finish and show the team score. **Try Again** returns both players to the ready screen on a fresh course.

### Race

Player 1 takes the mint left board. Player 2 takes the gold right board. Use the same course and starting time with independent cameras. Each fox gets one life. The highest safe landing wins. If the leader goes out, show the trailing player the score needed to win. Finish as soon as the survivor leads or both players are out. Let any impact animation finish before showing the verdict. Equal final scores are a draw. **Rematch** returns both players to the ready screen on a new course.

### Shared controls and sound

Pause, a change of window size or loss of focus pauses a live game for both players. Unfold and tap **Resume** for a fresh countdown. **Exit to Solo** asks before abandoning a live game. **Solo** restores the original starting bank. Neither two-player mode changes the saved solo best.

The sound setting applies to both players and survives relaunch. Center the countdown and start tones. Pan movement, impacts and warnings toward the corresponding player while keeping a quieter signal on the other speaker. Pitch the rabbit’s hop a fifth above the fox’s so both are distinct even on a single speaker.

## Space and movement

The playable strip is nine tiles wide. Column centers run from 0 to 8. The outside edges are at −0.5 and 8.5. Row 0 is the starting bank. In Solo and Race the fox starts in column 4. Higher row numbers are farther forward. One tile is the unit for all world distances.

A hop follows a low arc, rising half a tile at its midpoint. Its ground position moves linearly. The arc communicates the move and gives no protection from vehicles. A shadow marks the ground position. Trees, rocks, the side edges and the rear limit block moves before takeoff. A blocked move gives a short bump and leaves the character in place. It never spends a point or starts the run.

In Solo and Race, ease the camera toward a new safe landing over 350 ms. A single step back leaves the view in place. Keep scrolling on longer retreats with the fox one row below the camera target. Start each adjustment from the current view, even during a previous adjustment. Keep the target roughly one third of the way up from the bottom, with at least seven rows visible ahead. Show the full playable width. Allow retreat all the way to row 0. Scenery outside the strip is decorative.

## Reading each lane

| Terrain | What to watch | Rule |
| --- | --- | --- |
| Grass or median | Trees, rocks and the next lane | Open tiles are safe. Solid scenery occupies one tile and blocks entry from any side. |
| Road | Vehicle direction, length and gaps | Jumping into the side of a car or truck sends the fox stumbling back. A bumper hit ends the run. |
| River | Log ends, current and the next landing | Land on a log or a fixed stepping stone. Landing in open water or drifting beyond a side edge ends the run. |
| Railway | Signal light, bell and train direction | Cross while clear. A warning signals an approaching train. Only contact with the train ends the run. |

### Roads

Each road row carries one direction of traffic. Cars are 1.4 tiles long, trucks 2.6. Both are 0.8 tiles deep. Vehicles enter from beyond the visible edge and leave completely before recycling. They never reverse, overtake or appear inside the playable strip.

Use a square player footprint 0.5 tiles on each side, centered on the ground position. Check the moving footprint against the entire vehicle body throughout each simulation step. Positive overlap on both axes is a hit. Touching edges alone is safe. Ignore shadows, lights, exhaust and overhanging decorations. Test the path between positions so a fast vehicle cannot skip through the player during a slow frame.

Use the first contact to decide what happens. If the fox hops forward or backward into a side panel, the footprints already overlap along the road when the fox reaches the side. Play a short bump and reverse the hop back to the exact takeoff position. Keep the 200 ms arc, 67 ms recovery and normal input window. The fox earns no point. Check traffic throughout the return and check support again at landing, since a log can drift away.

If a bumper reaches the fox first or the two meet at a corner at the same instant, end the run. A simultaneous hit in the takeoff lane also ends the run.

For a lane moving at speed `v` in tiles per second, use a minimum bumper gap of `max(2.4, 0.5 + 0.7 × v)` tiles. Add a seeded random distance from 0 to 1.5 tiles to each gap. The time between successive front bumpers passing a fixed point equals the leading vehicle's length plus the gap, divided by speed.

At the speed cap of five tiles per second, the minimum gap is four tiles. Subtract the player's half-tile width and the clear opening lasts 700 ms. Two consecutive forward hops overlap the lane for 130 ms on entry, 67 ms during recovery and 130 ms on exit. This leaves 373 ms to time the first hop across an isolated road. Adjacent lanes still need a separate route check.

### Rivers

Logs are two to four tiles long and move with the row's current. Leave one to two tiles of water between successive logs. Adjacent rows can flow in opposite directions. Fixed stepping stones occupy one tile. Keep fixed and moving supports in separate rows so logs cannot pass through stones.

At touchdown, use the center of the player's feet and the support's position at that instant. The center must fall inside the support, at least 0.1 tile from both ends. The exact margin counts as safe. Water beneath an airborne hop is harmless.

On a safe landing, dip just the log or stone under the fox, rebound once and settle. A log takes 252 ms and a stone gives a smaller, firmer bounce over 190 ms. Keep the paws on the moving surface until takeoff. A queued hop can leave during the dip. The support finishes rebounding independently, with no change to jump timing, drift or the landing margin.

A sideways hop along a river can land back on the same support or on a different one. A rider keeps the same offset on a log. If the log moves 0.4 tile right, the rider moves 0.4 tile right. Crossing the outside edge with the rider's center is fatal even when part of the log remains visible. Show an outward arrow and play a warning when the rider is within one tile of the edge and drifting toward it.

Take off from the actual carried position. Once airborne, the character stops inheriting the current. A sideways hop travels exactly one tile, preserving the fractional offset on water. Reject a target outside the strip. On grass, road or track the target must be a valid column center. A forward or backward hop aims for the nearest column center, with ties going to the lower playable column. Check the destination support again at landing. A log visible at takeoff may already have moved away.

### Railways

A striped signal stands beside each track outside the playable columns. The light flashes red, the rails glow, a directional arrow appears and a bell sounds 1.5 seconds before the train's nose reaches the strip. The train is 12 tiles long, 0.9 tile deep and travels at 12 tiles per second. Check continuous overlap as on a road. Any train hit ends the run, including a hop into the side.

The red glow on the rails fades 250 ms before entry. Keep the signal and arrow visible until the tail clears the strip, 1.75 seconds after entry. Allow at least three seconds of clear track before the next warning on that row. A train can approach from either side, with the arrow matching the next approach.

## Course and difficulty

Each level spans 15 rows. Start at level 1. Landing safely on row 15 starts level 2, row 30 starts level 3, and so on. Display the level beside the score. The level equals one plus the score divided by 15, rounded down. Crossing a boundary gives a short level indicator while play continues. Retreating never lowers the level or triggers another announcement.

Rows 0–2 are open grass. Make every subsequent multiple of 15 a safe bank. End each hazard group before that bank. Assign speeds by row when generating lanes, including lanes visible ahead. Crossing a boundary never accelerates a vehicle already on screen.

| Level | Rows | Course | Road speeds in tiles/s, slow / normal / fast | Log speed in tiles/s |
| --- | --- | --- | --- | --- |
| 1 | 0–14 | One or two roads between banks | 1.5 / 2 / 2.5 | — |
| 2 | 15–29 | Add rivers of one or two rows and fixed stones | 2 / 2.5 / 3 | 0.6–1.0 |
| 3 | 30–44 | Introduce trains and groups of up to three hazards | 2.5 / 3 / 3.5 | 0.8–1.2 |
| 4 | 45–59 | Mix roads and rivers around tracks | 3 / 3.5 / 4 | 1.0–1.4 |
| 5 | 60–74 | Allow up to four hazards between banks | 3.5 / 4 / 4.5 | 1.2–1.6 |
| 6 onward | 75 onward | Vary the sequence and direction at capped speeds | 4 / 4.5 / 5 | 1.4–1.8 |

Choose one of the three speeds for each road with equal probability. Each speed increases by 0.5 tile/s per level through level 6. Some lanes are deliberately slower than their neighbors. At normal speed, the front bumper takes 4.5 seconds to cross the nine-tile strip at level 1 and 2 seconds at level 6. Train warnings keep the same lead time at every level.

Start each attempt with a fresh seed. The same seed and timed inputs, including time spent watching before the first move, should yield the same course, motion and result. Generate rows ahead of the camera and keep the timing of visible lanes stable.

Separate groups with at least one grassy rest row. Introduce logs on row 16 and stepping stones on row 17. Keep each river one or two rows wide. Leave at least four dry rows between rivers and allow at most three water rows in any 15 consecutive rows, including across level boundaries.

Give the first track a clear bank on both sides. At the speed cap, vary direction, spacing, vehicle mix and the timing of adjacent lanes.

Check each group in both directions. A player must be able to reach the opposite rest row from every accessible approach tile, with sideways movement and waiting allowed. Include blockers, moving supports, the hop duration and train warnings in the check. Require a route within eight seconds from arrival with a window of at least 300 ms to begin the crossing. Reject impossible groups and substitute an open bank if generation runs out of candidates. Never require a blind jump into a lane outside the camera.

## Solo score, loss and retry

The score equals the greatest row number reached **alive at touchdown**. Moving sideways, riding a log, waiting, retreating and revisiting a row give no points. For example, landing on rows 1, 2, 1, 2 and 3 produces scores of 1, 2, 2, 2 and 3. If a truck hits the player on the way to row 4, the final score stays at 3.

Resolve movement and consequences in time order. When events coincide, check vehicle contact and drifting out of bounds first, then landing support, then score. A fatal landing never awards a point. A later collision during recovery keeps the point already earned and cancels any queued move.

Show the current score, level and personal best over the upper edge of the playfield. Award no bonus for speed, waiting or reaching a level boundary. Start with a best of zero on a fresh install. Whenever the score exceeds the saved best, update the display and persist the larger value locally. A tie preserves the record. Compare the final score with the best at the start of the run to decide whether to show **New best**. No account or network is required.

When a run ends, stop accepting moves, clear pending input and play one short effect at the impact point. By default, use a splash for water, a brief squash and scattered particles for traffic and a burst of dust for a train. Keep the surrounding traffic moving during the loss effect. Freeze the score and disable further collisions. After 500 ms, show the cause, final score, best and **Retry**. Require a fresh touch on Retry so the losing gesture cannot restart the game. Retry returns to the starting bank with a new course, zero score and the saved best intact.

### Optional bloody mode

Tap the solo **Paused** heading five consecutive times to switch modes. Use the normal tap thresholds. A different touch, cancelled gesture, swipe, long press, focus change or leaving the pause screen breaks the sequence. The fifth tap turns the heading red and labels it **Bloody mode**. Five more taps on that heading turn it off. The pause button stays red during play. Keep this choice across retries and restarts of a run. Both racers inherit the solo setting. Start each new app process with the mode off.

Keep movement, scoring and the sound setting unchanged. On a fatal hit, freeze player input and score as usual. Give the animation 1.2 seconds before showing the result so the debris has time to fall. A bumper scatters the courier and pack. A train sends bones and sparks along the track. Missing a landing triggers a single bite, while drifting off a log attracts a school of fish. Synchronize the sound and spray at 65, 20, 250 and 340 ms respectively. Require a fresh touch on every button of the result.

The mode also unlocks everything below. None of it appears in the normal game.

**Wounds.** Bouncing off the side of a moving vehicle costs a part. The first bump takes an ear, the second the tail and the third the pack. The part flies off, a bandage goes on and the paws leave red prints on dry ground. Wounds change only the drawing. A parked vehicle does no damage. Wounds heal on a new run.

**Memorials.** Remember the row, column and cause of the last 64 solo deaths. Record them in the normal game too. In bloody mode, draw a dried stain on that tile, a chalk outline on a road or track and a cross on the bank before it. A wreath floats where the river won. Crosses stand between columns and never block a move.

**The river.** Each solo drowning feeds the fish. Fins patrol every river, one per death up to five, and gather around a courier within two rows. After eight deaths, something with one eye keeps pace a tile behind the courier. It never changes the rules.

**Coroner's report.** Replace the solo result with the score, the cause and speed of impact, how far the pack flew, how many of seven parts were recovered and the state of the parcel. Offer **Killcam** after any death and **Drive it** after a vehicle or train.

**Killcam.** Replay the last two seconds at half speed with a closer camera and sound an octave down. Reproduce the recorded moves and the same impact exactly. A tap or losing focus returns to the report.

**Drive it.** Take the wheel of the vehicle that hit you for 30 seconds. Hold anywhere to accelerate and release to brake. Eight foxes cross back and forth. They judge the gap by the current speed, and three in four freeze in the headlights. A fast approach keeps some of them on the grass, so slowing down lures them out. Any contact with the moving vehicle is a hit. The remains stay on the road until the shift ends, and the next fox runs in from below the screen. No fox appears or disappears in view. Show one fixed line of instructions until the first release of the pedal, then hide it, repeat shifts included. Count the hits and save the highest total.

Aim for about 9 hits a shift from a careful driver with a reaction time of 250 ms, and about 5 from one who never lifts.

#### Nine Lives

Before the first hop, tap **Nine Lives** under the score to turn it on. Nine foxes take turns on one course. Each starts at row 0 while the clock keeps running, so traffic never resets. Reach the bank at row 45 with as few foxes as possible. Save the lowest count separately from the solo best. Nine Lives adds no memorials.

The dead stay where they fell and help the next fox.

- A body on a road stops the traffic behind it. Vehicles ease into a queue with gaps of 1.6 tiles, so there is always room to pass between them. The vehicle that caused the crash and those ahead drive on. Only the first body in a lane holds up traffic. Trains never stop.
- A body in a river snags at the nearest column and holds still. Land on it as you would on a stepping stone.

**Retry** draws a new course and stays in Nine Lives. Tap the switch again to leave it.

#### Bloody Co-op

Turn the mode on in Solo, then choose **Co-op**. Landing on your partner's tile shoves them one tile onward in the direction of the hop, even into traffic. A tree, a rock or the edge of the course blocks the shove.

The first death no longer ends the run. The body stays where it fell. Land on it to pick it up. Hops take twice as long with a body in tow. Reach a bank level with that row or farther on and your partner gets up again. The run ends when both players are down.

## Pause, interruptions and sound

Pause freezes the hop, recovery, camera, traffic, log drift, signals and all gameplay timers. **Resume** returns directly to the safe start if the player has yet to move. In a live run it continues from the same instant after a three-second visual countdown. Ignore gameplay gestures during the countdown. **Restart** asks for confirmation before abandoning a live run.

Losing focus pauses play immediately. Returning to an interrupted run shows the pause menu. Returning after a loss keeps the result. A terminated process starts at the bank on the next launch. Preserve the personal best and sound setting across both cases. Never advance hazards by the time spent away.

Use original sounds. The recorded mix does not isolate individual effects. Start with sound on, respect the device media volume and remember the last mute choice.

| Trigger | Sound and timing | Visible cue |
| --- | --- | --- |
| Accepted move | One short rising note at takeoff. A queued move sounds only when launched. | Hop and shadow |
| Blocked move | Quiet low tap instead of a hop | Brief bump |
| Side of a car or truck | One low tap on contact, followed by the landing sound | Three gold marks as the fox recoils and lands back at takeoff |
| Safe landing | Wood knock on a log, light click on a stone, soft step on land | Landing compression, plus a dip and rebound on water |
| Traffic | Fade the nearest engine in within two rows and pan it across the lane | Moving vehicle |
| Drifting toward the edge | One warning tick on entering the outer tile. Rearm after leaving it. | Outward arrow |
| Train | Bell at warning onset and 0.5 s later. Rumble from entry through tail clearance. | Red rails, signal and arrow |
| First new best of the run | One short chime at the scoring landing | Best value highlights |
| Lost part or shove in bloody mode | A wet tear or a dull thud on contact | The part flies off or the partner slides one tile |
| Loss | One splash, thud or train impact immediately on loss | Hazard-specific effect and result |

Give loss and warnings priority over movement and engine sounds. Stop loops on pause or loss. Resume only sounds that still apply, without replaying past cues. Muting silences all game audio immediately.

## Playtest checks

- Tap near each corner and over the score. Confirm one forward hop everywhere except visible buttons. Start a swipe outside pause and drag through it. Confirm the menu stays closed.
- Submit a second move 150 ms after takeoff and then another at 180 ms. Only the latter should launch at 267 ms. Repeat with a pause at 220 ms and confirm the queued move is discarded.
- Reach row 15, retreat and return. Confirm level 2 appears once, the best stays at 15 on a fresh install and nearby vehicles maintain speed. Cross rows 75 and 90 to verify that the level advances from 6 to 7 while the speed cap stays fixed.
- Time a normal lane across the full strip in levels 1 and 6. Expect 4.5 and 2 seconds. Check a four-tile gap in the fastest lane and verify the 373 ms start window.
- Tap once, then hold. Confirm one move and no repeat. Swipe while landing and confirm at most one additional hop.
- Retreat from beyond row 32 to the starting bank. Check that earlier scenery, traffic, water and train warnings return and the score stays put. Try to move behind row 0, enter a tree or move beyond the left edge. Each blocked move leaves the score and position unchanged.
- Hop into the side of a passing car, then repeat moving backward into a truck. Confirm the fox stumbles back, the score stays put and the next move works on the usual beat.
- Cross a lane as a truck passes between rendered frames. A bumper hit during the hop must end the run even if both endpoints are clear.
- Land exactly 0.1 tile inside a log, ride it and jump against the current. Repeat just outside the margin and confirm a splash.
- Pause halfway through a train warning, wait longer than the warning and resume. The remaining warning time must survive the countdown.
- Set a best, lose, retry, tie the record and relaunch. Confirm the best persists and the tie produces no new-record cue.
- Mute the game and complete a crossing using visual cues alone. Relaunch and verify that sound stays off.
