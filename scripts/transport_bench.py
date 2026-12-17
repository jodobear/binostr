#!/usr/bin/env python3
"""Prepare and run controlled transport endpoints. Python stdlib only."""
import argparse
import hashlib
import json
import math
import os
import platform
import random
import selectors
import shutil
import signal
import statistics
import struct
import subprocess
import sys
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CONFIG = ROOT / 'transport.toml'
BUILD = ROOT / 'target/transport/build.json'
CODECS = ('json', 'cbor_packed', 'msgpack')
MODES = ('off', 'takeover', 'reset')


def command(args, **kwargs):
    return subprocess.run([str(a) for a in args], cwd=ROOT, check=True, **kwargs)


def output(args):
    return command(args, capture_output=True, text=True).stdout.strip()


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def source_identity():
    names = output(['git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard']).split('\0')
    h = hashlib.sha256()
    for name in sorted(set(names)):
        path = ROOT / name
        if path.is_file():
            h.update(name.encode() + b'\0' + path.read_bytes() + b'\0')
    return {'revision': output(['git', 'rev-parse', 'HEAD']),
            'dirty': bool(output(['git', 'status', '--porcelain'])),
            'source_sha256': h.hexdigest(), 'lock_sha256': digest(ROOT / 'Cargo.lock'),
            'rustc': output(['rustc', '-Vv']), 'config_sha256': digest(CONFIG)}


def save(path, data):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + '.tmp')
    temporary.write_text(json.dumps(data, indent=2, sort_keys=True) + '\n')
    temporary.replace(path)


def setup(_args):
    before = source_identity()
    variants = {}
    for variant, flags, target in [('timing', [], ROOT / 'target'),
                                   ('allocation', ['--features', 'allocation-instrumentation'],
                                    ROOT / 'target/transport-alloc')]:
        command(['cargo', 'build', '--release', '--locked', '--example', 'transport_bench',
                 '--target-dir', target, *flags])
        binary = target / 'release/examples/transport_bench'
        variants[variant] = {'binary': str(binary), 'sha256': digest(binary)}
    if before != source_identity():
        raise ValueError('source changed during build; rerun setup')
    save(BUILD, {'schema_version': 1, 'inputs': before, 'variants': variants})
    print(BUILD)


def doctor(_args):
    config = tomllib.loads(CONFIG.read_text())
    tools = {name: shutil.which(name) for name in ('cargo', 'capnp', 'protoc', 'flatc', 'docker', 'tcpdump', 'tc')}
    print(json.dumps({'tools': tools, 'pins': config['external'], 'build_prepared': BUILD.exists(),
                      'network_namespace': os.readlink('/proc/self/ns/net') if Path('/proc/self/ns/net').exists() else None,
                      'note': 'Docker-host capture may use another namespace; missing packet metrics remain unavailable.'}, indent=2))


def read_ready(process, timeout):
    with selectors.DefaultSelector() as selector:
        selector.register(process.stdout, selectors.EVENT_READ)
        if not selector.select(timeout):
            raise TimeoutError('relay readiness timeout')
        line = process.stdout.readline()
    value = json.loads(line)
    if not value.get('ready'):
        raise ValueError(f'invalid relay readiness: {line!r}')
    return value['ready']


def stop(process):
    if process and process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def pcap_totals(path):
    """One capture, one canonical interface/direction. Counts original L2 lengths."""
    data = Path(path).read_bytes()
    if len(data) < 24:
        raise ValueError('short pcap header')
    endian = {b'\xd4\xc3\xb2\xa1': '<', b'\xa1\xb2\xc3\xd4': '>',
              b'\x4d\x3c\xb2\xa1': '<', b'\xa1\xb2\x3c\x4d': '>'}.get(data[:4])
    if endian is None:
        raise ValueError('unsupported capture format; use classic pcap')
    major, minor, _, _, snaplen, linktype = struct.unpack(endian + 'HHIIII', data[4:24])
    if (major, minor) != (2, 4) or linktype not in (1, 12, 101, 113, 276):
        raise ValueError('unsupported pcap version/link layer')
    offset = 24
    packets = total = 0
    while offset < len(data):
        if len(data) - offset < 16:
            raise ValueError('short packet record')
        _, _, captured, original = struct.unpack(endian + 'IIII', data[offset:offset + 16])
        offset += 16
        if captured != original or captured > snaplen or captured > 16 << 20 or offset + captured > len(data):
            raise ValueError('truncated or invalid capture')
        packets += 1
        total += original
        offset += captured
    return {'evidence': 'measured', 'network_bytes': total, 'packets': packets,
            'layer': f'pcap original length, linktype {linktype}', 'snaplen': snaplen}


