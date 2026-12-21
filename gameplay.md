# Road Crossing gameplay

**Design proposal for the single-player Android game.** The current build opens an empty window. This document describes the intended play experience and gives developers and testers a common set of rules. All timing, distance and difficulty values are starting points for playtesting.

## The objective

Get as far as possible in one continuous run. Each new row you reach safely earns one point. You have one life. There is no finish line, countdown between stages or score multiplier.

Start on a grassy bank. Watch the lanes ahead, find a gap and tap to hop. Sometimes the best move is sideways to line up with a log, or backward to wait for a train. The camera follows your progress, so you can give up a little ground without losing points.

## Start and controls

Open the game in portrait orientation. The starting view shows the course, a single player character, a score of zero, the saved best and a short prompt to tap or swipe. Traffic and water move while you watch. The character is safe until the first move. The first valid gesture both starts the run and moves the character.

| Gesture | Result |
| --- | --- |
| Tap anywhere on the playfield | Hop one row forward. |
| Swipe up or down | Hop one row forward or backward. |
| Swipe left or right | Hop one column along the current row. |
| Hold still | Wait indefinitely on safe ground. On a log, travel with it. |
| Tap pause or press Android Back during play | Freeze the run and open the pause menu. |

Directions follow the grid. Up means toward the far bank even though the lanes slope across the display. The character faces the last accepted direction. There are no diagonal moves, double jumps or automatic repeated hops.

- Track the first finger only. Ignore additional fingers until all fingers lift. A cancelled touch does nothing.
- A release within 250 ms with less than 24 dp of travel counts as a tap. A longer stationary press does nothing.
- Crossing 24 dp commits one swipe immediately. Use the larger displacement from the starting point, favoring vertical movement on a tie. Lifting that finger cannot also trigger a tap.
- A touch that starts on a menu or sound control belongs to that control. Closing an overlay never moves the character.
- Each hop takes 160 ms. Accept one queued direction during the last 80 ms. Keep the first one, discard later inputs and validate the queued move from the actual landing position. Clear the queue on pause, loss or restart.

## Space and movement

The playable strip is nine tiles wide. Column centers run from 0 to 8. The outside edges are at −0.5 and 8.5. Row 0 is the starting bank, with the character centered in column 4. Higher row numbers are farther forward. One tile is the unit for all world distances.

A hop follows a low arc, rising half a tile at its midpoint. Its ground position moves linearly. The arc communicates the move and gives no protection from vehicles. A shadow marks the ground position. Trees, rocks, the side edges and the rear limit block moves before takeoff. A blocked move gives a short bump and leaves the character in place. It never spends a point or starts the run.

After a safe landing, ease the camera toward the highest row reached over 200 ms. Keep that row roughly one third of the way up from the bottom, with at least seven rows visible ahead. Show the full playable width. The camera never scrolls backward. The lowest reachable row is the higher of row 0 and the highest safe row minus two. Scenery outside the strip is decorative.

## Reading each lane

| Terrain | What to watch | Rule |
| --- | --- | --- |
| Grass or median | Trees, rocks and the next lane | Open tiles are safe. Solid scenery occupies one tile and blocks entry from any side. |
| Road | Vehicle direction, length and gaps | Cars and trucks travel at a constant speed within a lane. Contact ends the run, including contact during a hop. |
| River | Log ends, current and the next landing | Land on a log or a fixed stepping stone. Landing in open water or drifting beyond a side edge ends the run. |
| Railway | Signal light, bell and train direction | Cross while clear. A warning signals an approaching train. Only contact with the train ends the run. |

### Roads

Each road row carries one direction of traffic. Cars are 1.4 tiles long, trucks 2.6. Both are 0.8 tiles deep. Leave at least 2.4 tiles between the back of one vehicle and the front of the next. Vehicles enter from beyond the visible edge and leave completely before recycling. They never reverse, overtake or appear inside the playable strip.

Use a square player footprint 0.5 tiles on each side, centered on the ground position. Check the moving footprint against the entire vehicle body throughout each simulation step. Positive overlap on both axes is a hit. Touching edges alone is safe. Ignore shadows, lights, exhaust and overhanging decorations. Test the path between positions so a fast vehicle cannot skip through the player during a slow frame.

### Rivers

Logs are two to four tiles long and move with the row's current. Adjacent rows can flow in opposite directions. Fixed stepping stones occupy one tile. Keep fixed and moving supports in separate rows so logs cannot pass through stones.

At touchdown, use the center of the player's feet and the support's position at that instant. The center must fall inside the support, at least 0.1 tile from both ends. The exact margin counts as safe. Water beneath an airborne hop is harmless.

A sideways hop along a river can land back on the same support or on a different one. A rider keeps the same offset on a log. If the log moves 0.4 tile right, the rider moves 0.4 tile right. Crossing the outside edge with the rider's center is fatal even when part of the log remains visible. Show an outward arrow and play a warning when the rider is within one tile of the edge and drifting toward it.

