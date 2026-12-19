# Selective-access snapshot

Criterion run on the same 1,000-event corpus as `latest.json`: seed `4776434982410539521`, event-ID fingerprint `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`.

Criterion estimates completed `2026-12-19T18:03:44Z` and were exported `2026-12-19T18:13:48Z` from commit `ee3f3c65392f20e090bd4e67915f17124fd99d28` with a clean worktree, using `rustc 1.100.1 (20ddd0171 2026-11-25)` on `Linux 6.12.107+deb13-amd64 x86_64`. This is one publication-profile run; power/thermal record: /home/yo/.cache/tmp/binostr-contributor-refresh/host-conditions.jsonl.

Command: `BINOSTR_PUBLICATION_BENCH=1 cargo bench --bench zero_copy -- --noplot`. The publication profile uses 100 samples, a five-second warm-up, a ten-second target measurement, and 95% confidence intervals. Times below are for 1,000 events; the last column normalizes the midpoint per event.

| Path | Safety/materialization contract | Criterion interval | Approx. ns/event |
|---|---|---:|---:|
| FlatBuffers selective, exact buffer preverified | exact immutable buffer verified earlier | 8.99–9.14 µs | 9.1 |
| Notepack checked selective kind + pubkey | selected-field parser checks | 11.71–12.18 µs | 11.9 |
| FlexBuffers checked selective kind + pubkey | root, vector, bounds, and selected types checked; skipped subtrees not fully verified | 38.45–40.04 µs | 39.2 |
| Cap’n Proto selective checked | message reader and selected fields checked | 159.90–166.70 µs | 163.1 |
| BEVE selective, exact buffer preverified | exact immutable buffer verified earlier; selected paths checked | 199.32–203.55 µs | 201.4 |
| DannyPack custom reference full materialization | complete owned event | 232.85–244.09 µs | 237.2 |
| Notepack custom reference full materialization | complete owned event | 323.86–341.00 µs | 331.7 |
| FlatBuffers selective, verify each read | whole buffer verified before selected fields | 390.14–405.39 µs | 397.3 |
| BEVE selective, verify each read | whole value verified before selected paths | 421.28–437.10 µs | 428.6 |
| postcard reference full materialization | complete owned event | 460.28–474.74 µs | 467.8 |
| bincode reference full materialization | complete owned event | 505.02–562.97 µs | 534.6 |
| Thrift Compact full materialization | complete owned event | 563.17–580.53 µs | 571.4 |
| BEVE emerging reference full materialization | complete owned event | 684.78–711.93 µs | 697.8 |
| Cap’n Proto packed custom profile full materialization | complete owned event | 699.29–765.71 µs | 731.2 |
| Protocol Buffers binary full materialization | complete owned event | 698.84–776.92 µs | 735.3 |
| MessagePack full materialization | complete owned event | 817.49–903.68 µs | 855.4 |
| FlexBuffers full materialization | complete owned event | 946.04–986.25 µs | 962.4 |
| FlatBuffers full materialization | complete owned event | 0.9809–1.0388 ms | 1,005.3 |
| Avro binary datum full materialization | complete owned event | 1.4579–1.5048 ms | 1,480.0 |
| CBOR packed full materialization | complete owned event | 1.5024–1.5876 ms | 1,539.6 |
| BSON full materialization | complete owned event | 2.1193–2.2066 ms | 2,158.5 |
| JSON full materialization | complete owned event | 5.6701–5.7504 ms | 5,709.5 |

Selective paths are not equivalent safety contracts. “Preverified” means the exact immutable buffer was fully verified earlier; that cost must be paid once at an ingress or trust boundary. Checked selected-field paths validate navigation, bounds, and selected types but may not validate skipped subtrees. Full materialization creates the complete owned event. The Cap’n Proto profile also contains custom packed byte blobs.
