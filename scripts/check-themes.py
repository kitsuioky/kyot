#!/usr/bin/env python3
"""Validate downloadable theme data without loading GPU or executing theme code."""
import json
import math
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
COLOR = re.compile(r"#[0-9a-fA-F]{3}(?:[0-9a-fA-F]{3})?")
SLUG = re.compile(r"[a-z0-9]+(?:[-_][a-z0-9]+)*")
FIELDS = {
    "name", "background", "foreground", "cursor", "selection_background",
    "selection_foreground", "selection_opacity", "normal", "bright", "opacity",
    "blur", "blur_strength",
}


def check(path):
    path.resolve().relative_to(ROOT)
    assert not path.is_symlink(), "theme files must not be symlinks"
    assert SLUG.fullmatch(path.stem), "use a lowercase theme filename"
    data = json.loads(path.read_text())
    assert isinstance(data, dict), "theme must be a JSON object"
    assert not set(data) - FIELDS, f"unknown fields: {set(data) - FIELDS}"
    assert data.get("name") == path.stem, "name must match the filename without .json"
    for field in ["background", "foreground", "cursor", "selection_background"]:
        assert isinstance(data.get(field), str) and COLOR.fullmatch(data[field]), f"invalid {field}"
    selection_fg = data.get("selection_foreground", "")
    assert selection_fg == "" or isinstance(selection_fg, str) and COLOR.fullmatch(selection_fg), "invalid selection_foreground"
    for field in ["normal", "bright"]:
        palette = data.get(field)
        assert isinstance(palette, list) and len(palette) == 8, f"{field} needs 8 colors"
        assert all(isinstance(c, str) and COLOR.fullmatch(c) for c in palette), f"invalid {field} color"
    for field in ["opacity", "blur_strength", "selection_opacity"]:
        if field in data:
            n = data[field]
            assert not isinstance(n, bool) and isinstance(n, (float, int)) and math.isfinite(n) and 0 <= n <= 1, f"invalid {field}"
    if "blur" in data:
        assert isinstance(data["blur"], bool), "blur must be boolean"


def main():
    files = sorted((ROOT / "themes").rglob("*.json"))
    if not files:
        raise SystemExit("No theme JSON files found")
    errors = []
    for path in files:
        try:
            check(path)
        except (AssertionError, ValueError, OSError, TypeError) as error:
            errors.append(f"{path.relative_to(ROOT)}: {error}")
    if errors:
        raise SystemExit("\n".join(errors))
    print(f"Validated {len(files)} themes")


if __name__ == "__main__":
    main()
