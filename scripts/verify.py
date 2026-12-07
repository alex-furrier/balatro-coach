"""Drive only an owned PTY; compare exact terminal attributes after exit.

Requires Python 3 on POSIX and a previously built release binary. This is a real
terminal lifecycle probe, separate from the Rust state and rendering unit tests.
"""

from __future__ import annotations

import errno
import fcntl
import os
from pathlib import Path
import re
import select
import signal
import struct
import subprocess
import termios
import time

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target" / "release" / "balatro-coach"
ANSI = re.compile(rb"\x1b\[[0-?]*[ -/]*[@-~]")


def terminal_case(*, fail: bool) -> None:
    master, slave = os.openpty()
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 100, 0, 0))
        before = termios.tcgetattr(slave)

        process = subprocess.Popen(
            [str(BINARY), *(["--fail-after-draw"] if fail else [])],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            start_new_session=True,
            env={**os.environ, "TERM": "xterm-256color"},
        )
        transcript = bytearray()

        def read_until(predicate, message):
            chunk = bytearray()
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline:
                if select.select([master], [], [], 0.05)[0]:
                    try:
                        data = os.read(master, 65536)
                    except OSError as error:
                        if error.errno == errno.EIO:
                            break
                        raise
                    chunk.extend(data)
                    transcript.extend(data)
                    if predicate(bytes(chunk)):
                        return
                if process.poll() is not None:
                    break
            raise AssertionError(message + ": " + repr(bytes(chunk)))

        if not fail:
            # Ratatui moves over blank cells rather than writing their spaces.
            read_until(lambda data: b"Count:0" in ANSI.sub(b"", data).replace(b" ", b""), "initial count missing")
            os.write(master, b"+")
            # Ratatui emits a frame diff: the changed visible digit must arrive
            # after our key, with cursor/style escape sequences removed.
            read_until(lambda data: b"1" in ANSI.sub(b"", data), "increment was not drawn")
            os.write(master, b"q")
        read_until(lambda data: b"\x1b[?1049l" in data, "alternate screen was not left")
        status = process.wait(timeout=5)
        while select.select([master], [], [], 0.05)[0]:
            try:
                remaining = os.read(master, 65536)
                if not remaining:
                    break
                transcript.extend(remaining)
            except OSError as error:
                if error.errno != errno.EIO:
                    raise
                break
        assert status == (1 if fail else 0), f"unexpected exit: {status}"
        # BSD kernels may set transient PENDIN after a canonical-mode restore.
        # Process pending input before comparing every saved terminal attribute;
        # do not mask flags or write the expected attributes over the result.
        os.set_blocking(slave, False)
        try:
            os.read(slave, 1024)
        except BlockingIOError:
            pass
        assert termios.tcgetattr(slave) == before, "terminal attributes were not restored exactly"
        assert b"\x1b[?1049h" in transcript, "alternate screen was not entered"
        assert b"\x1b[?25l" in transcript, "cursor was not hidden"
        assert b"\x1b[?25h" in transcript, "cursor was not restored"
        if fail:
            assert b"injected error after draw" in transcript, "error path did not run"
    finally:
        if process is not None and process.poll() is None:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait(timeout=5)
        os.close(master)
        os.close(slave)


def main() -> None:
    rejected = subprocess.run([str(BINARY), "--unknown"], capture_output=True, text=True)
    assert rejected.returncode != 0 and "unknown arguments" in rejected.stderr
    terminal_case(fail=False)
    terminal_case(fail=True)
    print("PASS: rejected argument; PTY increment/quit; normal/error terminal restoration")


if __name__ == "__main__":
    main()
