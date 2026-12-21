# Road Crossing

Road Crossing began as a hackweek challenge at an SF AI meetup.

Build for portrait Android with Rust and GPUI Mobile. Keep play single-player, with sound, a current score and a personal best that survives a restart.

Run `just check` and `just build` before publishing changes. Use `just build x86_64` for the emulator.

For UI changes, capture the affected states before and after with `just capture SERIAL STATE`. Check launch, first move, road, river, rail, score change, pause, loss, retry and restored best as they become available. Keep recordings and screenshots local.
