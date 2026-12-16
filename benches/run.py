"""Time release builds on macOS or Linux. Optionally interleave a previous benchmark binary."""
import argparse
import json
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def compile_benchmark():
    log = subprocess.check_output(
        ["cargo", "bench", "--locked", "--bench", "publishing", "--no-run", "--message-format=json"],
        cwd=ROOT, text=True)
    return next(m["executable"] for m in map(json.loads, log.splitlines())
                if m.get("executable") and m["target"]["name"] == "publishing")


def measure(binary, size):
    with tempfile.TemporaryFile() as out:
        proc = subprocess.Popen([binary], cwd=ROOT, stdout=out,
                                env=dict(os.environ, RUSSET_BENCH_SIZE=str(size)))
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise SystemExit(proc.returncode)
        out.seek(0)
        peak_kib = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
        data = dict(json.load(out), peak_kib=peak_kib)
        if "planning_ms" in data:
            data["planning_ms"] -= data["lookup_ms"]
        return data


def paired_speedup(rows):
    # Resample complete pairs so drift shared by consecutive runs cancels.
    ratios = [b["wall_ms"] / c["wall_ms"] for b, c in zip(rows["baseline"], rows["current"])]
    rng = random.Random(123)
    estimates = sorted(statistics.median(rng.choices(ratios, k=len(ratios))) for _ in range(10000))
    return dict(speedup=statistics.median(ratios), ci95=[estimates[249], estimates[9749]])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw", type=Path, help="write observations including warm-ups to a new JSONL file")
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("sizes", nargs="*", type=int, default=[100, 1000, 5000, 10000])
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("runs must be positive")
    raw = args.raw.open("x") if args.raw else None
    mode = os.environ.get("RUSSET_MODE", "fresh")
    binaries = {"current": args.binary.resolve() if args.binary else compile_benchmark()}
    if args.baseline:
        binaries["baseline"] = args.baseline.resolve()
    for size in args.sizes:
        if size < 2:
            parser.error("mixed fixtures require at least two entries")
        rows = {name: [] for name in binaries}
        expected = None
        for run in range(args.runs + 1):
            order = list(binaries) if run % 2 == 0 else reversed(binaries)
            for name in order:
                sample = measure(binaries[name], size)
                hashes = {}
                if "RUSSET_VERIFY" in os.environ:
                    fixture = ("entries", "concurrency", "debug", "headings", "delay_ms",
                               "data_items", "images", "files", "bytes")
                    digests = ("output_sha256", "diagnostics_sha256")
                    if not sample.keys() >= set(fixture + digests):
                        parser.error(f"compile {name} with the current verification harness")
                    hashes = {key: bytes(sample.pop(key)).hex() for key in digests}
                    verified = {key: sample[key] for key in fixture} | hashes
                    if expected is None:
                        expected = verified
                    for key, value in verified.items():
                        if expected[key] != value:
                            raise SystemExit(f"{key} mismatch for {size} entries in {name} run {run}")
                if raw:
                    record = dict(version=name, run=run, mode=mode, **sample, **hashes)
                    print(json.dumps(record), file=raw, flush=True)
                if run:
                    rows[name].append(sample)
        for name, samples in rows.items():
            median = {k: round(statistics.median(r[k] for r in samples), 4) for k in samples[0]}
            median.update(expected or {})
            if name == "current" and "baseline" in rows and all("wall_ms" in r[0] for r in rows.values()):
                median.update(paired_speedup(rows))
            if mode != "fresh":
                median["mode"] = mode
            print(json.dumps({"version": name, **median}), flush=True)

    if raw:
        raw.close()


if __name__ == "__main__":
    main()
