"""Accounting failures that would change measured transport conclusions."""
import struct
import copy
import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import transport_bench as bench
import transport_network as network
import transport_sample as sampler


class Accounting(unittest.TestCase):
    def test_external_criterion_record_exits_success_after_persisting_run(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            report = {'schema_version': 2, 'event_count': 1, 'seed': 7,
                      'corpus_id_sha256': 'fixture', 'criterion': {}, 'units': 'ns',
                      'metadata': {'git_commit': 'fixture', 'git_dirty': False,
                                   'rustc': 'fixture', 'host': 'fixture'}, 'measurements': []}
            for name in ('validated-ingest.json', 'selective-access.json'):
                bench.save(root / name, report)
            script = Path(__file__).resolve().with_name('record_criterion_run.py')
            result = subprocess.run([sys.executable, str(script), 'record', 'external-control', 'run-1'],
                                    env=dict(os.environ, BINOSTR_RESULTS_DIR=directory),
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            saved = json.loads((root / 'criterion-runs/external-control--run-1.json').read_text())
            self.assertEqual(saved['label'], 'run-1')

    def test_partial_network_export_keeps_missing_declared_cells_visible(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            bench.save(root / 'schedule.json', [[1, 'json', 'off', 0, 'mixed'], [2, 'json', 'off', 0, 'mixed']])
            bench.save(root / 'one/result.json', {'hops': 1, 'scenario': 'mixed', 'codec': 'json', 'compression': 'off',
                       'repetition': 0, 'outcome': 'success', 'client': {'corpus_id_sha256': 'same'}, 'whole_mesh_bytes': {'gross': 100}})
            network.network_report(root)
            report = json.loads((root / 'summary.json').read_text())
            self.assertFalse(report['coverage_complete'])
            self.assertEqual(report['missing_cells'], [[2, 'json', 'off', 0, 'mixed']])
            self.assertEqual(report['expected_cells'], 2)

    def test_legacy_launcher_peak_cannot_create_endpoint_memory_regression(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            schedule = [[0, 'mixed', codec, 'off'] for codec in ('json', 'cbor_packed')]
            bench.save(root / 'campaign.json', {'profile': 'smoke', 'variant': 'timing', 'schedule': schedule})
            for codec, size, peak in [('json', 100, 140_000_000), ('cbor_packed', 60, 280_000_000)]:
                resources = {'cpu_memory': {'user_ns': 17, 'system_ns': 3, 'process_peak_rss_bytes': peak}}
                row = {'scenario': 'mixed', 'codec': codec, 'compression': 'off', 'repetition': 0, 'outcome': 'success',
                       'tcp_stream_bytes': size, 'network_metrics': {'evidence': 'unavailable'},
                       'client': {'corpus_id_sha256': 'same', 'seed': 7, 'event_count': 1, 'validated_deliveries': 1,
                                  'measurement_duration_ns': 100, 'resources': resources}, 'relay': {'resources': resources},
                       'memory_sampling': {'sampled_simultaneous_rss_bytes': 7_000_000}}
                bench.save(root / codec / 'result.json', row)
            with contextlib.redirect_stdout(io.StringIO()):
                report = bench.report(root)
            binary = next(r for r in report['rows'] if r['codec'] == 'cbor_packed')
            self.assertEqual(binary['cpu_ns_points'], [40])
            self.assertAlmostEqual(binary['comparison']['tcp_byte_savings_percent'], 40)
            self.assertNotIn('client_peak_rss_change_percent', binary['comparison'])
            self.assertEqual(binary['peak_rss_bytes_points']['client'], [])
            self.assertEqual(binary['resource_points'][0]['simultaneous_memory']['sampled_simultaneous_rss_bytes'], 7_000_000)

    def test_named_axis_pair_requires_same_corpus_and_successful_blocks(self):
        row = {'successful_blocks': [0, 1, 2], 'corpus_id_sha256': 'same'}
        self.assertTrue(bench.matching_pair(row, dict(row)))
        self.assertFalse(bench.matching_pair(row, dict(row, successful_blocks=[0, 2])))
        with self.assertRaisesRegex(ValueError, 'fingerprints differ'):
            bench.matching_pair(row, dict(row, corpus_id_sha256='changed'))

    def test_idle_window_waits_for_tcp_fin_retransmission_state(self):
        closing = '0: 00000000:4959 00000000:1234 04 0:0 0:0 0\n'
        idle = '0: 00000000:4959 00000000:1234 06 0:0 0:0 0\n'
        unrelated = '0: 00000000:0050 00000000:1234 04 0:0 0:0 0\n'
        self.assertTrue(bench.pending_transport(closing, network.PORT))
        self.assertFalse(bench.pending_transport(idle + unrelated, network.PORT))

    def test_simultaneous_memory_does_not_sum_separate_process_peaks(self):
        rows = [{'kind': 'sample', 'scheduled_ns': index * 100_000_000,
                 'timestamp_ns': index * 100_000_000,
                 'processes': [{'role': 'client', 'rss_bytes': client}, {'role': 'relay', 'rss_bytes': relay}]}
                for index, (client, relay) in enumerate([(100, 20), (30, 90)], 1)]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'memory.jsonl'
            path.write_text(''.join(json.dumps(row) + '\n' for row in rows))
            self.assertEqual(sampler.totals([path])['sampled_simultaneous_rss_bytes'], 120)
            cached = sampler.read_samples([path])
            self.assertEqual(sampler.totals([], samples=cached)['sampled_simultaneous_rss_bytes'], 120)
            self.assertIsNone(sampler.totals([], 300_000_000, 400_000_000, samples=cached)['sampled_simultaneous_rss_bytes'])

    def test_allocation_join_allows_declared_variant_rejects_changed_workload(self):
        timing = {'variant': 'timing', 'profile': 'smoke', 'host': {'cpu': 'test'},
                  'config': {'seed': 7}, 'schedule': [[0, 'mixed', 'json', 'off']],
                  'prepared': {'inputs': {'source': 'abc'}}}
        allocation = copy.deepcopy(timing)
        allocation['variant'] = 'allocation'
        bench.compatible_variants(timing, allocation)
        allocation['config']['seed'] = 8
        with self.assertRaisesRegex(ValueError, 'config'):
            bench.compatible_variants(timing, allocation)

    def test_effective_qdisc_must_preserve_rate_delay_jitter_and_loss(self):
        observed = [{'kind': 'netem', 'root': True, 'options': {
            'delay': {'delay': .01, 'jitter': .002}, 'loss-random': {'loss': .001},
            'rate': {'rate': 1250000}}}]
        network.verify_qdisc(observed, 10, 2, .1, 10)
        observed[0]['options']['delay']['delay'] = 0
        with self.assertRaisesRegex(ValueError, 'shaping mismatch'):
            network.verify_qdisc(observed, 10, 2, .1, 10)
        with self.assertRaisesRegex(ValueError, 'netem missing'):
            network.verify_qdisc([], 10, 2, .1, 10)

    def test_original_packet_lengths_once_and_truncation_rejected(self):
        # Three captured packets, independent expected total 274 bytes.
        header = b'\xd4\xc3\xb2\xa1' + struct.pack('<HHIIII', 2, 4, 0, 0, 65535, 1)
        records = b''.join(struct.pack('<IIII', 1, 0, size, size) + bytes(size)
                           for size in (54, 154, 66))
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'wire.pcap'
            path.write_bytes(header + records)
            result = bench.pcap_totals(path)
            self.assertEqual(result['network_bytes'], 274)
            self.assertEqual(result['packets'], 3)
            path.write_bytes(header + records[:-1])
            with self.assertRaisesRegex(ValueError, 'truncated'):
                bench.pcap_totals(path)


if __name__ == '__main__':
    unittest.main()
