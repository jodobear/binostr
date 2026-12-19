#!/usr/bin/env python3
"""Prepare and run controlled transport endpoints. Python stdlib only."""
import argparse
import hashlib
import json
import math
import os
import platform
import random
import re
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
import transport_sample

ROOT = Path(__file__).resolve().parents[1]
CONFIG = ROOT / 'transport.toml'
BUILD = ROOT / 'target/transport/build.json'
CODECS = ('json', 'cbor_packed', 'msgpack')
MODES = ('off', 'takeover', 'reset')
CAPTURE_BUFFER_KIB = 16384


def command(args, **kwargs):
    return subprocess.run([str(a) for a in args], cwd=ROOT, check=True, **kwargs)


def output(args):
    return command(args, capture_output=True, text=True).stdout.strip()


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def host_identity():
    cpu = None
    path = Path('/proc/cpuinfo')
    if path.exists():
        cpu = next((line.split(':', 1)[1].strip() for line in path.read_text().splitlines() if line.startswith('model name')), None)
    return {'platform': platform.platform(), 'uname': list(platform.uname()), 'cpu_model': cpu,
            'logical_cpus': os.cpu_count(), 'affinity': sorted(os.sched_getaffinity(0)) if hasattr(os, 'sched_getaffinity') else None}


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
            'rustc': output(['rustc', '-Vv']), 'config_sha256': digest(CONFIG),
            'build_environment': {k: v for k, v in os.environ.items() if k in ('RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_TARGET') or k.startswith('CARGO_PROFILE_RELEASE_')},
            'schema_tools': {name: output([name, '--version']) for name in ('capnp', 'protoc', 'flatc')}}


def save(path, data):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + '.tmp')
    temporary.write_text(json.dumps(data, indent=2, sort_keys=True) + '\n')
    temporary.replace(path)


def case_count(scenario, profile):
    if scenario.startswith('bulk:'):
        return int(scenario.split(':')[1])
    if scenario.startswith('live:') and profile.get('measurement_seconds'):
        rate = int(scenario.split(':')[2]) if len(scenario.split(':')) > 2 else 100
        return max(profile['event_count'], profile['measurement_seconds'] * rate)
    return profile['event_count']


def setup(_args):
    config = tomllib.loads(CONFIG.read_text())
    if os.environ.get('CARGO_BUILD_TARGET'):
        raise ValueError('cross-target builds unsupported by local setup')
    if (config['seed'], config['epoch'], config['max_message_bytes'], config['negentropy_frame_bytes']) != (4776434982410539521, 1700000000, 2097152, 4096):
        raise ValueError('fixed transport profile constants differ from compiled source')
    before = source_identity()
    for name in ('capnp', 'protoc', 'flatc'):
        if re.search(r'\b\d+\.\d+\.\d+\b', before['schema_tools'][name]).group() != config['tools'][name]:
            raise ValueError(f'{name} version differs from configured pin')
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


def handle_termination():
    def interrupted(_signal, _frame):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM, interrupted)


def verify_compression(flows, mode):
    for flow in flows:
        for direction in ('tx', 'rx'):
            value = flow[direction]
            compressed = value['compressed_frames']
            if value['error'] or (mode == 'off' and compressed):
                raise ValueError('wire observer/compression mismatch')
            if mode != 'off' and value['data_messages'] and not compressed:
                raise ValueError('negotiated compression never observed on data messages')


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


def pending_transport(text, port):
    for line in text.splitlines():
        fields = line.split()
        if len(fields) > 3 and any(value.rsplit(':', 1)[-1] == f'{port:04X}' for value in fields[1:3]) and fields[3] not in ('06', '0A'):
            return True
    return False


