//! Optional effects, never prerequisites for opening a terminal.
use std::process::{Command, Stdio};

pub const KWIN_BLUR_MAX: u8 = 15;

pub fn blur_supported() -> bool {
    #[cfg(target_os = "linux")]
    { super::linux::is_wayland()
        && std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_lowercase().contains("kde")) }
    #[cfg(not(target_os = "linux"))]
    { false }
}

pub fn kwin_blur_strength(strength: f32) -> u8 {
    (1.0 + strength.clamp(0.0, 1.0) * (KWIN_BLUR_MAX - 1) as f32).round() as u8
}

pub fn apply_kwin_blur_strength(strength: f32) {
    // A normal launch must not edit a compositor's global configuration.
    if !blur_supported() || std::env::var("KYOT_KWIN_GLOBAL_BLUR").as_deref() != Ok("1") {
        return;
    }
    let value = kwin_blur_strength(strength).to_string();
    let ok = Command::new("kwriteconfig6")
        .args(["--file", "kwinrc", "--group", "Effect-blur", "--key", "BlurStrength", &value])
        .stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if ok {
        let _ = Command::new("qdbus6")
            .args(["org.kde.KWin", "/Effects", "org.kde.kwin.Effects.reconfigureEffect", "blur"])
            .stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}
