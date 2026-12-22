//! Opt-in Wayland/X11 lifecycle regression; no input-injection protocols.
use super::*;
use std::os::unix::fs::PermissionsExt;
use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
use winit::platform::wayland::EventLoopBuilderExtWayland;
use winit::event_loop::EventLoopBuilder;

struct ConfigHome {
    old: Option<std::ffi::OsString>,
    path: PathBuf,
}

impl Drop for ConfigHome {
    fn drop(&mut self) {
        if let Some(old) = &self.old { std::env::set_var("XDG_CONFIG_HOME", old); }
        else { std::env::remove_var("XDG_CONFIG_HOME"); }
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
#[ignore = "requires a desktop session and graphics adapter; run with --test-threads=1"]
fn native_window_tab_and_split_lifecycle() {
    let x11 = std::env::var("KYOT_TEST_BACKEND").as_deref() == Ok("x11");
    let base = if std::path::Path::new("/tmp/opencode").is_dir() {
        PathBuf::from("/tmp/opencode")
    } else { std::env::temp_dir() };
    let path = base.join(format!("kyot-wayland-test-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(path.join("kyot")).unwrap();
    let shell = path.join("test-shell");
    std::fs::write(&shell, "#!/bin/sh\nprintf '\\033]0;ready\\007'\nexec /bin/sh\n").unwrap();
    std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(path.join("kyot/config.json"), serde_json::to_vec(&serde_json::json!({
        "setup_done": true, "shell": shell, "window": { "blur": false }
    })).unwrap()).unwrap();
    let guard = ConfigHome { old: std::env::var_os("XDG_CONFIG_HOME"), path };
    std::env::set_var("XDG_CONFIG_HOME", &guard.path);

    let mut builder = EventLoopBuilder::<UserEvent>::with_user_event();
    if x11 {
        use winit::platform::x11::EventLoopBuilderExtX11;
        EventLoopBuilderExtX11::with_x11(&mut builder);
        EventLoopBuilderExtX11::with_any_thread(&mut builder, true);
    } else {
        builder.with_wayland().with_any_thread(true);
    }
    let mut event_loop = builder.build().expect("display connection");
    let mut app = App::new(&event_loop, None, None);
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut stage = 0;
    let mut completed = false;
    let mut first_pane = 0;
    event_loop.run_on_demand(|event, target| {
        let tick = matches!(&event, Event::AboutToWait);
        app.handle(event, target);
        if !tick { return; }
        assert!(Instant::now() < deadline, "Wayland lifecycle timed out at stage {stage}");
        assert!(!app.quit || completed, "window closed before stage {stage}");
        if app.quit { target.exit(); return; }
        let title = app.panes.get(&app.tabs.active()).map(|p| p.term.title.clone()).unwrap_or_default();
        match stage {
            0 if app.initial_command.is_none() && title == "ready" => {
                first_pane = app.tabs.active();
                app.send(first_pane, b"cd /; KYOT_TEST=one; printf '\\033]0;one\\007'\n");
                stage = 1;
            }
            1 if title == "one" => {
                app.new_tab();
                assert_eq!(app.tabs.items.len(), 2);
                assert_ne!(app.tabs.active(), first_pane);
                stage = 2;
            }
            2 if title == "ready" => {
                // Wait for the child's startup marker: immediately after fork
                // /proc may still report the parent's pre-chdir directory.
                assert_eq!(app.panes[&app.tabs.active()].pty.cwd(), Some(PathBuf::from("/")));
                app.send(app.tabs.active(), b"KYOT_TEST=two; printf '\\033]0;two\\007'\n");
                stage = 3;
            }
            3 if title == "two" => {
                app.select_tab(0);
                app.send(app.tabs.active(), b"printf '\\033]0;verified-%s\\007' \"$KYOT_TEST\"\n");
                stage = 4;
            }
            4 if title == "verified-one" => {
                app.select_tab(1);
                app.split(true);
                assert_eq!(app.panes.len(), 3);
                assert!(!app.tabs.selected().layout.contains(first_pane));
                stage = 5;
            }
            5 if title == "ready" => {
                app.close_tab(0);
                assert_eq!(app.panes.len(), 2);
                let split = app.tabs.active();
                app.close_pane(split);
                assert_eq!(app.panes.len(), 1);
                app.send(app.tabs.active(), b"printf '\\033]0;survived\\007'\n");
                stage = 6;
            }
            6 if title == "survived" => {
                app.send(app.tabs.active(), b"sleep 0.2; exit\n");
                app.new_tab();
                stage = 7;
            }
            7 if app.tabs.items.len() == 1 && title == "ready" => {
                assert_eq!(app.panes.len(), 1, "hidden shell exited without closing the new tab");
                app.close_tab(0);
                assert!(app.quit);
                completed = true;
                target.exit();
            }
            _ => {}
        }
        target.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(5)));
    }).unwrap();
    assert!(completed, "Wayland test did not finish");
    drop(app);
    drop(event_loop);
    drop(guard);
}
