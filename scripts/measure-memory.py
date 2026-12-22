#!/usr/bin/env python3
"""Measure the Kyot parent's RSS, including mapped libraries and shared buffers.

Each scenario opens a temporary test window and closes it automatically.
Shell/child process memory is not included. Requires a graphical Linux session.
"""
import argparse
import json
import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import threading


def measure(binary, scenario):
    with tempfile.TemporaryDirectory(prefix="kyot-memory-") as temp:
        config = Path(temp) / "kyot"
        config.mkdir()
        window = {"columns": 190, "rows": 52} if scenario in ("fullhd", "mixed") else {"columns": 110, "rows": 30}
        (config / "config.json").write_text(json.dumps({"window": window, "setup_done": True}))
        command = {
            "basic": 'printf "Kyot: memory test\\n"',
            "unicode": 'printf "\\033[1mKyot: 日本語 • ✓\\033[0m\\n"',
            "history": 'python3 -c \'print(("Kyot bounded scrollback " * 4 + "\\n") * 5000)\'',
            "image": shlex.quote(str(binary)) + " img --demo",
            "fullhd": 'printf "Kyot: large window\\n"',
            "mixed": 'python3 -c \'print(("Kyot bounded scrollback " * 4 + "\\n") * 5000)\'; '
                     'printf "\\033[1mKyot: 日本語 • ✓\\033[0m\\n"; '
                     + shlex.quote(str(binary)) + " img --demo",
        }[scenario]
        proc = subprocess.Popen(
            [str(binary), "-e", "sh", "-c",
             command + "; exec sleep 5"],
            env={**os.environ, "XDG_CONFIG_HOME": temp},
            stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
        )
        result = {"scenario": scenario, "renderer": "gpu"}

        def sample():
            try:
                data = {}
                for line in Path(f"/proc/{proc.pid}/status").read_text().splitlines():
                    key, _, value = line.partition(":")
                    if key in ("VmRSS", "VmHWM", "Threads"):
                        data[key] = int(value.split()[0])
                result.update(rss_bytes=data["VmRSS"] * 1024,
                              high_water_bytes=data["VmHWM"] * 1024,
                              threads=data["Threads"])
            except (OSError, KeyError) as error:
                result["error"] = str(error)

        timer = threading.Timer(4, sample)
        timer.start()
        try:
            _, stderr = proc.communicate(timeout=30)
        except subprocess.TimeoutExpired:
            proc.terminate()
            _, stderr = proc.communicate(timeout=10)
        finally:
            timer.cancel()
            timer.join()
        if proc.returncode != 0:
            result["error"] = stderr.decode(errors="replace") or f"exit {proc.returncode}"
        return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="target/release/kyot")
    parser.add_argument("--scenario", choices=["basic", "unicode", "history", "image", "fullhd", "mixed", "all"], default="all")
    parser.add_argument("--limit-mb", type=float, default=200, help="Decimal MB, not MiB; checked against sampled RSS.")
    args = parser.parse_args()
    scenarios = ["basic", "unicode", "history", "image", "fullhd", "mixed"] if args.scenario == "all" else [args.scenario]
    results = [measure(Path(args.binary).resolve(), scenario) for scenario in scenarios]
    print(json.dumps(results, indent=2))
    raise SystemExit(0 if all("error" not in r and r.get("rss_bytes", float("inf")) < args.limit_mb * 1_000_000 for r in results) else 1)