def capture_start(tool, interface, port, directory):
    stderr = (directory / 'capture.stderr').open('w+')
    direction = 'in' if interface == 'lo' else 'out'
    process = subprocess.Popen([tool, '-n', '-U', '--immediate-mode', '-s', '0', '-Q', direction, '-i', interface,
                                '-w', str(directory / 'wire.pcap'), 'tcp', 'port', str(port)],
                               stdout=subprocess.DEVNULL, stderr=stderr)
    # tcpdump readiness is emitted on stderr before packets can be measured.
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        if process.poll() is not None:
            stderr.seek(0)
            error = stderr.read()
            stderr.close()
            raise ValueError(error)
        if 'listening on' in (directory / 'capture.stderr').read_text():
            return process, stderr
        time.sleep(0.01)
    stop(process)
    stderr.close()
    raise TimeoutError('tcpdump readiness timeout')


def run_cell(binary, codec, mode, count, timeout, directory, tcpdump=None, interface='lo', scenario='publish_fetch'):
    directory.mkdir()
    relay = capture = None
    capture_log = None
    result = {'codec': codec, 'compression': mode, 'scenario': scenario, 'event_count': count, 'outcome': 'failed',
              'network': 'loopback', 'network_metrics': {'evidence': 'unavailable', 'reason': 'capture not requested'}}
    with (directory / 'relay.stderr').open('w') as relay_errors:
        try:
            relay = subprocess.Popen([binary, 'relay', '127.0.0.1:0', codec, mode, scenario, str(count)],
                                     stdout=subprocess.PIPE, stderr=relay_errors, text=True)
            address = read_ready(relay, timeout)
            if tcpdump:
                try:
                    capture, capture_log = capture_start(tcpdump, interface, address.rsplit(':', 1)[1], directory)
                except (ValueError, TimeoutError) as error:
                    result['network_metrics']['reason'] = str(error)
            with (directory / 'client.stderr').open('w') as errors:
                client = command([binary, 'client', f'ws://{address}/', codec, mode, count, scenario],
                                 capture_output=False, stdout=subprocess.PIPE, stderr=errors,
                                 text=True, timeout=timeout)
            result['client'] = json.loads(client.stdout)
            tail, _ = relay.communicate(timeout=timeout)
            if relay.returncode:
                raise ValueError(f'relay exit {relay.returncode}')
            result['relay'] = json.loads(tail)
            a, b = result['client']['traffic'], result['relay']['traffic']
            if a['tx']['bytes'] != b['rx']['bytes'] or b['tx']['bytes'] != a['rx']['bytes']:
                raise ValueError('endpoint TX/RX totals disagree')
            if any(d['error'] for t in (a, b) for d in (t['tx'], t['rx'])):
                raise ValueError('wire observer error')
            result['tcp_stream_bytes'] = a['tx']['bytes'] + b['tx']['bytes']
            result['outcome'] = 'success'
        except (subprocess.SubprocessError, OSError, ValueError, TimeoutError) as error:
            result['error'] = str(error)
        finally:
            stop(relay)
            if capture:
                capture.send_signal(signal.SIGINT)
                try:
                    capture.wait(timeout=5)
                    capture_log.close()
                    text = (directory / 'capture.stderr').read_text()
                    if capture.returncode or '0 packets dropped by kernel' not in text:
                        raise ValueError('capture failed or dropped packets')
                    result['network_metrics'] = pcap_totals(directory / 'wire.pcap')
                    if not result['network_metrics']['packets']:
                        raise ValueError('empty capture despite successful TCP exchange')
                    result['network_metrics']['interface'] = interface
                    result['network_metrics']['direction'] = 'in, both loopback flow directions once' if interface == 'lo' else 'out'
                except (ValueError, subprocess.TimeoutExpired) as error:
                    stop(capture)
                    result['network_metrics'] = {'evidence': 'unavailable', 'reason': str(error)}
            if relay and relay.stdout:
                relay.stdout.close()
    save(directory / 'result.json', result)
    return result


def percentile(samples, fraction):
    return sorted(samples)[max(0, math.ceil(len(samples) * fraction) - 1)] if samples else None


