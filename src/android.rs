use crate::{
    art::Renderer,
    game::{Game, Settings},
    input::{Event, Session},
    playback::{self, Playback},
};
use android_activity::AndroidApp;
use gpui::{
    AppContext, Bounds, Context, IntoElement, Render, RenderImage, Styled, Window, canvas, point,
    px,
};
use gpui_mobile::android::{host, jni};
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

struct Timed(Instant, Event);
static INPUT: LazyLock<(async_channel::Sender<Timed>, async_channel::Receiver<Timed>)> =
    LazyLock::new(async_channel::unbounded);
static EXIT: AtomicBool = AtomicBool::new(true);

#[unsafe(no_mangle)]
extern "system" fn Java_dev_gpui_mobile_CrossingActivity_event(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    kind: i32,
    x: f32,
    y: f32,
    time: i64,
    age: i64,
) -> u8 {
    let (x, y) = (x as f64, y as f64);
    let event = match kind {
        4 if EXIT.load(Ordering::Acquire) => return 1,
        4 => Event::Back,
        5 => {
            // Android may stop scheduling the renderer before it handles
            // this event. Silence the realtime callback on the UI thread.
            playback::interrupt();
            Event::Focus(false)
        }
        6 => Event::Focus(true),
        7 => Event::Insets(x, y),
        phase => Event::Touch {
            phase,
            x,
            y,
            time: time as u64,
        },
    };
    let at = Instant::now() - Duration::from_millis(age.clamp(0, 10000) as u64);
    let _ = INPUT.0.try_send(Timed(at, event));
    0
}

// Each single-frame strip has a stable atlas slot. Retire only one slot
// at a time, so neighbouring strips keep their atlas texture alive.
const BAND_HEIGHT: u32 = 64;

#[derive(Default)]
struct Bands {
    slots: Vec<gpui::ImageId>,
}
impl Bands {
    fn paint(
        &mut self,
        window: &mut Window,
        bounds: Bounds<gpui::Pixels>,
        pixels: &[u8],
        width: u32,
        height: u32,
    ) {
        let scale = window.scale_factor();
        let logical = |n: u32| px(n as f32 / scale);
        let stride = width as usize * 4;
        let count = height.div_ceil(BAND_HEIGHT) as usize;
        for (i, data) in pixels.chunks(stride * BAND_HEIGHT as usize).enumerate() {
            let rows = (data.len() / stride) as u32;
            let buffer = image::RgbaImage::from_raw(width, rows, data.to_vec())
                .expect("one BGRA pixel per sample");
            let mut strip = Arc::new(RenderImage::new([image::Frame::new(buffer)]));
            if let Some(&id) = self.slots.get(i) {
                // drop_image identifies an atlas entry by ID and frame index.
                // Reuse this single-frame handle to retire rows lost on resize.
                while self.slots.len() > count {
                    Arc::get_mut(&mut strip).unwrap().id = self.slots.pop().unwrap();
                    let _ = window.drop_image(strip.clone());
                }
                Arc::get_mut(&mut strip).unwrap().id = id;
                let _ = window.drop_image(strip.clone());
            } else {
                self.slots.push(strip.id);
            }
            let y = i as u32 * BAND_HEIGHT;
            let band = Bounds::new(
                bounds.origin + point(px(0.), logical(y)),
                gpui::size(logical(width), logical(rows)),
            );
            let _ = window.paint_image(band, band, Default::default(), strip, 0, false);
        }
    }
}

struct Root {
    renderer: Renderer,
    playback: Playback,
    session: Session,
    last: Instant,
    file: PathBuf,
    stored: String,
    bands: Bands,
}
impl Root {
    fn new(file: PathBuf, cx: &mut Context<Self>) -> Self {
        let stored = fs::read_to_string(&file).unwrap_or_default();
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let game = Game::new(seed, Settings::load(&stored));
        // Wake for input even with the render loop asleep on a menu.
        cx.spawn(async move |this, cx| {
            while let Ok(event) = INPUT.1.recv().await {
                if this
                    .update(cx, |root, cx| {
                        root.handle(event);
                        root.drain();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let epoch = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        log::info!("Run seed={seed} epoch={epoch}");
        Self {
            renderer: Renderer::default(),
            playback: Playback::new(),
            session: Session::new(game),
            last: Instant::now(),
            file,
            stored,
            bands: Bands::default(),
        }
    }
    fn tick(&mut self, now: Instant) {
        let dt = now.saturating_duration_since(self.last).as_millis() as u64;
        self.last += Duration::from_millis(dt);
        self.session.advance(dt);
    }
    fn handle(&mut self, Timed(at, event): Timed) {
        self.tick(at);
        if let Event::Focus(focused) = event {
            if focused {
                playback::regain();
            } else {
                // Both lifecycle events can arrive before the next rendered
                // frame. Discard the old stream before lifting its mute.
                self.playback.update(&self.session.game, false);
                self.renderer.release_frame();
            }
        }
        self.session.handle(event);
        EXIT.store(self.session.can_leave(), Ordering::Release);
    }
    fn drain(&mut self) {
        while let Ok(event) = INPUT.1.try_recv() {
            self.handle(event);
        }
    }
    fn update(&mut self) {
        self.drain();
        self.tick(Instant::now());
        EXIT.store(self.session.can_leave(), Ordering::Release);
        let g = &mut self.session.game;
        self.playback.update(g, self.session.active);
        g.cues.clear();
        let data = g.settings.save();
        if data != self.stored {
            let temp = self.file.with_extension("tmp");
            match fs::write(&temp, &data).and_then(|()| fs::rename(temp, &self.file)) {
                Ok(()) => self.stored = data,
                Err(e) => log::warn!("Saving score failed: {e}"),
            }
        }
    }
}
impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        self.session.layout.w = f32::from(size.width).max(1.) as f64;
        self.session.layout.h = f32::from(size.height).max(1.) as f64;
        self.update();
        if self.session.animate() {
            window.request_animation_frame();
        }
        let scale = window.scale_factor();
        let w = (f32::from(size.width) * scale).round().max(1.) as u32;
        let h = (f32::from(size.height) * scale).round().max(1.) as u32;
        let view = cx.entity();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                view.update(cx, |root, _| {
                    let pixels = root
                        .renderer
                        .frame(&root.session.game, root.session.layout, w, h);
                    root.bands.paint(window, bounds, pixels, w, h);
                    if !root.session.animate() {
                        root.renderer.release_frame();
                    }
                });
            },
        )
        .size_full()
    }
}
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    jni::install_panic_hook();
    let directory = app.internal_data_path().expect("app storage unavailable");
    // A phone driver can crash while compiling Vulkan pipelines. On the
    // x86_64 emulator, forcing GL after an interrupted launch leaves a black
    // window (no compute workgroups). Keep both adapters available there.
    let marker = directory.join("renderer-starting");
    let fallback =
        cfg!(target_arch = "aarch64") && fs::read(&marker).is_ok_and(|backend| backend == b"auto");
    if fallback {
        host::set_gpu_backend(host::GpuBackend::Gl);
    }
    let _ = fs::write(&marker, if fallback { "gl" } else { "auto" });
    jni::init_platform(&app);
    let platform = jni::shared_platform().expect("Android platform unavailable");
    gpui::Application::with_platform(platform.into_rc()).run(move |cx| {
        cx.open_window(Default::default(), |_, cx| {
            cx.new(|cx| Root::new(directory.join("score"), cx))
        })
        .expect("cannot create window");
        let _ = fs::remove_file(&marker);
        cx.activate(true);
    });
}
