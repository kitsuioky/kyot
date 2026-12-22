#!/usr/bin/env python3
"""Render current-version GPU theme samples without touching personal settings.

Uses only the Python standard library and a built Kyot binary.
"""
import argparse
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import zlib


THEMES = [
    "classic", "dracula", "tokyo-night", "catppuccin-mocha", "catppuccin-latte",
    "gruvbox-dark", "nord", "one-dark", "solarized-dark", "solarized-light", "monokai",
]
DEMO = r"""
printf '\033[1mKYOT\033[0m  /  Your terminal. Your rules.\r\n\r\n'
printf '  ANSI palette\r\n  '
for n in 0 1 2 3 4 5 6 7; do printf '\033[4%sm    ' "$n"; done
printf '\033[0m\r\n  '
for n in 0 1 2 3 4 5 6 7; do printf '\033[10%sm    ' "$n"; done
printf '\033[0m\r\n\r\n'
printf '  \033[1mBold\033[0m  \033[3mItalic\033[0m  \033[4mUnderline\033[0m  '
printf '\033[38;2;125;207;255mTrue\033[38;2;247;118;142mcolor\033[0m\r\n\r\n'
"$KYOT_DEMO_BINARY" img --demo -w 28c -h 9c
printf '\r\n  Real pixels. Native KGP 1.3.\r\n'
printf '  GPU rendering / independent tabs / flexible splits\r\n\r\n'
printf '$ '
"""


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xffffffff)


def write_png(path, width, height, rgba):
    assert len(rgba) == width * height * 4
    rows = b"".join(b"\0" + rgba[y * width * 4:(y + 1) * width * 4] for y in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                     + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="target/release/kyot")
    parser.add_argument("--output", default="docs/themes")
    args = parser.parse_args()
    binary, output = Path(args.binary).resolve(), Path(args.output)
    output.mkdir(parents=True, exist_ok=True)
    temp_parent = "/tmp/opencode" if Path("/tmp/opencode").is_dir() else None
    with tempfile.TemporaryDirectory(prefix="kyot-gallery-", dir=temp_parent) as temp:
        config = Path(temp, "kyot")
        config.mkdir()
        env = dict(os.environ, XDG_CONFIG_HOME=temp, KYOT_DEMO_BINARY=str(binary))
        for theme in THEMES:
            (config / "config.json").write_text(json.dumps({
                "theme": theme, "setup_done": True,
                "font": {"family": "monospace", "size": 12},
                "window": {"opacity": 1, "blur": False, "padding": 12},
            }))
            raw = Path(temp, "frame.rgba")
            result = subprocess.run([
                str(binary), "--snapshot", str(raw), "--cols", "80", "--rows", "24",
                "--wait", "400", "-e", "/bin/sh", "-c", DEMO,
            ], env=env, check=True, capture_output=True, text=True)
            width, height = map(int, result.stdout.strip().splitlines()[-1].split("x"))
            write_png(output / f"{theme}.png", width, height, raw.read_bytes())
            print(f"{theme}: {width}x{height}")


if __name__ == "__main__":
    main()
