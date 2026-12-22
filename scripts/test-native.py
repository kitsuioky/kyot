#!/usr/bin/env python3
"""Open, render and close one real native window with disposable configuration."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="kyot-native-", dir="/tmp/opencode" if Path("/tmp/opencode").is_dir() else None) as temp:
    config = Path(temp, "kyot")
    config.mkdir()
    (config / "config.json").write_text(json.dumps({
        "setup_done": True, "window": {"blur": False, "opacity": 1.0},
    }))
    env = dict(os.environ, XDG_CONFIG_HOME=temp, APPDATA=temp, KYOT_TRACE_NATIVE="1")
    env.pop("KYOT_KWIN_GLOBAL_BLUR", None)
    try:
        result = subprocess.run([str(binary), "--smoke-test"], env=env, check=True,
                                timeout=120, capture_output=True, text=True)
    except (subprocess.TimeoutExpired, subprocess.CalledProcessError) as error:
        for output in (error.stdout, error.stderr):
            if output:
                print(output.decode(errors="replace") if isinstance(output, bytes) else output,
                      file=sys.stderr)
        raise
    print(result.stdout, end="")
    print(result.stderr, end="", file=sys.stderr)
    if "native window/GPU smoke check passed" not in result.stderr:
        raise SystemExit("The process exited without completing the GUI smoke check")
