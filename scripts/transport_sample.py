#!/usr/bin/env python3
"""Read process CPU/RSS at aligned monotonic intervals. No event logging."""
import argparse
import json
import os
import resource
import signal
import time
from pathlib import Path

KNOWN = ('fips', 'binostr-bench', 'transport_bench', 'bench', 'strfry')


def process(pid):
    try:
        root = Path('/proc') / str(pid)
        stat = (root / 'stat').read_text().rsplit(')', 1)[1].split()
        if stat[0] == 'Z':
            return None
        status = (root / 'status').read_text().splitlines()
        peak = next((int(line.split()[1]) * 1024 for line in status if line.startswith('VmHWM:')), None)
        role = (root / 'comm').read_text().strip()
        if role in ('binostr-bench', 'transport_bench', 'bench'):
            args = (root / 'cmdline').read_bytes().split(b'\0')
            role = args[1].decode() if len(args) > 1 else role
        return {'pid': pid, 'role': role, 'rss_bytes': int(stat[21]) * os.sysconf('SC_PAGE_SIZE'),
                'namespace': os.readlink(root / 'ns/net'), 'peak_rss_bytes': peak,
                'user_ticks': int(stat[11]), 'system_ticks': int(stat[12])}
    except (FileNotFoundError, ProcessLookupError, PermissionError, IndexError):
        return None


def read_samples(paths, expected_nodes=1, interval_ns=100_000_000, required_roles=('client', 'relay')):
    buckets = {}
    overhead = []
    for node, path in enumerate(paths):
        with Path(path).open() as stream:
            for line in stream:
                row = json.loads(line)
                if row.get('kind') == 'sampler_overhead':
                    overhead.append(row)
                if row.get('kind') != 'sample' or abs(row['timestamp_ns'] - row['scheduled_ns']) > interval_ns // 2:
                    continue
                key = row['scheduled_ns'] // interval_ns
                buckets.setdefault(key, {})[node] = (row['timestamp_ns'], sum(p['rss_bytes'] for p in row['processes']), {p['role'] for p in row['processes']})
    complete = [rows for rows in buckets.values() if len(rows) == expected_nodes
                and set(required_roles) <= set().union(*(row[2] for row in rows.values()))]
    return {'points': [(min(r[0] for r in rows.values()), max(r[0] for r in rows.values()), sum(r[1] for r in rows.values())) for rows in complete],
            'interval_ns': interval_ns, 'sampler_overhead': overhead}


def totals(paths, start_ns=0, end_ns=2**64, expected_nodes=1, interval_ns=100_000_000, required_roles=('client', 'relay'), samples=None):
    data = samples if samples is not None else read_samples(paths, expected_nodes, interval_ns, required_roles)
    values = [value for first, last, value in data['points'] if start_ns <= first and last < end_ns]
    return {'sampled_simultaneous_rss_bytes': max(values) if values else None,
            'complete_samples': len(values), 'interval_ns': data['interval_ns'],
            'max_alignment_error_ns': data['interval_ns'] // 2, 'sampler_overhead': data['sampler_overhead'],
            'sampler_overhead_scope': 'sampler file lifetime; may span several cells; do not sum repeated counters',
            'scope': 'sampled process RSS; includes setup if within recorded interval; excludes sampler',
            'unavailable_reason': None if values else 'no complete aligned live-process sample'}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pids', nargs='*', type=int, default=[])
    parser.add_argument('--scan', action='store_true', help='only fips/binostr-bench in current node PID namespace')
    parser.add_argument('--namespace-pids', type=int, nargs='*', default=[], help='only benchmark roles in these owned network namespaces')
    parser.add_argument('--once', action='store_true')
    parser.add_argument('--interval-ms', type=int, default=100)
    args = parser.parse_args()
    if args.interval_ms < 1:
        parser.error('interval must be positive')
    running = True
    def stop(_signal, _frame):
        nonlocal running
        running = False
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    print(json.dumps({'kind': 'ready', 'pid': os.getpid(), 'clock_ticks': os.sysconf('SC_CLK_TCK')}), flush=True)
    period = args.interval_ms * 1_000_000
    owners = {str(pid): os.readlink(f'/proc/{pid}/ns/net') for pid in args.namespace_pids}
    namespaces = set(owners.values())
    discovered = []
    next_discovery = 0
    while running:
        scheduled = (time.monotonic_ns() // period + 1) * period
        if not args.once:
            time.sleep(max(0, (scheduled - time.monotonic_ns()) / 1e9))
        pids = args.pids
        begin = time.monotonic_ns()
        if args.scan or namespaces:
            if begin >= next_discovery:
                discovered = []
                for path in Path('/proc').glob('[0-9]*/comm'):
                    try:
                        if path.read_text().strip() in KNOWN and (not namespaces or os.readlink(path.parent / 'ns/net') in namespaces):
                            discovered.append(int(path.parent.name))
                    except (FileNotFoundError, ProcessLookupError, PermissionError):
                        pass
                next_discovery = begin + 1_000_000_000
            pids = discovered
        values = [p for pid in pids if (p := process(pid)) is not None]
        # A short-lived native peer may exit before first sample. Keep gap visible.
        if not args.scan and not namespaces and len(values) != len(args.pids):
            continue
        print(json.dumps({'kind': 'sample', 'scheduled_ns': scheduled,
                          'read_begin_ns': begin, 'wall_ns': time.time_ns(),
                          'timestamp_ns': time.monotonic_ns(), 'namespace_owners': owners, 'discovery_interval_ns': 1_000_000_000 if namespaces or args.scan else None,
                          'clock_ticks': os.sysconf('SC_CLK_TCK'), 'processes': values}), flush=True)
        if args.once:
            break
    usage = resource.getrusage(resource.RUSAGE_SELF)
    own = process(os.getpid())
    print(json.dumps({'kind': 'sampler_overhead', 'user_seconds': usage.ru_utime,
                      'system_seconds': usage.ru_stime, 'peak_rss_bytes': own['peak_rss_bytes'] if own else None,
                      'rss_source': 'linux_proc_vm_hwm' if own else 'unavailable', 'rusage_peak_rss_bytes': usage.ru_maxrss * 1024}), flush=True)


if __name__ == '__main__':
    main()
