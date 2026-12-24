// How to photograph each entry of site/entries.js. `node refresh.mjs --help` lists the commands.
// Scenes are in examples/glossary/scenes.rs. Boxes are in dp of the screen that a scene shows:
// 360×780 for a phone, where a dp is one unit of the drawing grid, or 820×792 for an unfolded one.
const box = (x, y, width, height) => ({ x, y, width, height });
const shot = (scene, source, target, more) => ({ scene: `game/${scene}`, source, target, ...more });
/** A part among others, outlined. */
const part = (scene, source, target, more) => shot(scene, source, target, { spotlight: true, ...more });

// The version of the game is compiled in and shows on these. A release alone doesn't outdate them.
const versioned = { tolerance: 0.002 };

const art = (file, line) => `src/art/${file}.rs#${line}`;
const hud = (line) => art("hud", line);
const duo = (line) => art("hud/duo", line);
const report = (line) => art("hud/report", line);
const card = box(37, 277, 286, 279);
const tallCard = box(37, 218, 286, 338);
const wideCard = box(136, 184, 548, 528);
const wideBadge = box(25, 48, 188, 100);
const pause = box(300, 48, 48, 52);

export default {
  root: new URL("..", import.meta.url),
  scenes: { game: ["just", "scenes"] },
  scale: 3,
  fps: 40,
  quality: 90,

  // Lettering, solid shapes, the palette and the camera.
  shared: ["src/art/typeface.rs", "src/art/model.rs", "src/art/mod.rs"],

  screens: {
    Start: { scene: "game/start", quality: 90 },
    Road: { scene: "game/road", quality: 90 },
    River: { scene: "game/river", quality: 90 },
    "Railway, clear": { scene: "game/rails", quality: 90 },
    "Railway, warning": { scene: "game/warning", quality: 90 },
    "Pause menu": { scene: "game/pause", quality: 90 },
    "Update found": { scene: "game/update-found", quality: 90 },
    Result: { scene: "game/result-best", quality: 90 },
    "Unfolded start": { scene: "game/two-players", quality: 90 },
    "Co-op, getting ready": { scene: "game/coop-lobby", quality: 90 },
    "Co-op": { scene: "game/coop", quality: 90 },
    "Race, getting ready": { scene: "game/race-lobby", quality: 90 },
    "Race, one player out": { scene: "game/race-out", quality: 90 },
    "Bloody mode, start": { scene: "game/nine-switch", quality: 90 },
    "Bloody mode, wounded": { scene: "game/bandaged", quality: 90 },
    "Bloody mode, memorials": { scene: "game/graves", quality: 90 },
    "Bloody mode, fed river": { scene: "game/fins", quality: 90 },
    "Behind the wheel": { scene: "game/drive", quality: 90 },
  },

  captures: {
    S01: part("start", hud("fn score_panel("), box(11, 48, 117, 45)),
    S02: part("start", hud("fn numbers("), box(135, 48, 73, 45)),
    S03: part("new-best", [hud("fn numbers("), "src/game.rs#if self.role == Role::Solo && self.lives.is_none()"], box(135, 48, 73, 45)),
    S04: part("start", hud("fn pause_button("), pause),
    S05: part("start", hud("fn live("), box(104, 647, 152, 38)),
    S06: part("level-up", hud("fn live("), box(125, 107, 110, 34)),
    S07: shot("resume", hud("fn countdown("), box(146, 351, 68, 77)),
    S08: part("start", hud("fn system_bars("), box(0, 0, 360, 36)),

    W01: part("start", art("bank", "fn meadow("), box(66, 452, 170, 100)),
    W02: part("start", [art("bank", "fn plant("), art("world", "fn terrain(")], box(256, 520, 104, 180)),
    W03: part("start", [art("bank", "fn boulders("), art("bank", "fn plant(")], box(254, 420, 34, 34)),
    W04: part("road", art("world", "fn terrain("), box(0, 490, 200, 66)),
    W05: part("road", art("vehicles", "fn compact("), box(120, 378, 52, 44)),
    W06: part("road", art("vehicles", "fn van("), box(174, 428, 84, 60)),
    W07: part("river", art("river", "fn current("), box(0, 414, 360, 126)),
    W08: part("river", art("river", "fn timber("), box(22, 436, 80, 46)),
    W09: part("river", art("river", "fn stone("), box(52, 416, 188, 76)),
    W10: part("rails", [art("world", "fn sleepers("), art("world", "fn rails(")], box(197, 490, 58, 32)),
    W11: part("warning", [art("world", "fn post("), art("world", "fn signal(")], box(298, 452, 18, 46)),
    W12: part("warning", [art("world", "fn rails("), art("world", "fn signal(")], box(0, 396, 220, 110)),
    W13: part("river", art("world", "fn track_sign("), box(236, 116, 60, 34)),
    W14: {
      ...shot("train-passes", [art("vehicles", "fn express("), art("world", "fn rails(")], box(0, 385, 360, 130)),
      seconds: 4,
      poster: 0.5,
    },
    W15: part("drift", art("world", "fn direction_sign("), box(230, 463, 34, 32)),

    C01: part("start", art("courier", "fn draw_figure("), box(134, 470, 40, 50)),
    C02: {
      ...shot("hop", [art("courier", "fn turn("), "src/game.rs#pub fn height("], box(60, 420, 180, 130)),
      seconds: 3,
      poster: 0.18,
    },
    C03: {
      ...shot("bump", "src/game.rs#pub(crate) fn command_with(", box(0, 410, 120, 110)),
      seconds: 2,
      poster: 0.52,
    },
    C04: {
      ...shot("stumble", [art("courier", "fn courier("), "src/game.rs#fn vehicle_contact("], box(80, 420, 140, 120)),
      seconds: 1.4,
      poster: 0.4,
    },
    C05: {
      ...shot("dip", [art("river", "fn lift("), art("river", "fn raft(")], box(90, 420, 150, 110)),
      seconds: 1.4,
      poster: 0.48,
    },
    C06: {
      ...shot("scroll", "src/game.rs#pub fn camera(", box(0, 220, 360, 348)),
      padding: 0,
      seconds: 1.8,
      poster: 0.3,
    },
    C07: {
      ...shot("splash", art("courier", "fn impact("), box(80, 400, 150, 130)),
      seconds: 1.075,
      poster: 0.72,
    },
    C08: {
      ...shot("hit", art("courier", "fn impact("), box(75, 425, 150, 120)),
      seconds: 1.075,
      poster: 0.62,
    },

    M01: shot("pause", [hud("fn pause_menu("), hud("fn tall_card(")], tallCard, { ...versioned, padding: 4 }),
    M02: part("pause", hud("fn tall_card("), box(37, 218, 286, 65), versioned),
    M03: part("muted", [hud("fn pause_controls("), hud("fn symbol(")], box(55, 368, 250, 52), versioned),
    M04: part("pause", report("fn half_button("), box(55, 427, 250, 52), versioned),
    M05: shot("restart", hud('Mode::Confirm => "Restart?"'), card),
    M06: shot("result", hud("fn hud("), card),
    M07: part("result-best", hud("fn hud("), box(128, 432, 104, 29)),

    U01: part("pause", [duo("fn double_button("), "src/update.rs#pub fn entry("], box(55, 486, 250, 52), versioned),
    U02: part("current-version", "src/update.rs#pub fn entry(", box(55, 486, 250, 52), versioned),
    U03: part("update-found", "src/update.rs#pub fn entry(", box(55, 486, 250, 52), versioned),
    U04: part("update-start", art("hud/update", "fn update_button("), box(244, 104, 104, 45)),
    U05: shot("update-card", [art("hud/update", "fn update_card("), "src/update.rs#pub fn card("], box(37, 235, 286, 321), versioned),
    U06: shot("update-progress", art("hud/update", "fn update_card("), card),
    U07: shot("update-permission", "src/update.rs#pub fn card(", box(37, 266, 286, 290)),
    U08: shot("update-failed", "src/update.rs#pub fn card(", card),

    T01: part("two-players", hud("fn hud("), box(492, 48, 206, 100)),
    T02: shot("choose", [hud("fn hud("), duo("fn mode_button(")], wideCard),
    T03: part("coop-lobby", duo("fn team_lobby("), box(134, 556, 552, 60)),
    T04: part("coop-lobby", duo("fn team_lobby("), box(28, 624, 764, 90)),
    T05: part("race-lobby", duo("fn duo_hud("), box(64, 626, 282, 92)),
    T06: part("coop-lobby", duo("fn duo_hud("), box(715, 48, 92, 98)),
    T07: part("coop", duo("fn team_numbers("), wideBadge),
    T08: part("coop-wait", [duo("fn team_numbers("), "src/game.rs#fn can_cross("], wideBadge),
    T09: part("coop-countdown", duo("fn duo_hud("), box(510, 48, 286, 100)),
    T10: part("coop", [art("rabbit", "fn head("), art("rabbit", "fn tail(")], box(416, 434, 62, 92)),
    T11: part("coop-hidden", art("pool", "fn reveal_behind_traffic("), box(326, 402, 64, 84)),
    T12: part("race-lobby", duo("fn race_numbers("), box(12, 48, 98, 52)),
    T13: part("race-out", duo("fn duo_hud("), box(405, 0, 10, 792)),
    T14: part("race-out", duo("fn duo_hud("), box(97, 366, 216, 64)),
    T15: part("race-out", duo("fn duo_hud("), box(513, 669, 204, 49)),
    T16: shot("race-over", [duo("fn standings("), duo("fn duo_hud(")], box(60, 282, 700, 284)),
    T17: shot("coop-over", [duo("fn team_score("), duo("fn duo_hud(")], wideCard),
    T18: shot("folded", duo("fn duo_hud("), card),
    T19: shot("leave-race", duo("fn duo_hud("), box(59, 282, 292, 284)),

    B01: part("bloody-pause", hud("fn bloody_trim("), box(37, 218, 286, 80), versioned),
    B02: part("nine-switch", hud("fn pause_button("), pause),
    B03: part("nine-switch", report("fn nine_lives_switch("), box(11, 104, 126, 45)),
    B04: part("nine-switch", hud("fn numbers("), box(135, 48, 73, 45)),
    B05: part("nine-lives", [art("haunt", "fn bodies("), "src/course/jam.rs"], box(100, 382, 114, 82)),
    B06: shot("delivered", report("fn delivered("), card),
    B07: part("graves", art("haunt", "fn chalk("), box(112, 444, 18, 16)),
    B08: part("graves", art("haunt", "fn crosses("), box(247, 517, 5, 14)),
    B09: part("fins", art("haunt", "fn wreath("), box(127, 474, 14, 13)),
    B10: part("fins", art("haunt", "fn fin("), box(248, 475, 13, 13)),
    B11: part("eye", art("haunt", "fn leviathan("), box(102, 468, 28, 20)),
    B12: part("bandaged", [art("courier", "fn bandage("), art("haunt", "fn wound(")], box(82, 456, 32, 48)),
    B13: part("bandaged", art("haunt", "fn paw_prints("), box(74, 502, 86, 38)),
    B14: {
      ...shot("gore", ["src/art/blood.rs#fn spill(", "src/art/blood.rs#fn bloody_impact("], box(60, 400, 180, 160)),
      seconds: 1.7,
      poster: 0.6,
    },
    B15: shot("report", report("fn report("), box(37, 252, 286, 304)),
    B16: shot("killcam", report("fn killcam_hud("), box(0, 0, 360, 348), { padding: 0 }),
    B17: part("drive", report("fn hunt_hud("), box(11, 48, 197, 45)),
    B18: part("drive", report("fn pedal("), box(60, 671, 240, 38)),
    B19: shot("shift-over", report("fn hunt_hud("), card),
    B20: part("fallen-partner", [duo("fn team_numbers("), art("haunt", "fn pool(")], wideBadge),
    B21: part("dragging", [art("haunt", "fn resting_place("), "src/input/duo.rs#fn rescue("], box(392, 428, 90, 112)),
  },
};
