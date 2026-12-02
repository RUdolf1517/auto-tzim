"""Exercise auto-tzim against a checksum-pinned upstream release artifact."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shlex
import struct
import subprocess
import tarfile
import tempfile
import time
import urllib.request
import zlib

VERSION = "0.16.1"
BASE_URL = f"https://github.com/RUdolf1517/tzim/releases/download/v{VERSION}"
ASSETS = {
    ("Darwin", "x86_64"): ("x86_64-apple-darwin", "6a4d92cafbc2e263a31a62a4160670333dfdb2840c5ae5dd7e89d9edc39e4b42"),
    ("Darwin", "arm64"): ("aarch64-apple-darwin", "5cdfd2e7c80d54fe0005013f4883e9c7853cad069fa9ba72d50e5d69d0d7e280"),
    ("Linux", "x86_64"): ("x86_64-unknown-linux-musl", "fbfcffba21cf2537d1827ddae1339035e2145000afa878b7cdec8cbeeffd9d59"),
}


def asset(directory, cache):
    target, expected = ASSETS[(platform.system(), platform.machine())]
    name = f"tzim-{target}.tar.gz"

    def fetch(filename):
        if cache:
            return (cache / filename).read_bytes()
        with urllib.request.urlopen(f"{BASE_URL}/{filename}", timeout=60) as response:
            return response.read()

    archive = directory / name
    archive.write_bytes(fetch(name))
    published = dict((item.removeprefix("./"), checksum) for checksum, item in
                     (line.split() for line in fetch("SHA256SUMS").decode().splitlines() if line.strip()))
    assert hashlib.sha256(archive.read_bytes()).hexdigest() == published[name] == expected, name

    binary = directory / "tzim-real"
    with tarfile.open(archive, "r:gz") as tar:
        member = tar.getmember("tzim")
        assert member.isfile(), member
        with tar.extractfile(member) as source:
            binary.write_bytes(source.read())
    binary.chmod(0o700)
    print(f"Verified {name} sha256={expected}", flush=True)
    return binary


def png_fixture():
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    side = 256
    pixels = (b"\x00" + b"\x18\x38\x58" * side) * side
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(pixels, 0)) + chunk(b"IEND", b""))


def execute(binary, *args, env=None, code=0):
    result = subprocess.run([binary, *args], env=env, stdin=subprocess.DEVNULL,
                            capture_output=True, text=True, timeout=30)
    assert result.returncode == code, (args, result.returncode, result.stdout, result.stderr)
    return result.stdout


def records(output):
    return [json.loads(line) for line in output.splitlines()]


def exercise(directory, binary, auto):
    assert execute(binary, "--version").splitlines() == [f"tzim {VERSION}"]
    targets = directory / "targets"
    targets.mkdir()
    image = targets / "image.png"
    text = targets / "notes.txt"
    original = png_fixture()
    image.write_bytes(original)
    text.write_bytes(b"fixture that tzim must leave untouched\n")
    unsupported = text.read_bytes()

    preview, summary = records(execute(binary, "-n", "--json", image))
    assert preview["type"] == "file" and summary["type"] == "summary"
    assert summary["schema"] == 2 and summary["dry_run"] and image.read_bytes() == original
    row, _ = records(execute(binary, "--json", text))
    assert row["status"] == "unsupported" and text.read_bytes() == unsupported, row
    row, _ = records(execute(binary, "--json", targets / "missing.png", code=1))
    assert row["status"] == "failed" and row["error"]["kind"] == "io", row

    hardlink = directory / "hardlink.png"
    hardlink.hardlink_to(image)
    row, _ = records(execute(binary, "--json", "--dry-run", hardlink))
    assert row["status"] == "skipped" and "hard" in row["note"].lower(), row
    assert image.read_bytes() == original and hardlink.read_bytes() == original
    hardlink.unlink()
    symlink = directory / "symlink.png"
    symlink.symlink_to(image)
    row, _ = records(execute(binary, "--json", symlink))
    assert row["status"] == "skipped" and symlink.is_symlink() and image.read_bytes() == original, row

    state = directory / "state-home"
    state.mkdir()
    calls = directory / "calls"
    wrapper = directory / "tzim-wrapper"
    wrapper.write_text(f'#!/bin/sh\nprintf "%s\\n" "$*" >> {shlex.quote(str(calls))}\n'
                       f'exec {shlex.quote(str(binary))} "$@"\n')
    wrapper.chmod(0o700)
    (state / "config.toml").write_text(f"schema = 1\n[installation]\ntzim_path = {json.dumps(str(wrapper))}\n")
    env = {**os.environ, "AUTO_TZIM_HOME": str(state)}
    old = time.time() - 120
    for path in (image, text):
        os.utime(path, (old, old))

    plan = records(execute(auto, "scan", targets, "--json", env=env))[-1]
    assert plan["type"] == "plan" and plan["candidates"] == 2, plan
    assert calls.read_text().splitlines() == ["--version", "--capabilities"]
    assert image.read_bytes() == original and text.read_bytes() == unsupported

    calls.write_text("")
    run = records(execute(auto, "run", targets, "--auto", "--plan", plan["plan_id"], "--json", env=env))
    assert [row["status"] for row in run[:-1]] == ["optimized", "skipped_unsupported"], run
    assert run[-1]["type"] == "run" and run[-1]["exit_code"] == 0, run
    invocations = calls.read_text().splitlines()
    assert invocations[:2] == ["--version", "--capabilities"], invocations
    assert len(invocations) == 4, invocations
    for invocation in invocations[2:]:
        assert invocation.startswith("--json -- "), invocation
        assert Path(invocation.removeprefix("--json -- ")).is_relative_to(state / "state/staging"), invocation
    assert image.stat().st_size < len(original) and text.read_bytes() == unsupported
    assert set(targets.iterdir()) == {image, text}
    print(f"PNG: {len(original)} -> {image.stat().st_size} bytes; unsupported bytes unchanged")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("auto_tzim", type=Path)
    parser.add_argument("--asset-dir", type=Path, help="directory containing the release archive and SHA256SUMS")
    options = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="auto-tzim-at08-") as temp:
        directory = Path(temp).resolve()
        exercise(directory, asset(directory, options.asset_dir), options.auto_tzim.resolve())


if __name__ == "__main__":
    main()
