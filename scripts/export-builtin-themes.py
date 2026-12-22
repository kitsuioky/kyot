#!/usr/bin/env python3
"""Refresh downloadable builtin themes from the current binary's defaults.

Uses a temporary offscreen snapshot to initialize defaults, never personal config.
Requires a built binary and working graphics adapter; CI validates committed files.
"""
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
binary = ROOT / "target/release/kyot"
output = ROOT / "themes/builtin"
output.mkdir(parents=True, exist_ok=True)
parent = "/tmp/opencode" if Path("/tmp/opencode").is_dir() else None
with tempfile.TemporaryDirectory(prefix="kyot-theme-export-", dir=parent) as temp:
    subprocess.run([
        str(binary), "--snapshot", str(Path(temp, "unused.rgba")),
        "--cols", "1", "--rows", "1", "--wait", "0", "-e", "/bin/true",
    ], env=dict(os.environ, XDG_CONFIG_HOME=temp), check=True, stdout=subprocess.DEVNULL)
    for source in sorted(Path(temp, "kyot/themes").glob("*.json")):
        (output / source.name).write_bytes(source.read_bytes())
        print(source.name)
