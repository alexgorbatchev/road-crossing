//! Exercise the production simulation and renderer on the host. The fixed
//! clock keeps slow machines on the same route, with the same number of draws.
use road_crossing::{
    art::Renderer,
    game::{Cause, Direction, Game, Mode},
    input::Layout,
};
use std::{
    alloc::{GlobalAlloc, Layout as Allocation, System},
    hint::black_box,
    process::ExitCode,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::Instant,
};

// Count bytes requested by all rendering threads, including allocations
// freed between two RSS samples. Only this benchmark links the counter.
struct Counted;
#[global_allocator]
static ALLOCATOR: Counted = Counted;
static REQUESTED: AtomicU64 = AtomicU64::new(0);

// SAFETY: Every operation forwards the original arguments to the same system
// allocator. The counter neither allocates nor accesses the returned memory.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Allocation) -> *mut u8 {
        REQUESTED.fetch_add(layout.size() as u64, Relaxed);
        // SAFETY: The caller provides a valid non-empty layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Allocation) -> *mut u8 {
        REQUESTED.fetch_add(layout.size() as u64, Relaxed);
        // SAFETY: The caller provides a valid non-empty layout.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Allocation, size: usize) -> *mut u8 {
        REQUESTED.fetch_add(size as u64, Relaxed);
        // SAFETY: The pointer came from System with this layout.
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Allocation) {
        // SAFETY: The pointer came from System with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

// Milliseconds from spawn, including buffered moves and a wait for the train.
const MOVES: &[(u64, Direction)] = {
    use Direction::{Left, Right, Up};
    &[
        (3141, Up),
        (3503, Up),
        (3865, Left),
        (4260, Left),
        (5580, Up),
        (5801, Up),
        (6068, Up),
        (6476, Up),
        (6697, Up),
        (6964, Up),
        (7372, Up),
        (7593, Up),
        (8001, Right),
        (8696, Up),
        (8917, Up),
        (9184, Up),
        (9592, Up),
        (9813, Up),
        (12246, Up),
        (12467, Up),
        (12734, Up),
        (13142, Up),
        (13363, Up),
        (14871, Up),
        (15092, Up),
        (15500, Right),
        (16395, Up),
        (16616, Up),
        (17024, Left),
        (17919, Up),
        (18140, Up),
        (18407, Up),
        (18815, Up),
        (19036, Up),
        (19444, Up),
        (31820, Up),
    ]
};

fn replay(renderer: &mut Renderer, width: u32, height: u32) -> Vec<f64> {
    let density = width as f64 / 720. * 1.75;
    let layout = Layout {
        w: width as f64 / density,
        h: height as f64 / density,
        top: 39.,
        bottom: 48.,
    };
    let mut game = Game::new(1_797_870_711_069_136_844, Default::default());
    let mut moves = MOVES.iter().peekable();
    let mut now = 0;
    let mut times = Vec::with_capacity(272);
    for frame in (0..34_000).step_by(125) {
        let start = Instant::now();
        while let Some(&(at, direction)) = moves.next_if(|&&(at, _)| at <= frame) {
            game.advance(at - now);
            now = at;
            game.command(direction);
        }
        game.advance(frame - now);
        now = frame;
        let image = black_box(renderer.frame(&game, layout, width, height));
        assert_eq!(image.len(), (width * height * 4) as usize);
        game.cues.clear();
        times.push(start.elapsed().as_secs_f64() * 1000.);
    }
    assert_eq!((game.score, game.mode), (30, Mode::Result(Cause::Train)));
    times
}

struct Sample {
    fps: f64,
    p95: f64,
    kib: f64,
}

fn measure(width: u32, height: u32) -> Sample {
    let initial = REQUESTED.load(Relaxed);
    let mut times = replay(&mut Renderer::default(), width, height);
    let bytes = REQUESTED.load(Relaxed) - initial;
    times.sort_unstable_by(f64::total_cmp);
    let n = times.len();
    let fps = 1000. * n as f64 / times.iter().sum::<f64>();
    let median = (times[(n - 1) / 2] + times[n / 2]) / 2.;
    let p95 = times[(n * 95).div_ceil(100) - 1];
    let kib = bytes as f64 / (1024. * n as f64);
    println!(
        "{width}×{height} · {n} host frames · {fps:.1} fps · median {median:.2} ms · p95 {p95:.2} ms · {kib:.1} KiB requested/frame"
    );
    Sample { fps, p95, kib }
}

fn check(width: u32, height: u32, min_fps: f64, max_kib: f64, runs: usize) -> bool {
    let samples: Vec<_> = (0..runs).map(|_| measure(width, height)).collect();
    let budget_ms = 1000. / min_fps;
    if runs > 1 {
        for (unit, mut values) in [
            ("fps", samples.iter().map(|s| s.fps).collect::<Vec<_>>()),
            ("p95 ms", samples.iter().map(|s| s.p95).collect()),
            ("KiB/frame", samples.iter().map(|s| s.kib).collect()),
        ] {
            values.sort_unstable_by(f64::total_cmp);
            let median = (values[(runs - 1) / 2] + values[runs / 2]) / 2.;
            println!(
                "{unit} min / median / max = {:.2} / {median:.2} / {:.2}",
                values[0],
                values[runs - 1]
            );
        }
    }
    let passed = samples
        .iter()
        .all(|s| s.fps >= min_fps && s.p95 <= budget_ms && s.kib <= max_kib);
    if !passed {
        eprintln!(
            "{width}×{height} requires ≥{min_fps} fps, p95 ≤{budget_ms:.2} ms and ≤{max_kib} KiB/frame"
        );
    }
    passed
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let arg = args.next();
    if args.next().is_some() {
        return usage();
    }
    match arg.as_deref() {
        Some("--loop") => {
            let mut renderer = Renderer::default();
            loop {
                replay(&mut renderer, 1080, 2342);
            }
        }
        n => {
            let Some(runs) = n
                .unwrap_or("1")
                .parse::<u16>()
                .ok()
                .filter(|n| *n > 0)
                .map(usize::from)
            else {
                return usage();
            };
            let small = check(720, 1280, 60., 1280., runs);
            let large = check(1080, 2342, 30., 3072., runs);
            if small && large {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("Usage: performance [--loop | runs]\nChoose an integer from 1 to 65535 for runs.");
    ExitCode::from(2)
}
