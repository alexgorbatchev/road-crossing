# Road Crossing

Road Crossing began as a hackweek challenge at an SF AI meetup.

Build for portrait Android with Rust and GPUI Mobile. Keep play single-player, with sound, a current score and a personal best that survives a restart.

Increase both the version and `package.metadata.android.version-code` in `Cargo.toml` for every release. Sign the APKs with the release key, then attach them and the `update.json` written by `just manifest` to the GitHub release. Without that file on the latest release, installed copies cannot see any update.

Run `just check` and `just build` before publishing changes. Use `just build x86_64` for the emulator.

For UI changes, capture the affected states before and after with `just capture SERIAL STATE`. Check launch, first move, road, river, rail, score change, pause, loss, retry and restored best as they become available. Keep recordings and screenshots local.

Codes such as `M01` refer to entries in `glossary/site/entries.js`; `glossary/captures.mjs` names their source. In the same commit as an interface change, run `just glossary CODE...` for the changed parts, look at the new pictures and correct the text. Give a new part an entry and a capture. For a removed part, delete its entry, capture and media, and add its code to `retired`. Never renumber or reuse a code.
