#!/usr/bin/env python3
"""Verify retained evidence before publishing descriptive transport results."""
import argparse
import collections
import hashlib
import json
from pathlib import Path


def read(path):
    return json.loads(path.read_text())


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify_file(path, expected):
    require(path.stat().st_size == expected['bytes'], f'size changed: {path}')
    with path.open('rb') as stream:
        actual = hashlib.file_digest(stream, 'sha256').hexdigest()
    require(actual == expected['sha256'], f'hash changed: {path}')


def native_key(row):
    return row['repetition'], row['scenario'], row['codec'], row['compression']


def network_key(row):
    return row.get('hops', row.get('direct_links')), row['codec'], row['compression'], row['repetition'], row['scenario']


def verify(root, checks, raw_root=None):
    checkpoint = read(root / 'checkpoint.json')
    original_root = Path(checkpoint['reports'][0]['source']).parent

    def retained(path):
        path = Path(path)
        return Path(raw_root) / path.relative_to(original_root) if raw_root else path

    reports = {}
    verified_files = 0
    for entry in checkpoint['reports']:
        exported = root / entry['report']
        evidence = read(exported / 'evidence.json')
        require(evidence['retained_source'] == entry['source'], 'retained source differs')
        source = retained(evidence['retained_source'])
        for item in evidence['files']:
            verify_file(source / item['path'], item)
            if '/' not in item['path'] and (exported / item['path']).is_file():
                if item['path'].endswith('.json'):
                    actual = json.dumps(read(exported / item['path']), sort_keys=True)
                    expected = json.dumps(read(source / item['path']), sort_keys=True)
                    require(actual == expected, f'exported JSON changed: {exported / item["path"]}')
                else:
                    verify_file(exported / item['path'], item)
            verified_files += 1
        rows = [read(p) for p in sorted(source.glob('*/result.json'))]
        counts = dict(collections.Counter(r['outcome'] for r in rows))
        require(counts == evidence['outcomes'] == entry['outcomes'], 'outcome counts differ')
        reports[entry['report']] = source, rows
    failures, missing_packets = [], []
    for name in ('publication-timing', 'publication-allocation'):
        source, rows = reports[name]
        manifest = read(source / 'campaign.json')
        keys = [native_key(r) for r in rows]
        require(len(keys) == len(set(keys)) == 909, 'native duplicate/missing cell')
        require(set(keys) == {tuple(k) for k in manifest['schedule']}, 'native schedule differs')
        require(not manifest['prepared']['inputs']['dirty'], 'native source dirty')
        for row in rows:
            cell = f"{row['repetition']:02}-{row['scenario']}-{row['codec']}-{row['compression']}"
            if row['outcome'] != 'success':
                failures.append({'campaign': name, 'cell': cell, 'outcome': row['outcome'],
                                 'error': row.get('error'),
                                 'unissued_offers': row.get('client', {}).get('offered_unissued_events')})
            metric = row['network_metrics']
            if metric['evidence'] != 'measured':
                require('network_bytes' not in metric, 'invalid capture retained numeric bytes')
                missing_packets.append({'campaign': name, 'cell': cell, 'reason': metric['reason']})
    for names in [('fips-clean',), ('fips-moderate',), ('fips-slow-partial', 'fips-slow-resumed'),
                  ('direct-clean',), ('direct-moderate',), ('direct-slow-partial', 'direct-slow-resumed')]:
        source = reports[names[0]][0]
        expected = {tuple(k) for k in read(source / 'schedule.json')}
        actual = {network_key(r) for name in names for r in reports[name][1]}
        require(actual == expected, f'network schedule incomplete: {names}')
        # Coverage union only. Fresh-mesh segments never become pooled repetitions.
        for name in names:
            require(read(reports[name][0] / 'cleanup.json')['errors'] == [], f'cleanup failed: {name}')
            for row in reports[name][1]:
                if row['outcome'] == 'failed':
                    failures.append({'campaign': name, 'cell': list(network_key(row)),
                                     'outcome': row['outcome'], 'error': row.get('error')})
    join = read(root / 'publication-join.json')
    verify_file(retained(join['raw']['path']), join['raw'])
    require(join['outcomes'] == {'success': 905, 'unavailable': 4}, 'join outcome changed')
    local = read(checks)
    require(len(local) == 9 and all(r['exit_code'] == 0 for r in local), 'local verification incomplete')
    for check in local:
        path = retained(check['log'])
        with path.open('rb') as stream:
            check['log_sha256'] = hashlib.file_digest(stream, 'sha256').hexdigest()
    control = read(root / 'capture-control/evidence.json')
    for item in control['files']:
        verify_file(retained(control['retained_source']) / item['path'], item)
        verified_files += 1
    return {'schema_version': 1, 'publication_complete': True,
            'all_cells_successful': False,
            'decision': 'accepted with disclosed failures and metric exclusions',
            'scope': 'descriptive controlled transport; failures and unavailable metrics included',
            'verified_raw_files': verified_files, 'native_cells': 1818,
            'valid_timing_allocation_pairs': 905, 'failures': failures,
            'unavailable_packet_metrics': missing_packets,
            'local_checks': local, 'remote_ci': 'unavailable; local workflow checks executed',
            'limitations': ['shared host: no causal CPU/tail ranking or significance claim',
                            'stock bidirectional takeover unsupported; independent reference only',
                            'slow FIPS timeout root causes unresolved; attempts retained',
                            'fresh-mesh segments separate; no pooled repetition comparison',
                            'invalid captures excluded; no complete packet-coverage claim',
                            'synthetic workload and emulated impairment; no production deployment claim']}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--results', type=Path, default=Path('results/transport'))
    parser.add_argument('--checks', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--raw-root', type=Path, help='relocated or extracted retained-evidence directory')
    args = parser.parse_args()
    result = verify(args.results, args.checks, args.raw_root)
    with Path(__file__).open('rb') as stream:
        result['verifier_sha256'] = hashlib.file_digest(stream, 'sha256').hexdigest()
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + '\n')
    print(f"verified {result['verified_raw_files']} retained files; descriptive publication accepted")


if __name__ == '__main__':
    main()
