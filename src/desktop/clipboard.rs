#[cfg(target_os = "linux")]
use std::{io::Write, process::{Command, Stdio}, thread};

#[cfg(target_os = "linux")]
fn command(program: &str) -> Command {
    if std::env::var_os("FLATPAK_ID").is_some() {
        let mut command = Command::new("flatpak-spawn");
        command.args(["--host", program]);
        command
    } else { Command::new(program) }
}

#[cfg(target_os = "linux")]
fn commands(paste: bool, primary: bool) -> Vec<(&'static str, Vec<&'static str>)> {
    if super::linux::is_wayland() {
        if paste { vec![("wl-paste", if primary { vec!["-n", "-p"] } else { vec!["-n"] })] }
        else { vec![("wl-copy", vec![])] }
    } else {
        let selection = if primary { "primary" } else { "clipboard" };
        if paste { vec![("xclip", vec!["-selection", selection, "-o"]),
            ("xsel", vec![if primary { "--primary" } else { "--clipboard" }, "--output"])] }
        else { vec![("xclip", vec!["-selection", "clipboard"]),
            ("xsel", vec!["--clipboard", "--input"])] }
    }
}

#[cfg(target_os = "linux")]
pub fn clip_copy(text: &str) {
    for (program, args) in commands(false, false) {
        if let Ok(mut child) = command(program).args(args).stdin(Stdio::piped())
            .stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            if let Some(mut input) = child.stdin.take() { let _ = input.write_all(text.as_bytes()); }
            thread::spawn(move || { let _ = child.wait(); });
            return;
        }
    }
    eprintln!("kyot: clipboard requires wl-clipboard (Wayland) or xclip/xsel (X11)");
}

#[cfg(target_os = "linux")]
pub fn clip_paste(primary: bool) -> Option<String> {
    commands(true, primary).into_iter().find_map(|(program, args)| {
        let output = command(program).args(args).stderr(Stdio::null()).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    })
}

#[cfg(not(target_os = "linux"))]
fn native_clipboard() -> &'static std::sync::Mutex<Option<arboard::Clipboard>> {
    static CLIPBOARD: std::sync::OnceLock<std::sync::Mutex<Option<arboard::Clipboard>>> = std::sync::OnceLock::new();
    CLIPBOARD.get_or_init(|| std::sync::Mutex::new(None))
}

#[cfg(not(target_os = "linux"))]
pub fn clip_copy(text: &str) {
    if let Ok(mut guard) = native_clipboard().lock() {
        if guard.is_none() { *guard = arboard::Clipboard::new().ok(); }
        if let Some(clipboard) = guard.as_mut() { let _ = clipboard.set_text(text.to_owned()); }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn clip_paste(_primary: bool) -> Option<String> {
    let mut guard = native_clipboard().lock().ok()?;
    if guard.is_none() { *guard = arboard::Clipboard::new().ok(); }
    guard.as_mut()?.get_text().ok()
}
