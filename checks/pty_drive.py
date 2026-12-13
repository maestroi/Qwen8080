#!/usr/bin/env python3
"""Drive a command in a pseudo-terminal with paced canned keys (stdlib only).

usage: pty_drive.py CAPTURE TIMEOUT -- CMD [ARGS...]
Actions are read from stdin, one per line:
  sleep N          wait N seconds (child may exit during the wait)
  send TEXT        write TEXT to the pty; \\xNN escapes are decoded
                   (e.g. \\x1b[D = left arrow)
The child's output is captured to CAPTURE (raw bytes).
Exit codes: 0 child exited with status 0; 1 child exited status != 0;
2 timeout waiting for the child; 3 child died on a signal.
"""
import os
import pty
import select
import sys
import time


def main():
    cap_path, timeout, argv = sys.argv[1], float(sys.argv[2]), sys.argv[4:]
    actions = []
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        kind, _, rest = line.partition(" ")
        if kind == "sleep":
            actions.append(("sleep", float(rest)))
        elif kind == "send":
            actions.append(("send", rest.encode().decode("unicode_escape").encode()))
        else:
            print(f"bad action: {line}")
            sys.exit(2)

    pid, fd = pty.fork()
    if pid == 0:  # child
        try:
            os.execvp(argv[0], argv)
        except OSError as e:
            os._exit(127)
    deadline = time.time() + timeout
    # Create the capture's parent directory: callers (the pty-based
    # integration tests and the m*.sh checks) pass paths under scratch
    # directories that need not exist (GitHub CI runners have no
    # /tmp/opencode); a bare open() would traceback and fail the drive.
    os.makedirs(os.path.dirname(os.path.abspath(cap_path)), exist_ok=True)
    cap = open(cap_path, "wb")
    exited = None
    ai = 0
    try:
        while time.time() < deadline:
            if exited is not None:
                break
            r, _, _ = select.select([fd], [], [], 0.2)
            if r:
                try:
                    data = os.read(fd, 65536)
                except OSError:
                    data = b""
                if data:
                    cap.write(data)
                else:
                    _, status = os.waitpid(pid, os.WNOHANG)
                    exited = status
                    break
            if ai < len(actions) and exited is None:
                kind, arg = actions[ai]
                if kind == "sleep":
                    end = time.time() + arg
                    while time.time() < end and exited is None:
                        r, _, _ = select.select([fd], [], [], 0.05)
                        if r:
                            try:
                                data = os.read(fd, 65536)
                            except OSError:
                                data = b""
                            if data:
                                cap.write(data)
                            else:
                                _, status = os.waitpid(pid, os.WNOHANG)
                                exited = status
                                break
                else:
                    os.write(fd, arg)
                ai += 1
        if exited is None:
            try:
                os.kill(pid, 9)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
            cap.close()
            sys.exit(2)
    finally:
        cap.close()
    if os.WIFSIGNALED(exited):
        sys.exit(3)
    sys.exit(os.WEXITSTATUS(exited))


if __name__ == "__main__":
    main()
