//! Window-system integration. The terminal core does not know a compositor.
pub mod effects;
pub mod clipboard;
pub mod fonts;
#[cfg(target_os = "linux")]
mod linux;

use winit::{event_loop::{EventLoop, EventLoopBuilder}, window::WindowBuilder};

pub fn trace(message: &str) {
    if std::env::var_os("KYOT_TRACE_NATIVE").is_some() {
        eprintln!("kyot native: {message}");
    }
}

pub fn event_loop<T: 'static>() -> Result<EventLoop<T>, String> {
    trace("create event loop");
    let mut builder = EventLoopBuilder::<T>::with_user_event();
    #[cfg(target_os = "linux")]
    linux::select_backend(&mut builder)?;
    let event_loop = builder.build().map_err(|e| e.to_string())?;
    trace("event loop ready");
    #[cfg(target_os = "linux")]
    linux::record_backend(&event_loop);
    Ok(event_loop)
}

pub fn window_identity(builder: WindowBuilder) -> WindowBuilder {
    #[cfg(target_os = "linux")]
    { linux::window_identity(builder) }
    #[cfg(not(target_os = "linux"))]
    { builder }
}

pub fn default_shell() -> String {
    #[cfg(target_os = "windows")]
    { std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".into()) }
    #[cfg(not(target_os = "windows"))]
    { std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()) }
}
