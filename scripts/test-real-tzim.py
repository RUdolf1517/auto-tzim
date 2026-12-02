"""Exercise auto-tzim against a checksum-pinned upstream release artifact."""

import argparse
import base64
import errno
import hashlib
import json
import os
from pathlib import Path
import platform
import pty
import select
import shlex
import signal
import struct
import subprocess
import sys
import tarfile
import tempfile
import termios
import time
import urllib.request
import zlib

VERSION = "0.16.1"
BASE_URL = f"https://github.com/RUdolf1517/tzim/releases/download/v{VERSION}"
ASSETS = {
    ("Darwin", "x86_64"): ("x86_64-apple-darwin", "6a4d92cafbc2e263a31a62a4160670333dfdb2840c5ae5dd7e89d9edc39e4b42"),
    ("Darwin", "arm64"): ("aarch64-apple-darwin", "5cdfd2e7c80d54fe0005013f4883e9c7853cad069fa9ba72d50e5d69d0d7e280"),
    ("Linux", "x86_64"): ("x86_64-unknown-linux-musl", "fbfcffba21cf2537d1827ddae1339035e2145000afa878b7cdec8cbeeffd9d59"),
    ("Linux", "aarch64"): ("aarch64-unknown-linux-musl", "228e0e59f3de74404d63a4374fb0b704841b793f20801d40af45dc99cab560eb"),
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
    sums = fetch("SHA256SUMS")
    (directory / "SHA256SUMS").write_bytes(sums)
    published = dict((item.removeprefix("./"), checksum) for checksum, item in
                     (line.split() for line in sums.decode().splitlines() if line.strip()))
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


def png_fixture(side=256):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    pixels = (b"\x00" + b"\x18\x38\x58" * side) * side
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(pixels, 0)) + chunk(b"IEND", b""))


# 16x16 baseline JPEG generated from the solid PNG fixture.
BASELINE_JPEG = base64.b64decode(
    "/9j/4AAQSkZJRgABAQAASABIAAD/4QBMRXhpZgAATU0AKgAAAAgAAYdpAAQAAAABAAAAGgAAAAAA"
    "A6ABAAMAAAABAAEAAKACAAQAAAABAAAAEKADAAQAAAABAAAAEAAAAAD/7QA4UGhvdG9zaG9wIDMu"
    "MAA4QklNBAQAAAAAAAA4QklNBCUAAAAAABDUHYzZjwCyBOmACZjs+EJ+/8AAEQgAEAAQAwEiAAIR"
    "AQMRAf/EAB8AAAEFAQEBAQEBAAAAAAAAAAABAgMEBQYHCAkKC//EALUQAAIBAwMCBAMFBQQEAAAB"
    "fQECAwAEEQUSITFBBhNRYQcicRQygZGhCCNCscEVUtHwJDNicoIJChYXGBkaJSYnKCkqNDU2Nzg5"
    "OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6g4SFhoeIiYqSk5SVlpeYmZqio6Slpqeo"
    "qaqys7S1tre4ubrCw8TFxsfIycrS09TV1tfY2drh4uPk5ebn6Onq8fLz9PX29/j5+v/EAB8BAAMB"
    "AQEBAQEBAQEAAAAAAAABAgMEBQYHCAkKC//EALURAAIBAgQEAwQHBQQEAAECdwABAgMRBAUhMQYS"
    "QVEHYXETIjKBCBRCkaGxwQkjM1LwFWJy0QoWJDThJfEXGBkaJicoKSo1Njc4OTpDREVGR0hJSlNU"
    "VVZXWFlaY2RlZmdoaWpzdHV2d3h5eoKDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5"
    "usLDxMXGx8jJytLT1NXW19jZ2uLj5OXm5+jp6vLz9PX29/j5+v/bAEMAAgICAgICAwICAwUDAwMF"
    "BgUFBQUGCAYGBgYGCAoICAgICAgKCgoKCgoKCgwMDAwMDA4ODg4ODw8PDw8PDw8PD//bAEMBAgIC"
    "BAQEBwQEBxALCQsQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ"
    "EBAQEP/dAAQAAf/aAAwDAQACEQMRAD8A/Meiiiv1Q/Mz/9k="
)


def execute(binary, *args, env=None, code=0, timeout=30):
    result = subprocess.run([binary, *args], env=env, stdin=subprocess.DEVNULL,
                            capture_output=True, text=True, timeout=timeout)
    assert result.returncode == code, (args, result.returncode, result.stdout, result.stderr)
    return result.stdout


def records(output):
    return [json.loads(line) for line in output.splitlines()]


def snapshot(root):
    entries = {}
    for path in [root, *sorted(root.rglob("*"))]:
        meta = path.lstat()
        if path.is_symlink():
            content = os.readlink(path)
        elif path.is_file():
            content = hashlib.sha256(path.read_bytes()).hexdigest()
        else:
            content = None
        entries[str(path.relative_to(root))] = (
            meta.st_dev, meta.st_ino, meta.st_mode, meta.st_size, meta.st_nlink, meta.st_mtime_ns, content,
        )
    return entries


