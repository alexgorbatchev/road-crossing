use android_activity::AndroidApp;
use gpui::{AppContext, Context, IntoElement, Render, Window, div};
use gpui_mobile::android::{host, jni};
use std::fs;

struct Root;

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    jni::install_panic_hook();
    let directory = app.internal_data_path().expect("app storage unavailable");
    // Retry with GL after an interrupted Vulkan startup.
    let marker = directory.join("renderer-starting");
    let fallback = fs::read(&marker).is_ok_and(|backend| backend == b"auto");
    if fallback {
        host::set_gpu_backend(host::GpuBackend::Gl);
    }
    let _ = fs::write(&marker, if fallback { "gl" } else { "auto" });
    jni::init_platform(&app);
    let platform = jni::shared_platform().expect("Android platform unavailable");
    gpui::Application::with_platform(platform.into_rc()).run(move |cx| {
        cx.open_window(Default::default(), |_, cx| cx.new(|_| Root))
            .expect("cannot create window");
        let _ = fs::remove_file(&marker);
        cx.activate(true);
    });
}
