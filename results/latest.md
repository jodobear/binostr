# Binostr benchmark snapshot

Generated `2026-12-19T17:18:41Z` from commit `ee3f3c65392f20e090bd4e67915f17124fd99d28` using `rustc 1.100.1 (20ddd0171 2026-11-25)`. Corpus: 1000 events, seed `4776434982410539521`, ID fingerprint `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`.

Times are nanoseconds per event. Tail latency uses chunks of 20 events to reduce timer noise. Allocation byte counts include reallocations.

| Format | Class | Encode | Decode | Decode + ID | Fully validated | Bytes | Zstd stream | Decode allocs | Decode allocated bytes | Decode p99 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| JSON | nostr-baseline | 1367 | 1874 | 3483 | 30499 | 2348.4 | 1653178 | 12.8 | 2930 | 2316 |
| CBOR Packed | interoperable-candidate | 366 | 720 | 2319 | 29455 | 2127.1 | 1662981 | 10.4 | 6026 | 1192 |
| MessagePack | interoperable-candidate | 356 | 372 | 1997 | 30719 | 2127.4 | 1665149 | 10.4 | 2453 | 766 |
| FlatBuffers | interoperable-candidate | 750 | 585 | 2276 | 30603 | 2289.0 | 1663415 | 6.6 | 2414 | 864 |
| FlexBuffers | interoperable-candidate | 685 | 539 | 2231 | 30653 | 2171.9 | 1663907 | 10.4 | 2453 | 902 |
| Avro Binary Datum | interoperable-candidate | 1290 | 803 | 2517 | 31342 | 2125.1 | 1663033 | 21.8 | 3353 | 1298 |
| BSON | interoperable-candidate | 1261 | 1705 | 3414 | 32882 | 2236.0 | 1659575 | 29.7 | 9724 | 2280 |
| Thrift Compact | interoperable-candidate | 527 | 449 | 2132 | 31031 | 2139.5 | 1665334 | 11.4 | 2452 | 855 |
| BEVE | emerging-reference | 454 | 574 | 2279 | 33056 | 2139.5 | 1662778 | 10.4 | 2453 | 953 |
| bincode | rust-reference | 376 | 360 | 1982 | 29786 | 2122.4 | 1662833 | 7.4 | 2325 | 822 |
| postcard | rust-reference | 412 | 362 | 2078 | 29676 | 2122.1 | 1662993 | 7.4 | 2325 | 702 |
| Proto Binary | interoperable-candidate | 410 | 517 | 2175 | 30681 | 2137.8 | 1661867 | 14.2 | 2834 | 899 |
| Cap'n Packed | standard-envelope-custom-profile | 651 | 423 | 2073 | 31354 | 2146.0 | 1659343 | 8.6 | 4490 | 896 |
| DannyPack | custom-reference | 86 | 196 | 1892 | 32143 | 2123.5 | 1660894 | 6.6 | 2361 | 546 |
| Notepack | custom-reference | 117 | 258 | 1988 | 31483 | 2119.7 | 1657767 | 6.6 | 2414 | 644 |

## Interpretation guardrails

- Results compare these Rust implementations and profiles, not abstract format ceilings.
- `Fully validated` includes bounded decode, structural checks, NIP-01 ID recomputation, and BIP-340 verification.
- Compressed streams use the same four-byte big-endian record framing for every format. Native batch sizes and timings are retained in the JSON artifact.
- Interoperability and ecosystem support are protocol-selection criteria that timings cannot capture.