def confirm_with_terminal(auto, target, env, *options, answer=b"y\n", code=0):
    master, terminal = pty.openpty()
    attributes = termios.tcgetattr(terminal)
    attributes[1] &= ~termios.OPOST
    attributes[3] &= ~termios.ECHO
    attributes[6][termios.VEOF] = b"\x04"
    termios.tcsetattr(terminal, termios.TCSANOW, attributes)
    child = None
    stdin = terminal
    try:
        try:
            if answer is None:
                # The CLI sees a terminal, but reading its write-only descriptor fails.
                stdin = os.open(os.ttyname(terminal), os.O_WRONLY | os.O_NOCTTY)
            child = subprocess.Popen([auto, "run", target, "--mode", "confirm", *options],
                                     env=env, stdin=stdin, stderr=terminal,
                                     stdout=subprocess.DEVNULL)
        finally:
            if stdin != terminal:
                os.close(stdin)
            os.close(terminal)

        output = bytearray()
        deadline = time.monotonic() + (15 if code == 0 else 2)
        prompted = False
        while True:
            remaining = deadline - time.monotonic()
            assert remaining > 0 and select.select([master], [], [], remaining)[0], (answer, output)
            try:
                chunk = os.read(master, 8192)
            except OSError as error:
                if error.errno != errno.EIO:
                    raise
                break
            if not chunk:
                break
            output.extend(chunk)
            if not prompted and b"Continue? [y/N] " in output:
                if answer is not None:
                    os.write(master, answer)
                prompted = True
                if answer != b"y\n":
                    deadline = time.monotonic() + 2
        assert child.wait(timeout=2) == code and prompted == (code == 0), (answer, output)
        return bytes(output)
    finally:
        if child is not None and child.poll() is None:
            child.kill()
            child.wait()
        os.close(master)


