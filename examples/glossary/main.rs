//! Photograph the game for the interface glossary. Every scene is an ordinary
//! session driven by touches, drawn by the renderer the phone uses.
mod scenes;
use road_crossing::{
    art::Renderer,
    course::{Kind, STEP},
    game::{Cause, Direction, Game, Mode, Settings},
    input::{DuoMode, Event, Layout, Phase, Rect, Session, Touch},
    update::State,
};
use scenes::{SCENES, Scene};
use std::{
    env, fs,
    io::{BufWriter, Write as _},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const WORKERS: usize = 6;

type Outcome<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// Screen sizes in dp. At 360 dp one unit of the drawing grid is one dp.
#[derive(Clone, Copy)]
enum Screen {
    Phone,
    Unfolded,
}
use Screen::*;
impl Screen {
    /// Width, height and pixels per dp.
    fn size(self) -> (u32, u32, u32) {
        match self {
            Phone => (360, 780, 3),
            Unfolded => (820, 792, 2),
        }
    }
}

struct Film {
    directory: PathBuf,
    fps: u64,
    count: usize,
}

struct Set {
    s: Session,
    screen: Screen,
    renderers: [Renderer; 2],
    film: Option<Film>,
}

impl Set {
    fn new(screen: Screen, seed: u64, saved: &str) -> Self {
        let mut s = Session::new(Game::new(seed, Settings::load(saved)));
        let (w, h, _) = screen.size();
        s.resize(w.into(), h.into());
        s.handle(Event::Insets(36., 24.));
        Self {
            s,
            screen,
            renderers: Default::default(),
            film: None,
        }
    }

    fn layout(&self) -> Layout {
        let mut l = self.s.layout;
        if self.s.split_screen() {
            l.w *= 0.5;
        }
        l
    }

    /// The character of a player, or the only one.
    fn game(&self, side: usize) -> &Game {
        match &self.s.duo {
            Some(duo) => &duo.players[side],
            None => self.s.solo_view(),
        }
    }

    fn step(&mut self, ms: u64) {
        self.s.advance(ms);
        self.s.game.cues.clear();
        if let Some(duo) = &mut self.s.duo {
            for player in &mut duo.players {
                player.cues.clear();
            }
        }
        if let Some(hunt) = &mut self.s.hunt {
            hunt.stage.cues.clear();
        }
    }

    /// Start a clip here. Without somewhere to save frames, only time passes.
    fn record(&mut self, film: Option<Film>) -> Outcome {
        if let Some(film) = &film {
            fs::create_dir_all(&film.directory)?;
        }
        self.film = film;
        Ok(())
    }

    /// Let time pass, saving every frame while a clip is being made.
    fn run(&mut self, ms: u64) -> Outcome {
        let Some(film) = &self.film else {
            // Sessions sample the last seconds of a run once per frame.
            for _ in 0..ms / 16 {
                self.step(16);
            }
            self.step(ms % 16);
            return Ok(());
        };
        let frame = 1000 / film.fps;
        assert_eq!(ms % frame, 0, "a clip advances by whole frames");
        for _ in 0..ms / frame {
            self.step(frame);
            let picture = self.picture();
            let film = self.film.as_mut().unwrap();
            let path = film.directory.join(format!("{:04}.png", film.count));
            film.count += 1;
            picture.save(&path)?;
        }
        Ok(())
    }

    fn touch(&mut self, id: i32, phase: Phase, x: f64, y: f64) {
        let time = 0;
        self.s.handle(Event::Touch(Touch {
            id,
            phase,
            x,
            y,
            time,
        }));
    }
    fn tap(&mut self, Rect(x, y, w, h): Rect) {
        for phase in [Phase::Down, Phase::Up] {
            self.touch(0, phase, x + w / 2., y + h / 2.);
        }
    }
    /// Tap a player's half of the open field.
    fn poke(&mut self, side: usize) {
        let w = self.s.layout.w;
        let x = w * [0.25, 0.75][side];
        self.tap(Rect(x, self.s.layout.h * 0.7, 0., 0.));
    }
    fn swipe(&mut self, side: usize, dir: Direction) {
        let (w, h) = (self.s.layout.w, self.s.layout.h);
        let x = match self.screen {
            Phone => w * 0.5,
            Unfolded => w * [0.25, 0.75][side],
        };
        let y = h * 0.7;
        let (dx, dy) = match dir {
            Direction::Up => (0., -40.),
            Direction::Down => (0., 40.),
            Direction::Left => (-40., 0.),
            Direction::Right => (40., 0.),
        };
        self.touch(0, Phase::Down, x, y);
        self.touch(0, Phase::Move, x + dx, y + dy);
        self.touch(0, Phase::Up, x + dx, y + dy);
    }
    /// Swipe, land and recover.
    fn hop(&mut self, side: usize, dir: Direction) -> Outcome {
        self.swipe(side, dir);
        self.run(STEP)
    }

    /// Cross to a bank on foot, one group of lanes at a time.
    fn walk(&mut self, side: usize, row: i32) -> Outcome {
        while (self.game(side).y as i32) < row {
            let (sideways, wait) =
                crossing(self.game(side)).ok_or("no safe way to the next bank")?;
            let dir = if sideways < 0 {
                Direction::Left
            } else {
                Direction::Right
            };
            for _ in 0..sideways.abs() {
                self.hop(side, dir)?;
            }
            self.run(wait)?;
            loop {
                let from = self.game(side).y;
                self.hop(side, Direction::Up)?;
                let g = self.game(side);
                if g.mode == Mode::Play && g.y == from {
                    return Err(format!("held back at row {from}").into());
                }
                if !alive(g) {
                    return Err(format!("lost at row {}", g.y).into());
                }
                if g.course.lane(g.y as i32).kind == Kind::Bank {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Wait until a hop started now would end as described.
    fn wait_for(&mut self, side: usize, dir: Direction, end: impl Fn(&Game) -> bool) -> Outcome {
        self.wait_before(side, dir, 0, end)
    }
    /// The same, but stop early enough to show a quiet moment first.
    fn wait_before(
        &mut self,
        side: usize,
        dir: Direction,
        lead: u64,
        end: impl Fn(&Game) -> bool,
    ) -> Outcome {
        for wait in (lead..20_000).step_by(16) {
            let mut g = self.game(side).clone();
            g.advance(wait);
            g.command(dir);
            for _ in 0..STEP {
                g.advance(1);
                if end(&g) {
                    return self.run(wait - lead);
                }
            }
        }
        Err("nothing like that happens here".into())
    }

    /// Wait until the course itself reaches a moment.
    fn wait_until(&mut self, side: usize, ready: impl Fn(&Game) -> bool) -> Outcome {
        for _ in 0..1500 {
            if ready(self.game(side)) {
                return Ok(());
            }
            self.run(16)?;
        }
        Err("that moment never comes".into())
    }

    /// Hop into the given kind of trouble and stop at the first contact.
    fn lose(&mut self, side: usize, cause: Cause) -> Outcome {
        let hit = move |g: &Game| matches!(g.mode, Mode::Impact(c, _) if c == cause);
        self.wait_for(side, Direction::Up, hit)?;
        self.swipe(side, Direction::Up);
        for _ in 0..STEP {
            self.run(1)?;
            if hit(self.game(side)) {
                return Ok(());
            }
        }
        Err("the hop ended safely".into())
    }

    fn pause(&mut self) {
        self.tap(self.layout().pause());
    }
    /// Five taps on the heading of the pause menu.
    fn bloody(&mut self) {
        self.pause();
        for _ in 0..5 {
            self.tap(self.layout().pause_header());
        }
        self.tap(self.layout().pause_row(0));
    }
    fn update(&mut self, state: State) {
        self.s.handle(Event::Update(state));
    }

    /// Choose a two-player mode and stop on its ready screen.
    fn duo(&mut self, mode: DuoMode) {
        self.tap(self.s.layout.two_players());
        self.tap(self.s.layout.button(usize::from(mode == DuoMode::Race)));
    }
    fn ready(&mut self) -> Outcome {
        self.poke(0);
        self.poke(1);
        self.run(3000)
    }

    fn picture(&mut self) -> Picture {
        let (w, h, scale) = self.screen.size();
        let (w, h) = (w * scale, h * scale);
        let sides = if self.s.split_screen() { 2 } else { 1 };
        let row = (w / sides * 4) as usize;
        let mut pixels = vec![0; (w * h * 4) as usize];
        for side in 0..sides as usize {
            let board = self.renderers[side].board(&self.s, side, w / sides, h);
            for (from, to) in board.chunks(row).zip(pixels.chunks_mut((w * 4) as usize)) {
                to[side * row..][..row].copy_from_slice(from);
            }
        }
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        Picture { w, h, pixels }
    }
}

struct Picture {
    w: u32,
    h: u32,
    pixels: Vec<u8>,
}
impl Picture {
    fn save(&self, path: &Path) -> Outcome {
        let file = BufWriter::new(fs::File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.w, self.h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.write_header()?.write_image_data(&self.pixels)?;
        Ok(())
    }
}

/// Still crossing, or at the goal of Nine Lives.
fn alive(g: &Game) -> bool {
    matches!(g.mode, Mode::Play | Mode::Delivered)
}

/// Steps to the side, then the time to wait before hopping straight across.
fn crossing(g: &Game) -> Option<(i32, u64)> {
    [0, -1, 1, -2, 2, -3, 3, -4, 4]
        .into_iter()
        .find_map(|sideways: i32| {
            let mut g = g.clone();
            for _ in 0..sideways.abs() {
                let x = g.x;
                g.command(if sideways < 0 {
                    Direction::Left
                } else {
                    Direction::Right
                });
                g.advance(STEP);
                if g.x == x {
                    return None;
                }
            }
            (0..8000).step_by(50).find_map(|wait| {
                let mut g = g.clone();
                g.advance(wait);
                loop {
                    let y = g.y;
                    g.command(Direction::Up);
                    g.advance(STEP);
                    if !alive(&g) || g.y != y + 1. {
                        return None;
                    }
                    if g.course.lane(g.y as i32).kind == Kind::Bank {
                        return Some((sideways, wait));
                    }
                }
            })
        })
}

/// Draw one scene, and describe its picture for the manifest.
fn photograph(directory: &Path, name: &str, scene: Scene, film: Option<Film>) -> Outcome<String> {
    let mut set = scene(film)?;
    let path = directory.join(format!("{name}.png"));
    set.picture().save(&path)?;
    let (w, h, scale) = set.screen.size();
    let path = fs::canonicalize(&path)?;
    Ok(format!(
        r#"{{"name":"{name}","path":{path:?},"scale":{scale},"logical_width":{w},"logical_height":{h}}}"#
    ))
}

fn capture(directory: &Path, names: &[String], manifest: bool) -> Outcome {
    let frames = env::var_os("GLOSSARY_FRAMES").map(PathBuf::from);
    let fps = env::var("GLOSSARY_FPS").map_or(Ok(40), |n| n.parse())?;
    fs::create_dir_all(directory)?;
    if let Some(name) = names.iter().find(|n| SCENES.iter().all(|s| s.0 != **n)) {
        return Err(format!("no scene is called {name}").into());
    }
    let chosen: Vec<_> = SCENES
        .iter()
        .filter(|(name, _)| names.is_empty() || names.iter().any(|n| n == name))
        .collect();
    let next = AtomicUsize::new(0);
    // Scenes share nothing, so draw a few at once.
    let entries = std::thread::scope(|scope| {
        let work = || {
            let mut entries = vec![];
            while let Some(&&(name, scene)) = chosen.get(next.fetch_add(1, Relaxed)) {
                let film = frames.as_ref().map(|frames| Film {
                    directory: frames.join(name),
                    fps,
                    count: 0,
                });
                let entry = photograph(directory, name, scene, film);
                entries.push(entry.map_err(|e| format!("{name}: {e}"))?);
            }
            Ok::<_, String>(entries)
        };
        let threads: Vec<_> = (0..WORKERS).map(|_| scope.spawn(work)).collect();
        let finished = threads.into_iter().map(|t| t.join().unwrap());
        finished.collect::<Result<Vec<_>, _>>()
    })?
    .concat();
    if manifest {
        let mut file = fs::File::create(directory.join("manifest.json"))?;
        writeln!(file, "[{}]", entries.join(",\n"))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args: Vec<_> = env::args().skip(1).collect();
    let manifest = args.iter().any(|a| a == "--manifest");
    args.retain(|a| a != "--manifest");
    let result = match args.split_first() {
        Some((command, [])) if command == "list" => {
            SCENES.iter().for_each(|(name, _)| println!("{name}"));
            Ok(())
        }
        Some((command, [directory, names @ ..])) if command == "capture" => {
            capture(Path::new(directory), names, manifest)
        }
        _ => {
            eprintln!("Usage: glossary list | capture DIRECTORY [SCENE...] [--manifest]");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = result {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
