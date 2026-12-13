"""Private launch benchmark. All game state is new, under OUT.
Run: python3 tools/launch-study.py EXECUTABLE OUT [PAIRS]
The clock starts immediately before process creation. Includes the launcher
handoff, not Finder, a person reading menus or waiting for the mouse.
"""
from pathlib import Path
import hashlib
import json
import math
import os
import random
import statistics
import subprocess
import sys
import time

if not (3 <= len(sys.argv) <= 4):
    sys.exit("Expected EXECUTABLE OUT [PAIRS]")
exe = Path(sys.argv[1]).resolve(strict=True)
out = Path(sys.argv[2]).resolve()
rounds = int(sys.argv[3]) if len(sys.argv) == 4 else 9
if not exe.is_file() or not 1 <= rounds <= 40:
    sys.exit("Need a game executable and between 1 and 40 comparison pairs")
out.mkdir()
rows = []
first = None
native = sys.platform == "darwin"

def trial(mode, i, shelf=1):
    case = out / f"{mode}-{shelf}-{i:02}"
    if mode == "native":
        args = [exe, "--first-input", case]
        name = "first-input.json"
    else:
        args = [exe, "--first-control", case, mode, str(shelf)]
        name = "study.json"
    env = os.environ.copy()
    env["CAIRNCURRENT_START_NS"] = str(time.time_ns())
    completed = subprocess.run(args, env=env, capture_output=True)
    if completed.returncode:
        sys.stderr.buffer.write(completed.stderr)
        raise RuntimeError(f"Trial {case.name} returned {completed.returncode}")
    result = json.loads((case / name).read_bytes())
    result.update(trial=i, group=mode, shelf=shelf)
    assert result["presented"] is False
    assert result["changed"] > 100
    assert result["launch_to_control_ms"] >= result["controlled_ms"] >= result["world_ms"] > 0
    if mode == "native":
        assert result["events"] == 4 and result["movement"][2] < -0.001
        assert result["grabbed"] is False and result["resident"] >= 37
    else:
        assert result["moved"] > 0 and result["detail"] >= 37
        assert result["settled"] == 349 and result["bytes"] > 1_000_000
        assert result["reused"] is (mode == "carry" and shelf == 1)
    result["png"] = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in case.glob("*.png")}
    assert len(result["png"]) == 2
    print(case.name, "world %.3f control %.3f launch %.3f ms" % (
        result["world_ms"], result["controlled_ms"], result["launch_to_control_ms"]), flush=True)
    rows.append(result)

# Record the first launch separately from interleaved pairs. This deliberately
# does not purge OS caches and must not be described as a cold machine.
trial("native" if native else "carry", 0)
rng = random.Random(147813)
for n in range(1, rounds + 1):
    pair = ["base", "carry"]
    rng.shuffle(pair)
    if native:
        pair.insert(n % 3, "native")
    for mode in pair:
        trial(mode, n)
for s in (2, 3, 4):
    trial("carry", 0, s)

def stats(values):
    series = sorted(values)
    return dict(n=len(series), median=statistics.median(series),
                p95=series[math.ceil(0.95 * len(series)) - 1], worst=series[-1])

summary = {}
for group in ["base", "carry"] + (["native"] if native else []):
    items = [r for r in rows if r["trial"] and r["group"] == group]
    keys = ["title_ms", "world_ms", "controlled_ms", "launch_to_control_ms"]
    if group != "native":
        keys.extend(["accepted_ms", "move_gpu_ms", "settle_ms"])
    else:
        keys.extend(["accept_ms", "movement_gpu_ms"])
    summary[group] = {key: stats([r[key] for r in items]) for key in keys}
    print(group, " / ".join(f"{key}={summary[group][key]['median']:.3f}" for key in keys))
report = {"sha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
          "notes": "Synthetic shelves, fresh process; no OS cache purge, visible window or presentation.",
          "rows": rows, "summary": summary}
(out / "report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