Take off from the actual carried position. Once airborne, the character stops inheriting the current. A sideways hop travels exactly one tile, preserving the fractional offset on water. Reject a target outside the strip. On grass, road or track the target must be a valid column center. A forward or backward hop aims for the nearest column center, with ties going to the lower playable column. Check the destination support again at landing. A log visible at takeoff may already have moved away.

### Railways

A striped signal stands beside each track outside the playable columns. The light flashes red, a directional arrow appears and a bell sounds 1.5 seconds before the train's nose reaches the strip. The train is 12 tiles long, 0.9 tile deep and travels at 12 tiles per second. Apply the same moving contact rule as road traffic. The signal stays lit until the tail clears the strip. Allow at least three seconds of clear track before the next warning. A train can approach from either side, with the arrow matching the next approach.

## Course and difficulty

Start each attempt with a fresh seed. The same seed and timed inputs should yield the same course, motion and result. Generate rows ahead of the camera and keep the timing of visible lanes stable. Never speed up a vehicle already on screen because the score changed.

| Rows | Course | Road speed in tiles/s | Log speed in tiles/s |
| --- | --- | --- | --- |
| 0–2 | Open grass for learning the controls | — | — |
| 3–14 | One or two roads at a time with grass between groups | 1.5–2.5 | — |
| 15–29 | Add rivers of one or two rows and fixed stones | 2–3.5 | 0.6–1.0 |
| 30–59 | Add trains and groups of up to three hazardous rows | 2.5–4.5 | 0.8–1.4 |
| 60 onward | Mix all terrain in groups of up to four hazardous rows | 3–5 | 1–1.8 |

Separate groups with at least one grassy rest row. Give the first track a clear bank on both sides. Cap difficulty at the final band. Variety comes from direction, spacing, vehicle mix and the relative timing of adjacent lanes.

For each group, check that a player can reach the next rest row from every accessible approach tile, with sideways movement and waiting allowed. Include blockers, moving supports, the hop duration and train warnings in the check. Require a route within eight seconds from arrival with a window of at least 300 ms to begin the crossing. Reject impossible groups and substitute an open bank if generation runs out of candidates. Never require a blind jump into a lane outside the camera.

## Score, loss and retry

The score equals the greatest row number reached **alive at touchdown**. Moving sideways, riding a log, waiting, retreating and revisiting a row give no points. For example, landing on rows 1, 2, 1, 2 and 3 produces scores of 1, 2, 2, 2 and 3. If a truck hits the player on the way to row 4, the final score stays at 3.

Resolve movement and consequences in time order. At the same instant, resolve vehicle contact and drifting out of bounds first, then landing support, then score, then queued input. A fatal landing never awards a point. A later collision on a previously safe row keeps the point already earned.

Show the current score and personal best above the playfield. Start with a best of zero on a fresh install. Whenever the score exceeds the saved best, update the display and persist the larger value locally. A tie preserves the record. Compare the final score with the best at the start of the run to decide whether to show **New best**. No account or network is required.

On loss, stop accepting moves, clear pending input and play one short effect at the impact point. Use a splash for water, a tumble for traffic and a burst of dust for a train. After 500 ms, show the cause, final score, best and **Retry**. Require a fresh touch on Retry so the losing gesture cannot restart the game. Retry returns to the starting bank with a new course, zero score and the saved best intact.

## Pause, interruptions and sound

Pause freezes the hop, camera, traffic, log drift, signals and all gameplay timers. **Resume** continues from the same instant after a three-second visual countdown. **Restart** asks for confirmation before abandoning a live run. Back from the pause menu returns to the countdown. Back from the starting or results screen leaves the game.

Losing focus pauses play immediately. Returning to a live process shows the pause menu. A terminated process starts at the bank on the next launch. Preserve the personal best and sound setting across both cases. Never advance hazards by the time spent away.

Use a short hop sound at takeoff, a wood tap on log landings, passing engine sounds near roads, a bell before trains and a distinct loss sound for each hazard. Play a brief chime the first time a run beats the previous best. Give warnings priority over routine movement sounds. Stop loops on pause or loss. Resume only sounds that still apply, without replaying past cues. The sound control silences all game audio immediately. Every warning also has a visible cue.

## Playtest checks

- Tap once, then hold. Confirm one move and no repeat. Swipe while landing and confirm at most one additional hop.
- Try to enter a tree, move beyond the left edge and retreat three rows. Confirm each forbidden move leaves the score and position unchanged.
- Cross a lane as a truck passes between rendered frames. A hit during the hop must count even if both endpoints are clear.
- Land exactly 0.1 tile inside a log, ride it and jump against the current. Repeat just outside the margin and confirm a splash.
- Pause halfway through a train warning, wait longer than the warning and resume. The remaining warning time must survive the countdown.
- Set a best, lose, retry, tie the record and relaunch. Confirm the best persists and the tie produces no new-record cue.
- Mute the game and complete a crossing using visual cues alone. Relaunch and verify that sound stays off.