def report(campaign):
    campaign = Path(campaign)
    manifest = json.loads((campaign / 'campaign.json').read_text())
    rows = [json.loads(path.read_text()) for path in sorted(campaign.glob('*/result.json'))]
    groups = {}
    for row in rows:
        key = (row.get('scenario', 'publish_fetch'), row['codec'], row['compression'])
        groups.setdefault(key, []).append(row)
    summaries = []
    for (scenario, codec, mode), runs in sorted(groups.items()):
        good = [r for r in runs if r['outcome'] == 'success']
        entry = {'scenario': scenario, 'codec': codec, 'compression': mode, 'runs': len(runs), 'failed': len(runs) - len(good)}
        if good:
            fingerprints = {r['client']['corpus_id_sha256'] for r in good}
            if len(fingerprints) != 1:
                raise ValueError('incompatible corpus fingerprints')
            totals = [r['tcp_stream_bytes'] for r in good]
            entry.update(tcp_stream_bytes={'points': totals, 'median': statistics.median(totals),
                                          'min': min(totals), 'max': max(totals)},
                         per_run=[{'p50_ns': percentile(r['client'].get('publish_latency_ns', []), .50),
                                   'p95_ns': percentile(r['client'].get('publish_latency_ns', []), .95),
                                   'p99_ns': percentile(r['client'].get('publish_latency_ns', []), .99),
                                   'latency_samples': len(r['client'].get('publish_latency_ns', [])),
                                   'tail_claim': 'low sample count' if len(r['client'].get('publish_latency_ns', [])) < 1000 else 'descriptive estimate',
                                   'validated_events_per_second': r['client']['validated_deliveries'] * 1e9 / r['client'].get('fetch_duration_ns', r['client']['measurement_duration_ns'])}
                                  for r in good])
        summaries.append(entry)
    complete = len(rows) == manifest['expected_cells'] and all(r['outcome'] == 'success' for r in rows)
    data = {'schema_version': 1, 'scope': 'publish/fetch loopback only; full transport plan pending',
            'profile': manifest['profile'], 'basic_matrix_complete': complete, 'publication_complete': False,
            'rows': summaries}
    save(campaign / 'report.json', data)
    lines = ['# Controlled transport smoke', '', data['scope'], '',
             '| Scenario | Codec | PMD | Runs / failed | TCP bytes median [min, max] |', '|---|---|---|---:|---:|']
    for r in summaries:
        v = r.get('tcp_stream_bytes')
        value = f'{v["median"]:g} [{v["min"]}, {v["max"]}]' if v else 'unavailable'
        lines.append(f'| {r["scenario"]} | {r["codec"]} | {r["compression"]} | {r["runs"]} / {r["failed"]} | {value} |')
    lines += ['', 'CPU, RSS, allocation availability and raw latency samples retained in per-cell JSON.',
              'Smoke timings have no publication ranking. Missing full workload/FIPS gates remain open.']
    (campaign / 'report.md').write_text('\n'.join(lines) + '\n')
    print(campaign / 'report.md')
    return data


def run(args):
    config = tomllib.loads(CONFIG.read_text())
    profile = config['profiles'][args.profile]
    scenarios = args.scenario or profile.get('scenarios', ['publish_fetch'])
    cells = [(rep, scenario, codec, mode) for rep in range(profile['repetitions']) for scenario in scenarios
             for codec in CODECS for mode in MODES if not (scenario.endswith(':raw') and codec == 'json')]
    random.Random(config['seed']).shuffle(cells)
    if args.dry_run:
        print(json.dumps({'cells': len(cells), 'profile': args.profile,
                          'status': 'basic publish/fetch subset; remaining workload gates unavailable',
                          'max_endpoint_seconds': len(cells) * 2 * profile['timeout_seconds']}, indent=2))
        return
    if args.profile == 'publication':
        raise ValueError('publication blocked: workload, external-peer and network gates incomplete')
    prepared = json.loads(BUILD.read_text())
    if prepared['inputs'] != source_identity():
        raise ValueError('build inputs changed; run setup first')
    variant = prepared['variants'][args.variant]
    if digest(variant['binary']) != variant['sha256']:
        raise ValueError('prepared binary changed')
    campaign = Path(args.campaign).resolve()
    campaign.mkdir(parents=True, exist_ok=False)
    manifest = {'schema_version': 1, 'profile': args.profile, 'variant': args.variant,
                'prepared': prepared, 'host': {'platform': platform.platform(), 'uname': list(platform.uname())},
                'config': config, 'expected_cells': len(cells), 'schedule': cells}
    save(campaign / 'campaign.json', manifest)
    for rep, scenario, codec, mode in cells:
        value = run_cell(variant['binary'], codec, mode, profile['event_count'], profile['timeout_seconds'],
                         campaign / f'{rep:02}-{scenario}-{codec}-{mode}', args.tcpdump, args.interface, scenario)
        print(f'{rep} {scenario} {codec} {mode}: {value["outcome"]}', flush=True)
    result = report(campaign)
    if not result['basic_matrix_complete']:
        raise ValueError('campaign has failed or missing cells')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    subs = parser.add_subparsers(dest='action', required=True)
    subs.add_parser('doctor')
    subs.add_parser('setup')
    r = subs.add_parser('run')
    r.add_argument('--profile', choices=('smoke', 'publication'), default='smoke')
    r.add_argument('--variant', choices=('timing', 'allocation'), default='timing')
    r.add_argument('--campaign', default='target/transport/smoke')
    r.add_argument('--dry-run', action='store_true')
    r.add_argument('--scenario', action='append', help='explicit finite case, repeatable')
    r.add_argument('--tcpdump', help='capture executable; requires packet capture privileges')
    r.add_argument('--interface', default='lo')
    p = subs.add_parser('report')
    p.add_argument('--campaign', required=True)
    args = parser.parse_args()
    try:
        if args.action == 'report':
            report(args.campaign)
        else:
            {'doctor': doctor, 'setup': setup, 'run': run}[args.action](args)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f'{error}\n')


if __name__ == '__main__':
    main()
