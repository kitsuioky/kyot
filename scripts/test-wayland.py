#!/usr/bin/env python3
"""Native Wayland tab/split lifecycle test, with no X11 or injected keyboard input.

Requires a running Wayland session, graphics driver and Rust/Cargo.
Uses a temporary configuration; never changes compositor settings.
"""
import os
from pathlib import Path
import shutil
import subprocess

root = Path(__file__).resolve().parents[1]
cargo = shutil.which("cargo") or str(Path.home() / ".cargo/bin/cargo")
env = dict(os.environ)
# Verify the application does not depend on DISPLAY or silently use Xwayland.
env.pop("DISPLAY", None)
env["KYOT_TEST_BACKEND"] = "wayland"
subprocess.run([
    cargo, "test", "--release", "--locked", "native_window_tab_and_split_lifecycle",
    "--", "--ignored", "--test-threads=1", "--nocapture",
], cwd=root, env=env, check=True)
