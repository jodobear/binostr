#!/usr/bin/env python3
"""Independent stock-strfry JSON reference. Run-owned database per cell."""
import argparse
import json
import os
import subprocess
import time
import tomllib
import uuid
from pathlib import Path

import transport_bench as bench


def out(args, **kwargs):
    return subprocess.run([str(a) for a in args], check=True, capture_output=True, text=True, **kwargs).stdout.strip()


def run(args):
    root = Path(args.campaign).resolve()
    root.mkdir(parents=True, exist_ok=False)
    config = tomllib.loads(bench.CONFIG.read_text())
    checkout = Path(args.checkout).resolve()
    pin = config['external']['strfry']
    if out(['git', '-C', checkout, 'rev-parse', 'HEAD']) != pin['revision'] or out(['git', '-C', checkout, 'status', '--porcelain', '--untracked-files=no']):
        raise ValueError('stock-strfry checkout must be clean at configured pin')
    if out(['git', '-C', checkout / 'external/negentropy', 'rev-parse', 'HEAD']) != pin['negentropy_revision']:
        raise ValueError('stock-strfry Negentropy submodule mismatch')
    for image in (args.image, args.tools_image):
        if not image.startswith('sha256:') or out(['docker', 'image', 'inspect', image, '--format', '{{.Id}}']) != image:
            raise ValueError('pass immutable image IDs')
    bench.save(root / 'baseline.json', {'peer': 'stock_strfry', 'pin': pin, 'image': args.image,
                                      'binostr_revision': out(['git', '-C', bench.ROOT, 'rev-parse', 'HEAD']), 'binostr_dirty': bool(out(['git', '-C', bench.ROOT, 'status', '--porcelain'])),
                                      'host': bench.host_identity(), 'parameters': vars(args), 'driver_sha256': bench.digest(__file__),
                                      'tools_image': args.tools_image, 'endpoint_sha256': bench.digest(args.binary),
                                      'differences': ['LMDB persistence and stock indexes/caches', 'import verifies ID/signatures, skips time checks',
                                                      'AUTH capability enabled only in auth_count; read restrictions disabled for public subset'],
                                      'allocations': None, 'allocation_reason': 'native allocator not instrumented'})
    baseline = json.loads((root / 'baseline.json').read_text())
    baseline['negentropy_reply_frame_budget_bytes'] = 500000
    baseline['controlled_client_frame_limit_bytes'] = 4096
    baseline['sync_limit'] = 'stock large replies may exceed controlled client profile; no stock patch'
    baseline['clock_ticks_per_second'] = os.sysconf('SC_CLK_TCK')
    bench.save(root / 'baseline.json', baseline)
    rows = []
    for repetition in range(args.repetitions):
        for scenario in args.scenario:
            for mode in bench.MODES:
                directory = root / f'{repetition:02}-{scenario.replace(":", "-")}-{mode}'
                directory.mkdir()
                (directory / 'db').mkdir()
                name = 'binostr-strfry-' + uuid.uuid4().hex[:10]
                options = ['--set=db=/runbench/db', '--set=dbParams.mapsize=1073741824', '--set=relay.bind=::', '--set=relay.port=18777',
                           '--set=events.rejectEventsOlderThanSeconds=315576000', '--set=relay.maxFilterLimit=50000',
                           '--set=relay.auth.enabled=' + ('true' if scenario == 'auth_count' else 'false'),
                           '--set=relay.auth.serviceUrl=ws://localhost:18777/', '--set=relay.auth.restrictedReadKinds=4,1059',
                           '--set=relay.auth.restrictReadToInvolvedPubkey=false',
                           '--set=relay.compression.enabled=' + ('false' if mode == 'off' else 'true'),
                           '--set=relay.compression.slidingWindow=' + ('true' if mode == 'takeover' else 'false')]
                row = {'peer': 'stock_strfry', 'codec': 'json', 'compression': mode, 'scenario': scenario, 'outcome': 'failed'}
                try:
                    mount = f'{directory}:/runbench'
                    if scenario.startswith('sync:'):
                        fixture = out([args.binary, 'fixtures', args.count, scenario]) + '\n'
                        (directory / 'preload.jsonl').write_text(fixture)
                        with (directory / 'import.log').open('w') as log:
                            subprocess.run(['docker', 'run', '--rm', '-i', '--user', '0', '--network', 'none', '-v', mount,
                                            args.image, *options, 'import', '--show-rejected'], input=fixture, text=True,
                                           stdout=log, stderr=subprocess.STDOUT, check=True, timeout=60)
                    out(['docker', 'run', '-d', '--name', name, '--user', '0', '--network', 'none',
                         '--sysctl', 'net.ipv6.conf.all.disable_ipv6=0', '-v', mount, args.image, *options, 'relay'])
                    deadline = time.monotonic() + 15
                    while 'Listening' not in out(['docker', 'logs', name]) + out(['docker', 'logs', name, '--tail', '30']):
                        # strfry logs to stderr; use kernel socket state as readiness proof.
                        state = out(['docker', 'exec', name, 'cat', '/proc/net/tcp6'])
                        if ':4959 ' in state:  # 18777 in hexadecimal.
                            break
                        if time.monotonic() > deadline:
                            raise TimeoutError('stock-strfry IPv6 readiness timeout')
                        time.sleep(.05)
                    before = out(['docker', 'exec', name, 'cat', '/proc/1/stat'])
                    command = ['docker', 'run', '--rm', '--name', name + '-client', '--network', 'container:' + name, '-v', f'{Path(args.binary).resolve()}:/bench:ro',
                               '--entrypoint', '/bench', args.tools_image, 'client', 'ws://localhost:18777/', 'json', mode, str(args.count), scenario]
                    with (directory / 'client.stderr').open('w') as log:
                        client = subprocess.run(command, text=True, stdout=subprocess.PIPE, stderr=log, timeout=args.timeout)
                    after = out(['docker', 'exec', name, 'cat', '/proc/1/stat'])
                    row.update(strfry_stat_before=before, strfry_stat_after=after,
                               strfry_status=out(['docker', 'exec', name, 'cat', '/proc/1/status']))
                    a, b = [text.rsplit(')', 1)[1].split() for text in (before, after)]
                    ticks = baseline['clock_ticks_per_second']
                    row['strfry_resources'] = {
                        'user_ns': (int(b[11]) - int(a[11])) * 10**9 // ticks,
                        'system_ns': (int(b[12]) - int(a[12])) * 10**9 // ticks,
                        'cpu_resolution_ns': 10**9 // ticks,
                        'peak_rss_bytes': next((int(line.split()[1]) * 1024 for line in row['strfry_status'].splitlines() if line.startswith('VmHWM:')), None),
                        'scope': 'CPU before client container launch through exit; RSS lifetime includes setup'}
                    if client.returncode:
                        text = (directory / 'client.stderr').read_text()
                        row.update(error=text, outcome='unsupported' if 'negotiat' in text else 'failed')
                    else:
                        row.update(client=json.loads(client.stdout), outcome='success', evidence='measured')
                        bench.verify_compression([row['client']['traffic']], mode)
                        exported = out(['docker', 'exec', name, '/app/strfry', *options, 'scan', '{}'])
                        (directory / 'final-store.jsonl').write_text(exported + '\n')
                        ids = sorted({json.loads(line)['id'] for line in exported.splitlines() if line.strip()})
                        import hashlib
                        summary = {'events': len(ids), 'id_set_sha256': hashlib.sha256(b''.join(bytes.fromhex(v) for v in ids)).hexdigest()}
                        if summary != row['client'].get('expected_store'):
                            raise ValueError('independent stock-strfry final-store scan mismatch')
                        row['store_oracle'] = summary
                        row['client']['outcome'] = 'success'
                    logs = subprocess.run(['docker', 'logs', name], capture_output=True, text=True)
                    (directory / 'strfry.log').write_text(logs.stdout + logs.stderr)
                except KeyboardInterrupt:
                    row.update(outcome='unavailable', error='interrupted; partial artifacts retained')
                    raise
                except (OSError, ValueError, subprocess.SubprocessError, TimeoutError) as error:
                    row['error'] = str(error)
                    row['outcome'] = 'failed'
                finally:
                    logs = subprocess.run(['docker', 'logs', name], capture_output=True, text=True)
                    (directory / 'strfry.log').write_text(logs.stdout + logs.stderr)
                    subprocess.run(['docker', 'rm', '-f', name + '-client', name], capture_output=True)
                    bench.save(directory / 'result.json', row)
                rows.append(row)
                print(scenario, mode, row['outcome'], row.get('error', '').strip(), flush=True)
    bench.save(root / 'summary.json', {'cells': len(rows), 'success': sum(r['outcome'] == 'success' for r in rows),
                                     'unsupported': sum(r['outcome'] == 'unsupported' for r in rows), 'peer': 'stock_strfry'})
    if any(row['outcome'] == 'failed' for row in rows):
        raise ValueError('stock-strfry reference has failed cells')


def main():
    bench.handle_termination()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--checkout', required=True)
    parser.add_argument('--image', required=True)
    parser.add_argument('--tools-image', required=True)
    parser.add_argument('--binary', default=str(bench.ROOT / 'target/release/examples/transport_bench'))
    parser.add_argument('--campaign', required=True)
    parser.add_argument('--count', type=int, default=16)
    parser.add_argument('--repetitions', type=int, default=1)
    parser.add_argument('--timeout', type=int, default=120)
    parser.add_argument('--scenario', nargs='+', default=['publish_fetch', 'auth_count', 'sync:90:hex'])
    run(parser.parse_args())


if __name__ == '__main__':
    main()
