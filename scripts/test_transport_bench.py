"""Accounting failures that would change measured transport conclusions."""
import struct
import tempfile
import unittest
from pathlib import Path

import transport_bench as bench


class Accounting(unittest.TestCase):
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