def capture_start(tool, interface, port, directory):
    stderr = (directory / 'capture.stderr').open('w+')
    direction = 'in' if interface == 'lo' else 'out'
    process = subprocess.Popen([tool, '-n', '-U', '--immediate-mode', '-B', str(CAPTURE_BUFFER_KIB), '-s', '0', '-Q', direction, '-i', interface,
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


def run_cell(binary, codec, mode, count, timeout, directory, tcpdump=None, interface='lo', scenario='publish_fetch', warmup_seconds=0, sampler_script=None):
    directory.mkdir()
    relay = capture = client = sampler = None
    sampler_log = None
    capture_log = None
    result = {'codec': codec, 'compression': mode, 'scenario': scenario, 'event_count': count, 'outcome': 'failed',
              'network': 'loopback', 'network_metrics': {'evidence': 'unavailable', 'reason': 'capture not requested'}}
    with (directory / 'relay.stderr').open('w') as relay_errors:
        try:
            relay = subprocess.Popen([binary, 'relay', '127.0.0.1:0', codec, mode, scenario, str(count), str(warmup_seconds)],
                                     stdout=subprocess.PIPE, stderr=relay_errors, text=True)
            address = read_ready(relay, timeout)
            with (directory / 'client.stderr').open('w') as errors:
                client = subprocess.Popen([str(v) for v in [binary, 'client', f'ws://{address}/', codec, mode, count, scenario, warmup_seconds]],
                                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors, text=True,
                                          env=dict(os.environ, BINOSTR_START_BARRIER='1'))
                read_ready(client, timeout)
                if tcpdump:
                    try:
                        port = int(address.rsplit(':', 1)[1])
                        if warmup_seconds:
                            deadline = time.monotonic() + 30
                            while True:
                                states = {name: Path('/proc/net', name).read_text() for name in ('tcp', 'tcp6')}
                                if not any(pending_transport(text, port) for text in states.values()):
                                    break
                                if time.monotonic() >= deadline:
                                    raise TimeoutError('warm-up TCP teardown did not settle')
                                time.sleep(.01)
                            save(directory / 'warmup-teardown.json', states)
                        capture, capture_log = capture_start(tcpdump, interface, port, directory)
                    except (OSError, ValueError, TimeoutError) as error:
                        result['network_metrics']['reason'] = str(error)
                sampler_log = (directory / 'memory.jsonl').open('w')
                sampler = subprocess.Popen([sys.executable, str(sampler_script or ROOT / 'scripts/transport_sample.py'), '--pids', str(relay.pid), str(client.pid)],
                                           stdout=sampler_log, stderr=subprocess.DEVNULL)
                deadline = time.monotonic() + 5
                while not (directory / 'memory.jsonl').stat().st_size:
                    if sampler.poll() is not None or time.monotonic() > deadline:
                        break
                    time.sleep(.01)
                stdout, _ = client.communicate(input='x', timeout=timeout)
                if client.returncode:
                    raise ValueError(f'client exit {client.returncode}; see client.stderr')
            (directory / 'client.stdout').write_text(stdout)
            result['client'] = json.loads(stdout)
            tail, _ = relay.communicate(timeout=timeout)
            if relay.returncode:
                raise ValueError(f'relay exit {relay.returncode}')
            (directory / 'relay.stdout').write_text(tail)
            result['relay'] = json.loads(tail)
            expected_store = result['client'].get('expected_store')
            if expected_store is not None and result['relay'].get('store') != expected_store:
                raise ValueError('final relay store oracle mismatch')
            if result['client']['outcome'] == 'pending_store_oracle':
                result['client']['outcome'] = 'success'
                result['client']['store_oracle'] = 'relay result after timed transport; sorted ID count/SHA-256 match'
            a, b = result['client']['traffic'], result['relay']['traffic']
            a = a if isinstance(a, list) else [a]
            b = b if isinstance(b, list) else [b]
            remote = {(t['peer_addr'], t['local_addr']): t for t in b}
            mismatches = []
            for client_flow in a:
                server_flow = remote.pop((client_flow['local_addr'], client_flow['peer_addr']))
                if client_flow['tx']['bytes'] != server_flow['rx']['bytes'] or server_flow['tx']['bytes'] != client_flow['rx']['bytes']:
                    mismatches.append({'client': client_flow, 'relay': server_flow})
            if remote or (mismatches and (not scenario.startswith('reconnect') or any(m['client']['local_addr'] != a[0]['local_addr'] for m in mismatches))):
                raise ValueError('endpoint TX/RX totals disagree')
            result['controlled_disconnect_unread_traffic'] = mismatches
            verify_compression(a + b, mode)
            result['tcp_stream_bytes'] = sum(t['tx']['bytes'] for t in a + b)
            result['outcome'] = result['client']['outcome']
        except KeyboardInterrupt:
            result.update(outcome='unavailable', error='interrupted; partial artifacts retained')
            raise
        except (subprocess.SubprocessError, OSError, ValueError, KeyError, TimeoutError) as error:
            result['error'] = str(error)
            result['metrics_unavailable_reason'] = 'endpoint stopped before final counters; partial stdout/stderr and capture retained'
            if isinstance(error, subprocess.TimeoutExpired) and error.output:
                data = error.output.decode(errors='replace') if isinstance(error.output, bytes) else error.output
                (directory / 'client.stdout').write_text(data)
        finally:
            stop(client)
            stop(relay)
            stop(sampler)
            if sampler_log:
                sampler_log.close()
                try:
                    result['memory_sampling'] = transport_sample.totals([directory / 'memory.jsonl'])
                except (OSError, ValueError) as error:
                    result['memory_sampling'] = {'sampled_simultaneous_rss_bytes': None, 'unavailable_reason': str(error)}
            if capture:
                capture.send_signal(signal.SIGINT)
                try:
                    capture.wait(timeout=5)
                    capture_log.close()
                    text = (directory / 'capture.stderr').read_text()
                    if capture.returncode or '0 packets dropped by kernel' not in text:
                        raise ValueError('capture failed or dropped packets')
                    result['network_metrics'] = pcap_totals(directory / 'wire.pcap')
                    if result['outcome'] == 'success' and not scenario.startswith('reconnect') and result['network_metrics']['network_bytes'] < result['tcp_stream_bytes']:
                        raise ValueError('captured bytes smaller than complete TCP stream; accounting/capture invalid')
                    if not result['network_metrics']['packets']:
                        raise ValueError('empty capture; packet metrics unavailable')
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


def compatible_variants(timing, allocation):
    if timing['variant'] != 'timing' or allocation['variant'] != 'allocation':
        raise ValueError('expected timing and allocation variants')
    for key in ('profile', 'host', 'config', 'schedule'):
        if timing[key] != allocation[key]:
            raise ValueError(f'allocation join differs in {key}')
    if timing['prepared']['inputs'] != allocation['prepared']['inputs']:
        raise ValueError('allocation join differs in build inputs')
    for key in ('capture_configuration', 'driver_python'):
        if timing.get(key) != allocation.get(key):
            raise ValueError(f'allocation join differs in {key}')


def matching_pair(current, baseline):
    if current['successful_blocks'] != baseline['successful_blocks']:
        return False
    if current['corpus_id_sha256'] != baseline['corpus_id_sha256']:
        raise ValueError('paired workload fingerprints differ')
    return True


def mark_legacy_rss(row):
    for role in ('client', 'relay'):
        memory = row.get(role, {}).get('resources', {}).get('cpu_memory')
        if memory is not None and 'rss_source' not in memory:
            memory['rusage_peak_rss_bytes'] = memory.get('process_peak_rss_bytes')
            memory.update(process_peak_rss_bytes=None, rss_source='unavailable', rss_unavailable_reason='legacy getrusage peak includes pre-exec launcher history')
    for overhead in row.get('memory_sampling', {}).get('sampler_overhead', []):
        if 'rss_source' not in overhead:
            overhead['rusage_peak_rss_bytes'] = overhead.get('peak_rss_bytes')
            overhead.update(peak_rss_bytes=None, rss_source='unavailable', rss_unavailable_reason='legacy getrusage peak includes pre-exec launcher history')


def join_campaigns(timing, allocation, destination):
    timing, allocation = Path(timing), Path(allocation)
    a = json.loads((timing / 'campaign.json').read_text())
    b = json.loads((allocation / 'campaign.json').read_text())
    compatible_variants(a, b)
    rows = []
    for path in sorted(timing.glob('*/result.json')):
        peer = allocation / path.relative_to(timing)
        if not peer.is_file():
            raise ValueError('allocation cell missing')
        first, second = json.loads(path.read_text()), json.loads(peer.read_text())
        mark_legacy_rss(first)
        mark_legacy_rss(second)
        if (first['outcome'], second['outcome']) != ('success', 'success'):
            rows.append({'cell': path.parent.name, 'outcome': 'unavailable', 'reason': 'failed variant; inspect raw rows'})
            continue
        for role in ('client', 'relay'):
            if not second[role]['resources']['allocation_instrumentation']:
                raise ValueError('allocation artifact lacks instrumentation')
        if first['client']['corpus_id_sha256'] != second['client']['corpus_id_sha256']:
            raise ValueError('allocation cell corpus differs')
        rows.append({'cell': path.parent.name, 'outcome': 'success',
                     'timing': first, 'allocations': {role: second[role]['resources']['rust_allocator'] for role in ('client', 'relay')}})
    save(destination, {'schema_version': 1, 'common_inputs': a['prepared']['inputs'], 'rows': rows,
                       'note': 'allocation executable differs; instrumented timings excluded from primary comparison'})


def report(campaign):
    campaign = Path(campaign)
    manifest = json.loads((campaign / 'campaign.json').read_text())
    rows = [json.loads(path.read_text()) for path in sorted(campaign.glob('*/result.json'))]
    for row in rows:
        mark_legacy_rss(row)
    identities = {}
    for row in rows:
        if row['outcome'] != 'success':
            continue
        client = row['client']
        key = row.get('scenario', 'publish_fetch')
        identity = (client['corpus_id_sha256'], client['seed'], client['event_count'])
        if key in identities and identities[key] != identity:
            raise ValueError('incompatible paired workload identity')
        identities[key] = identity
    groups = {}
    for row in rows:
        key = (row.get('scenario', 'publish_fetch'), row['codec'], row['compression'])
        groups.setdefault(key, []).append(row)
    summaries = []
    for (scenario, codec, mode), runs in sorted(groups.items()):
        good = [r for r in runs if r['outcome'] == 'success']
        entry = {'scenario': scenario, 'codec': codec, 'compression': mode, 'runs': len(runs), 'failed': len(runs) - len(good),
                 'successful_blocks': sorted(r['repetition'] for r in good)}
        if good:
            fingerprints = {r['client']['corpus_id_sha256'] for r in good}
            if len(fingerprints) != 1:
                raise ValueError('incompatible corpus fingerprints')
            entry['corpus_id_sha256'] = next(iter(fingerprints))
            totals = [r['tcp_stream_bytes'] for r in good]
            entry.update(tcp_stream_bytes={'points': totals, 'median': statistics.median(totals),
                                          'min': min(totals), 'max': max(totals)},
                         per_run=[{'p50_ns': percentile(r['client'].get('publish_latency_ns', r['client'].get('live_latency_ns', [])), .50),
                                   'p95_ns': percentile(r['client'].get('publish_latency_ns', r['client'].get('live_latency_ns', [])), .95),
                                   'p99_ns': percentile(r['client'].get('publish_latency_ns', r['client'].get('live_latency_ns', [])), .99),
                                   'latency_samples': len(r['client'].get('publish_latency_ns', r['client'].get('live_latency_ns', []))),
                                   'tail_claim': 'low sample count' if len(r['client'].get('publish_latency_ns', r['client'].get('live_latency_ns', []))) < 1000 else 'descriptive estimate',
                                   'validated_events_per_second': r['client'].get('validated_unique_events', r['client']['validated_deliveries']) * 1e9 / r['client']['measurement_duration_ns']}
                                  for r in good])
        entry['resource_points'] = [{'client': r['client']['resources'], 'relay': r['relay']['resources'],
                                    'network': r['network_metrics'], 'simultaneous_memory': r.get('memory_sampling')} for r in good]
        cpu = []
        rss = {role: [] for role in ('client', 'relay')}
        for r in good:
            values = [r[role]['resources']['cpu_memory'] for role in ('client', 'relay')]
            if all(v is not None for v in values):
                cpu.append(sum(v['user_ns'] + v['system_ns'] for v in values))
            for role, value in zip(('client', 'relay'), values):
                if value is not None and value.get('process_peak_rss_bytes') is not None:
                    rss[role].append(value['process_peak_rss_bytes'])
        entry['cpu_ns_points'] = cpu
        entry['peak_rss_bytes_points'] = rss
        entry['sync_ns_points'] = [r['client']['sync']['sync_duration_ns'] for r in good if 'sync' in r['client']]
        summaries.append(entry)
    by_key = {(r['scenario'], r['codec'], r['compression']): r for r in summaries}
    for entry in summaries:
        scenario, codec, mode = entry['scenario'], entry['codec'], entry['compression']
        hex_case = scenario[:-4] if scenario == 'reconnect:sync:raw' else scenario.replace(':raw', ':hex')
        key = (hex_case, codec, mode) if scenario.endswith(':raw') else (scenario, 'json', mode)
        baseline = by_key.get(key)
        if baseline and baseline.get('tcp_stream_bytes') and entry.get('tcp_stream_bytes') and matching_pair(entry, baseline):
            entry['comparison'] = {'baseline': list(key), 'tcp_byte_savings_percent':
                100 * (1 - entry['tcp_stream_bytes']['median'] / baseline['tcp_stream_bytes']['median'])}
            if manifest['variant'] == 'timing' and entry['cpu_ns_points'] and baseline['cpu_ns_points'] and statistics.median(baseline['cpu_ns_points']) > 0:
                entry['comparison']['cpu_change_percent'] = 100 * (statistics.median(entry['cpu_ns_points']) / statistics.median(baseline['cpu_ns_points']) - 1)
            for role in ('client', 'relay'):
                current = entry['peak_rss_bytes_points'][role]
                base = baseline['peak_rss_bytes_points'][role]
                if current and base and statistics.median(base) > 0:
                    entry['comparison'][role + '_peak_rss_change_percent'] = 100 * (statistics.median(current) / statistics.median(base) - 1)
            for field, name in ([('p95_ns', 'p95_latency'), ('validated_events_per_second', 'validated_throughput')] if manifest['variant'] == 'timing' else []):
                current = [r[field] for r in entry['per_run'] if r[field] is not None]
                base = [r[field] for r in baseline['per_run'] if r[field] is not None]
                if current and base and statistics.median(base) > 0:
                    entry['comparison'][name + '_change_percent'] = 100 * (statistics.median(current) / statistics.median(base) - 1)
            if manifest['variant'] == 'timing' and entry['sync_ns_points'] and baseline['sync_ns_points']:
                entry['comparison']['sync_time_change_percent'] = 100 * (statistics.median(entry['sync_ns_points']) / statistics.median(baseline['sync_ns_points']) - 1)
        plain = by_key.get((scenario, 'json', 'off'))
        if plain and plain.get('tcp_stream_bytes') and entry.get('tcp_stream_bytes') and matching_pair(entry, plain):
            entry['uncompressed_json_tcp_savings_percent'] = 100 * (1 - entry['tcp_stream_bytes']['median'] / plain['tcp_stream_bytes']['median'])

    actual_cells = {(r.get('repetition', 0), r.get('scenario', 'publish_fetch'), r['codec'], r['compression']) for r in rows}
    expected_cells = {tuple(cell) for cell in manifest['schedule']}
    complete = actual_cells == expected_cells and len(rows) == len(actual_cells) and all(r['outcome'] == 'success' for r in rows)
    data = {'schema_version': 1, 'scope': 'controlled loopback workload suite; publication/network gates reported separately',
            'profile': manifest['profile'], 'variant': manifest['variant'], 'basic_matrix_complete': complete, 'publication_complete': False,
            'metric_coverage': {'packet_cells_measured': sum(r.get('network_metrics', {}).get('evidence') == 'measured' for r in rows),
                                'simultaneous_rss_cells_sampled': sum(r.get('memory_sampling', {}).get('sampled_simultaneous_rss_bytes') is not None for r in rows)},
            'rows': summaries}
    save(campaign / 'report.json', data)
    lines = ['# Controlled transport comparison', '', data['scope'], '',
             f"Profile {manifest['profile']}; variant {manifest['variant']}. Allocation-variant timings diagnostic only.", '',
             f"Declared cells {len(expected_cells)}. Successful {sum(r['outcome'] == 'success' for r in rows)}. Failed/missing {len(expected_cells) - sum(r['outcome'] == 'success' for r in rows)}.", '',
             '| Case | Codec | PMD | TCP bytes median [min, max] | Byte savings % | CPU change % |', '|---|---|---|---:|---:|---:|']
    primary = {'mixed', 'sync:90:hex', 'sync:90:raw'}
    selected = [r for r in summaries if r['scenario'] in primary]
    if not selected:
        selected = summaries[:18]
    for r in selected:
        v = r.get('tcp_stream_bytes')
        value = f'{v["median"]:g} [{v["min"]}, {v["max"]}]' if v else 'unavailable'
        comparison = r.get('comparison', {})
        savings = comparison.get('tcp_byte_savings_percent')
        cpu = comparison.get('cpu_change_percent')
        savings = f'{savings:.1f}' if savings is not None else 'unavailable'
        cpu = f'{cpu:.1f}' if cpu is not None else 'unavailable'
        lines.append(f'| {r["scenario"]} | {r["codec"]} | {r["compression"]} | {value} | {savings} | {cpu} |')
    regressions = sorted([r for r in summaries if r.get('comparison', {}).get('cpu_change_percent', 0) > 0 and r['codec'] != 'json'], key=lambda r: r['comparison']['cpu_change_percent'], reverse=True)[:5]
    if regressions:
        lines += ['', 'Largest observed CPU increases; descriptive, no significance claim.', '', '| Case | Codec | PMD | CPU increase % |', '|---|---|---|---:|']
        lines += [f'| {r["scenario"]} | {r["codec"]} | {r["compression"]} | {r["comparison"]["cpu_change_percent"]:.1f} |' for r in regressions]
    lines += ['', 'Binary/hex compares matching JSON. Raw compares same-codec hex. Negative savings retained.',
              'Per-run publish/live p50/p95/p99, sample counts, CPU/RSS, allocation availability, packet metrics and failures in JSON.',
              'Repetition points/median/range are descriptive. Smoke has no publication ranking. External campaigns separate.']
    (campaign / 'report.md').write_text('\n'.join(lines) + '\n')
    print(campaign / 'report.md')
    return data


def run(args):
    config = tomllib.loads(CONFIG.read_text())
    profile = config['profiles'][args.profile]
    scenarios = args.scenario or profile.get('scenarios', ['publish_fetch'])
    cells = []
    for rep in range(args.repetitions or profile['repetitions']):
        block = [(rep, scenario, codec, mode) for scenario in scenarios for codec in CODECS for mode in MODES
                 if not (scenario.endswith(':raw') and codec == 'json')]
        random.Random(config['seed'] ^ rep).shuffle(block)
        cells.extend(block)
    if args.repetitions is not None and args.repetitions < 1:
        raise ValueError('repetitions must be positive')
    if args.dry_run:
        warmup = profile.get('warmup_seconds', 0)
        lower_seconds = len(cells) * warmup + sum(case_count(s, profile) / (int(s.split(':')[2]) if len(s.split(':')) > 2 else 100) for _, s, _, _ in cells if s.startswith('live:'))
        estimate = len(cells) * 8192 + sum(case_count(s, profile) * 128 * (int(s.split(':')[1]) if s.startswith('live:') else 1) for _, s, _, _ in cells)
        print(json.dumps({'cells': len(cells), 'profile': args.profile, 'scope': 'loopback; external network/peer campaigns separate',
                          'lower_bound_seconds': lower_seconds, 'estimated_sample_artifact_bytes': estimate,
                          'cases': {s: case_count(s, profile) for s in scenarios},
                          'unsupported': 'JSON/raw omitted by protocol profile'}, indent=2))
        return
    if args.profile == 'publication' and args.scenario:
        raise ValueError('publication uses declared complete loopback suite; use smoke for case subsets')
    if 'BINOSTR_NEG_TRANSCRIPT' in os.environ:
        raise ValueError('diagnostic NEG transcript must be disabled for campaigns')
    prepared = json.loads(BUILD.read_text())
    if prepared['inputs'] != source_identity():
        raise ValueError('build inputs changed; run setup first')
    if args.profile == 'publication' and prepared['inputs']['dirty']:
        raise ValueError('publication requires clean committed source')
    variant = prepared['variants'][args.variant]
    if digest(variant['binary']) != variant['sha256']:
        raise ValueError('prepared binary changed')
    campaign = Path(args.campaign).resolve()
    campaign.mkdir(parents=True, exist_ok=False)
    binary = campaign / 'transport_bench'
    shutil.copy2(variant['binary'], binary)
    if digest(binary) != variant['sha256']:
        raise ValueError('prepared binary changed while copying')
    sampler_script = campaign / 'transport_sample.py'
    shutil.copyfile(ROOT / 'scripts/transport_sample.py', sampler_script)
    capture = None
    if args.tcpdump:
        args.tcpdump = shutil.which(args.tcpdump)
        if args.tcpdump is None:
            raise ValueError('capture executable unavailable')
        args.tcpdump = str(Path(args.tcpdump).resolve())
        capture = {'executable': args.tcpdump, 'sha256': digest(args.tcpdump), 'interface': args.interface,
                   'buffer_kib': CAPTURE_BUFFER_KIB, 'snaplen': 0, 'immediate_mode': True,
                   'scope': 'after fixtures, warm-up and warm-up TCP teardown; measured connections only'}
        shutil.copyfile(args.tcpdump, campaign / 'capture-tool')
    manifest = {'schema_version': 1, 'profile': args.profile, 'variant': args.variant,
                'command': [sys.executable, *sys.argv], 'driver_python': sys.version, 'capture_configuration': capture,
                'executed_binary': str(binary), 'sampler_sha256': digest(sampler_script),
                'prepared': prepared, 'host': host_identity(),
                'config': config, 'expected_cells': len(cells), 'schedule': cells,
                'host_conditions': {'load_average_before': list(os.getloadavg()), 'power_thermal_control': 'uncontrolled; shared host; descriptive results only'},
                'unsupported': 'JSON/raw; stock takeover recorded in separate reference campaign'}
    save(campaign / 'campaign.json', manifest)
    for rep, scenario, codec, mode in cells:
        value = run_cell(binary, codec, mode, case_count(scenario, profile), profile['timeout_seconds'],
                         campaign / f'{rep:02}-{scenario}-{codec}-{mode}', args.tcpdump, args.interface, scenario, profile.get('warmup_seconds', 0), sampler_script)
        value['repetition'] = rep
        save(campaign / f'{rep:02}-{scenario}-{codec}-{mode}' / 'result.json', value)
        print(f'{rep} {scenario} {codec} {mode}: {value["outcome"]}', flush=True)
    result = report(campaign)
    if capture and digest(args.tcpdump) != capture['sha256']:
        raise ValueError('capture executable changed during campaign')
    if not result['basic_matrix_complete']:
        raise ValueError('campaign has failed or missing cells')


def main():
    handle_termination()
    parser = argparse.ArgumentParser(description=__doc__)
    subs = parser.add_subparsers(dest='action', required=True)
    subs.add_parser('doctor')
    subs.add_parser('setup')
    r = subs.add_parser('run')
    r.add_argument('--profile', choices=('smoke', 'publication'), default='smoke')
    r.add_argument('--variant', choices=('timing', 'allocation'), default='timing')
    r.add_argument('--campaign', default='target/transport/smoke')
    r.add_argument('--dry-run', action='store_true')
    r.add_argument('--repetitions', type=int, help='predeclare independent paired blocks')
    r.add_argument('--scenario', action='append', help='explicit finite case, repeatable')
    r.add_argument('--tcpdump', help='capture executable; requires packet capture privileges')
    r.add_argument('--interface', default='lo')
    j = subs.add_parser('join')
    j.add_argument('--timing', required=True)
    j.add_argument('--allocation', required=True)
    j.add_argument('--output', required=True)
    p = subs.add_parser('report')
    p.add_argument('--campaign', required=True)
    args = parser.parse_args()
    try:
        if args.action == 'join':
            join_campaigns(args.timing, args.allocation, args.output)
        elif args.action == 'report':
            report(args.campaign)
        else:
            {'doctor': doctor, 'setup': setup, 'run': run}[args.action](args)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f'{error}\n')


if __name__ == '__main__':
    main()
