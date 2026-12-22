use std::sync::atomic::{AtomicBool, Ordering};
use winit::{
    event_loop::{EventLoop, EventLoopBuilder},
    platform::{
        wayland::{EventLoopBuilderExtWayland, EventLoopWindowTargetExtWayland, WindowBuilderExtWayland},
        x11::{EventLoopBuilderExtX11, WindowBuilderExtX11},
    },
    window::WindowBuilder,
};

static WAYLAND: AtomicBool = AtomicBool::new(false);

pub fn select_backend<T>(builder: &mut EventLoopBuilder<T>) -> Result<(), String> {
    match std::env::var("KYOT_WINDOW_BACKEND").as_deref() {
        Ok("wayland") => { builder.with_wayland(); }
        Ok("x11") => { builder.with_x11(); }
        Ok("auto") | Err(_) => {}
        Ok(value) => return Err(format!("KYOT_WINDOW_BACKEND={value}: use auto, wayland or x11")),
    }
    Ok(())
}

pub fn record_backend<T>(event_loop: &EventLoop<T>) {
    WAYLAND.store(event_loop.is_wayland(), Ordering::Relaxed);
}

pub fn is_wayland() -> bool { WAYLAND.load(Ordering::Relaxed) }

pub fn window_identity(builder: WindowBuilder) -> WindowBuilder {
    let id = std::env::var("FLATPAK_ID").unwrap_or_else(|_| "kyot".into());
    let builder = WindowBuilderExtWayland::with_name(builder, id, "kyot");
    WindowBuilderExtX11::with_name(builder, "kyot", "Kyot")
}
