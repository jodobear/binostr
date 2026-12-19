#!/usr/bin/env python3
"""Own one tcpdump process until control stdin closes. Runs in tooling container."""
import json
import os
import resource
import signal
import subprocess
import sys
from pathlib import Path

import transport_sample


def main():
    def interrupted(_signal, _frame):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM, interrupted)
    target = Path(sys.argv[1])
    child = subprocess.Popen(sys.argv[2:], stdin=subprocess.DEVNULL)
    try:
        sys.stdin.buffer.read(1)
    except KeyboardInterrupt:
        pass
    finally:
        before_stop = transport_sample.process(child.pid)
        if child.poll() is None:
            child.send_signal(signal.SIGINT)
        try:
            child.wait(timeout=10)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
        usage = resource.getrusage(resource.RUSAGE_CHILDREN)
        target.write_text(json.dumps({'exit_code': child.returncode, 'process_before_stop': before_stop,
                          'user_ns': round(usage.ru_utime * 1e9), 'system_ns': round(usage.ru_stime * 1e9),
                          'clock_ticks_per_second': os.sysconf('SC_CLK_TCK'),
                          'scope': 'capture lifetime including idle windows; VmHWM before stop; child CPU through exit'}) + '\n')
    return child.returncode


if __name__ == '__main__':
    sys.exit(main())
