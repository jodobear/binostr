# Binostr benchmark snapshot

Generated `2026-12-19T21:43:16Z` from commit `17298385b44999411c87357615288c5c14af0e0a` using `rustc 1.100.1 (20ddd0171 2026-11-25)`. Corpus: 1000 events, seed `4776434982410539521`, ID fingerprint `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`.

Times are nanoseconds per event. Tail latency uses chunks of 20 events to reduce timer noise. Allocation byte counts include reallocations.

| Format | Class | Encode | Decode | Decode + ID | Fully validated | Bytes | Zstd stream | Decode allocs | Decode allocated bytes | Decode p99 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| JSON | nostr-baseline | 2846 | 4011 | 18024 | 83595 | 2348.4 | 1653178 | 12.8 | 2930 | 6084 |
| CBOR Packed | interoperable-candidate | 829 | 1537 | 15474 | 81007 | 2127.1 | 1662981 | 10.4 | 6026 | 2560 |
| MessagePack | interoperable-candidate | 941 | 845 | 14746 | 80231 | 2127.4 | 1665149 | 10.4 | 2453 | 1569 |
| FlatBuffers | interoperable-candidate | 1865 | 1217 | 15248 | 80792 | 2289.0 | 1663415 | 6.6 | 2414 | 2251 |
| FlexBuffers | interoperable-candidate | 1458 | 1125 | 15053 | 80457 | 2171.9 | 1663907 | 10.4 | 2453 | 1997 |
| Avro Binary Datum | interoperable-candidate | 2538 | 1515 | 15527 | 81037 | 2125.1 | 1663033 | 21.8 | 3353 | 2292 |
| BSON | interoperable-candidate | 2228 | 3310 | 17212 | 82814 | 2236.0 | 1659575 | 29.7 | 9724 | 5129 |
| Thrift Compact | interoperable-candidate | 1367 | 1045 | 15039 | 81952 | 2139.5 | 1665334 | 11.4 | 2452 | 2124 |
| BEVE | emerging-reference | 1133 | 1364 | 15237 | 80620 | 2139.5 | 1662778 | 10.4 | 2453 | 2034 |
| bincode | rust-reference | 1066 | 838 | 14812 | 80040 | 2122.4 | 1662833 | 7.4 | 2325 | 1614 |
| postcard | rust-reference | 988 | 770 | 14670 | 80075 | 2122.1 | 1662993 | 7.4 | 2325 | 1553 |
| Proto Binary | interoperable-candidate | 907 | 1126 | 15210 | 80355 | 2137.8 | 1661867 | 14.2 | 2834 | 1945 |
| Cap'n Packed | standard-envelope-custom-profile | 1802 | 988 | 15017 | 80284 | 2146.0 | 1659343 | 8.6 | 4490 | 2118 |
| DannyPack | custom-reference | 210 | 463 | 14459 | 79925 | 2123.5 | 1660894 | 6.6 | 2361 | 1033 |
| Notepack | custom-reference | 235 | 577 | 14835 | 80541 | 2119.7 | 1657767 | 6.6 | 2414 | 1225 |

## Interpretation guardrails

- Results compare these Rust implementations and profiles, not abstract format ceilings.
- `Fully validated` includes bounded decode, structural checks, NIP-01 ID recomputation, and BIP-340 verification.
- Compressed streams use the same four-byte big-endian record framing for every format. Native batch sizes and timings are retained in the JSON artifact.
- Interoperability and ecosystem support are protocol-selection criteria that timings cannot capture.