def check_interrupt(directory, binary):
    image = directory / "interrupt.png"
    original = png_fixture(4096)
    image.write_bytes(original)
    with subprocess.Popen([binary, "-n", "--json", image], stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as child:
        try:
            # This larger fixture keeps the optimizer busy after process startup.
            time.sleep(0.15)
            assert child.poll() is None, "interrupt fixture finished before SIGINT"
            child.send_signal(signal.SIGINT)
            stdout, stderr = child.communicate(timeout=10)
        finally:
            if child.poll() is None:
                child.kill()
                child.communicate()
    # subprocess reports signal deaths as negative signal numbers.
    shell_status = 128 - child.returncode if child.returncode < 0 else child.returncode
    assert shell_status in (130, 143), (child.returncode, stdout, stderr)
    assert image.read_bytes() == original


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

    check_interrupt(directory, binary)

    jpeg = directory / "baseline.jpg"
    jpeg.write_bytes(BASELINE_JPEG)
    row, summary = records(execute(binary, "--json", "--formats", "jpeg", jpeg))
    assert row["status"] in ("optimized", "already_optimal") and row["format"] == "jpeg", row
    assert summary["schema"] == 2 and jpeg.read_bytes().startswith(b"\xff\xd8"), summary
    if row["status"] == "already_optimal":
        assert jpeg.read_bytes() == BASELINE_JPEG
    else:
        assert jpeg.stat().st_size < len(BASELINE_JPEG)

    state = directory / "state-home"
    state.mkdir()
    calls = directory / "calls"
    wrapper = directory / "tzim-wrapper"
    wrapper.write_text(f'#!/bin/sh\nprintf "%s\\n" "$*" >> {shlex.quote(str(calls))}\n'
                       f'exec {shlex.quote(str(binary))} "$@"\n')
    wrapper.chmod(0o700)
    (state / "config.toml").write_text(f"schema = 1\n[installation]\ntzim_path = {json.dumps(str(wrapper))}\n")
    env = {**os.environ, "AUTO_TZIM_HOME": str(state)}
    before_commands = snapshot(targets)
    for args in (
        ("--version",), ("--help",), ("doctor", "--json"), ("config", "validate", "--json"),
        ("folder", "add", targets, "--name", "fixture"), ("folder", "list"),
        ("folder", "show", "fixture"), ("folder", "edit", "fixture", "--no-recursive"),
        ("folder", "disable", "fixture"), ("folder", "enable", "fixture"),
        ("folder", "remove", "fixture"), ("pause",), ("status", "--json"), ("resume",),
        ("logs", "--json"),
    ):
        execute(auto, *args, env=env)
    execute(auto, "update-check", env=env, code=2)
    assert snapshot(targets) == before_commands
    calls.write_text("")
    old = time.time() - 120
    for path in (image, text):
        os.utime(path, (old, old))

    excluded = targets / ".hidden.txt"
    excluded.write_bytes(b"hidden fixture")
    linked_source = directory / "linked-source.png"
    linked_source.write_bytes(original)
    hardlink = targets / "hardlink.png"
    hardlink.hardlink_to(linked_source)
    symlink = targets / "symlink.png"
    symlink.symlink_to(linked_source)
    protected = {str(path.relative_to(targets)) for path in (excluded, hardlink, symlink, text)}

    targets.chmod(0o500)
    try:
        assert not os.access(targets, os.W_OK), "preview fixture must be non-writable"
        before = snapshot(targets)
        plan = records(execute(auto, "scan", targets, "--json", env=env))[-1]
        assert plan["type"] == "plan" and plan["candidates"] == 2, plan
        assert calls.read_text().splitlines() == ["--version", "--capabilities"]
        assert snapshot(targets) == before

        calls.write_text("")
        dry_run = records(execute(auto, targets, "--dry-run", "--json", env=env))[-1]
        assert dry_run["plan_hash"] == plan["plan_hash"], dry_run
        assert calls.read_text().splitlines() == ["--version", "--capabilities"]
        assert snapshot(targets) == before
    finally:
        targets.chmod(0o700)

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
    after = snapshot(targets)
    assert after.keys() == before.keys(), (before.keys(), after.keys())
    assert all(after[path] == before[path] for path in protected), after
    assert linked_source.read_bytes() == original
    print(f"PNG: {len(original)} -> {image.stat().st_size} bytes; "
          "unsupported, hidden, hard-linked and symlink entries unchanged")


    folder = directory / "confirmation-refusals"
    folder.mkdir()
    image = folder / "image.png"
    image.write_bytes(original)
    os.utime(image, (old, old))
    before = snapshot(folder)
    calls.write_text("")
    execute(auto, "run", folder, "--mode", "confirm", env=env, code=6, timeout=2)
    confirm_with_terminal(auto, folder, env, "--json", code=6)
    assert calls.read_text().splitlines() == ["--version", "--capabilities"] * 2
    assert snapshot(folder) == before
    for answer in (b"\n", b"no\n", b"\x04", b"y\x04\x04", None):
        calls.write_text("")
        confirm_with_terminal(auto, folder, env, answer=answer)
        assert calls.read_text().splitlines() == ["--version", "--capabilities"], answer
        assert snapshot(folder) == before, answer
    declined = json.loads(execute(auto, "history", "--status", "skipped_by_user", "--json", env=env))
    assert len(declined["rows"]) == 5, declined

    for name, options in (("visible", ()), ("hidden", ("--no-progress",)), ("quiet", ("--quiet",))):
        folder = directory / f"progress-{name}"
        folder.mkdir()
        image = folder / "image.png"
        image.write_bytes(original)
        os.utime(image, (old, old))
        screen = confirm_with_terminal(auto, folder, env, *options)
        assert (b'[1/1] "image.png"' in screen) == (name == "visible"), screen
        assert image.stat().st_size < len(original)

    history = execute(auto, "history", "--status", "optimized", "--color", "always", env=env)
    assert "\x1b[32moptimized\x1b[0m" in history, history
    machine = execute(auto, "history", "--status", "optimized", "--color", "always", "--json", env=env)
    assert "\x1b" not in machine and len(json.loads(machine)["rows"]) >= 1


def exercise_offline(directory, auto):
    uid, gid = os.getuid(), os.getgid()
    assert uid != 0, "offline acceptance must run the CLI as an unprivileged user"
    original_namespace = os.readlink("/proc/self/ns/net")
    trace = directory / "network.trace"
    command = [
        "sudo", "-n", "unshare", "--net", "--",
        "setpriv", "--reuid", str(uid), "--regid", str(gid), "--clear-groups", "--no-new-privs",
        "strace", "-f", "-qq", "-e", "trace=%network", "-e", "signal=none",
        "-o", str(trace), "--", sys.executable,
    ]
    # This process handles the socket error and exits successfully. The trace must still catch it.
    control = """
import errno, os, socket, sys
assert os.readlink("/proc/self/ns/net") != sys.argv[1]
assert os.geteuid() == int(sys.argv[2]) != 0
with socket.socket() as sock:
    sock.settimeout(2)
    assert sock.connect_ex(("192.0.2.1", 443)) == errno.ENETUNREACH
"""
    subprocess.run([*command, "-c", control, original_namespace, str(uid)], check=True, timeout=15)
    evidence = trace.read_text()
    assert "socket(" in evidence and "connect(" in evidence, evidence
    print("Network trace detected the handled connect failure in a separate namespace", flush=True)

    subprocess.run([*command, str(Path(__file__).resolve()), str(auto),
                    "--asset-dir", str(directory)], check=True, timeout=120)
    evidence = trace.read_text().strip()
    assert not evidence, f"Unexpected network syscalls:\n{evidence[:4000]}"
    print("No network syscalls in the CLI acceptance run or its children", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("auto_tzim", type=Path)
    parser.add_argument("--asset-dir", type=Path, help="directory containing the release archive and SHA256SUMS")
    parser.add_argument("--offline", action="store_true", help="trace the Linux test suite in a network namespace")
    options = parser.parse_args()
    if options.offline and platform.system() != "Linux":
        parser.error("--offline requires Linux")
    with tempfile.TemporaryDirectory(prefix="auto-tzim-at08-") as temp:
        directory = Path(temp).resolve()
        binary = asset(directory, options.asset_dir)
        auto = options.auto_tzim.resolve()
        if options.offline:
            exercise_offline(directory, auto)
        else:
            exercise(directory, binary, auto)


if __name__ == "__main__":
    main()
