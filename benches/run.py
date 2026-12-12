"""Time release builds on Linux. Optionally interleave a previous benchmark binary."""
import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess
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
        data = dict(json.load(out), peak_kib=usage.ru_maxrss)
        if "planning_ms" in data:
            data["planning_ms"] -= data["lookup_ms"]
        return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("sizes", nargs="*", type=int, default=[100, 1000, 5000, 10000])
    args = parser.parse_args()
    binaries = {"current": args.binary.resolve() if args.binary else compile_benchmark()}
    if args.baseline:
        binaries["baseline"] = args.baseline.resolve()
    for size in args.sizes:
        if size < 2:
            parser.error("mixed fixtures require at least two entries")
        rows = {name: [] for name in binaries}
        for run in range(6):
            order = list(binaries) if run % 2 == 0 else reversed(binaries)
            for name in order:
                sample = measure(binaries[name], size)
                if run:
                    rows[name].append(sample)
        for name, samples in rows.items():
            median = {k: round(statistics.median(r[k] for r in samples), 4) for k in samples[0]}
            print(json.dumps({"version": name, **median}), flush=True)


if __name__ == "__main__":
    main()
