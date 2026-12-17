"""Accounting failures that would change measured transport conclusions."""
import struct
import copy
import json
import tempfile
import unittest
from pathlib import Path

import transport_bench as bench
import transport_network as network
import transport_sample as sampler


class Accounting(unittest.TestCase):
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
        self.assertTrue(network.pending_transport(closing))
        self.assertFalse(network.pending_transport(idle + unrelated))

    def test_simultaneous_memory_does_not_sum_separate_process_peaks(self):
        rows = [{'kind': 'sample', 'scheduled_ns': index * 100_000_000,
                 'timestamp_ns': index * 100_000_000,
                 'processes': [{'role': 'client', 'rss_bytes': client}, {'role': 'relay', 'rss_bytes': relay}]}
                for index, (client, relay) in enumerate([(100, 20), (30, 90)], 1)]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'memory.jsonl'
            path.write_text(''.join(json.dumps(row) + '\n' for row in rows))
            self.assertEqual(sampler.totals([path])['sampled_simultaneous_rss_bytes'], 120)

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
