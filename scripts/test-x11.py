#!/usr/bin/env python3
"""Run the lifecycle regression through X11, even inside a Wayland session."""
import os
from pathlib import Path
import shutil
import subprocess
root = Path(__file__).resolve().parents[1]
cargo = shutil.which("cargo") or str(Path.home() / ".cargo/bin/cargo")
env = dict(os.environ, KYOT_TEST_BACKEND="x11")
env.pop("WAYLAND_DISPLAY", None)
env.pop("WAYLAND_SOCKET", None)
subprocess.run([
    cargo, "test", "--release", "--locked", "native_window_tab_and_split_lifecycle",
    "--", "--ignored", "--test-threads=1", "--nocapture",
], cwd=root, env=env, check=True)
