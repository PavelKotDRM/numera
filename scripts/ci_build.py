"""Run the native build job. Requires Python 3.11+, jsonschema and stable Rust."""
import argparse
import os
from pathlib import Path
import subprocess
import sys

from package import HOST, PLATFORMS, ROOT


def run(*args, env=None):
    print("+", *args, flush=True)
    subprocess.run(args, cwd=ROOT, check=True, env=env)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true", help="Use only cached crates")
    args = parser.parse_args()
    if HOST not in PLATFORMS:
        raise SystemExit(f"No release package layout registered for {HOST}")
    windows = "windows" in HOST
    target = ["--target", HOST] if windows else []
    flags = ["--release", "--locked", "--all-features", *target]
    if args.offline:
        flags.append("--offline")
    env = os.environ.copy()
    if windows:
        env["CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS"] = "-Ctarget-feature=+crt-static"
    # Conversion has a 250 ms wall-clock budget. On shared macOS runners
    # a parallel test can be descheduled for most of that interval. Keep
    # the production deadline and run every test once, without retries.
    harness = ["--", "--test-threads=1"] if HOST.endswith("-apple-darwin") else []
    run("cargo", "test", *flags, *harness, env=env)
    run("cargo", "build", "--bins", *flags, env=env)
    root = Path("target") / HOST if windows else Path("target")
    program = root / "release" / ("numera.exe" if windows else "numera")
    run(sys.executable, "scripts/validate_schemas.py", program)
    platforms = [HOST]
    if windows:
        platforms.insert(0, "--static-crt")
    if "linux" in HOST:
        platforms.append("source")
    run(sys.executable, "scripts/package.py", *platforms, env=env)


if __name__ == "__main__":
    main()
