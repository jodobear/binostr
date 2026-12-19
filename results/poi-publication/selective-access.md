# Selective-access snapshot

Criterion run on the same 1,000-event corpus as `latest.json`: seed `4776434982410539521`, event-ID fingerprint `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`.

Criterion estimates completed `2026-12-19T22:25:32Z` and were exported `2026-12-19T22:35:36Z` from commit `17298385b44999411c87357615288c5c14af0e0a` with a clean worktree, using `rustc 1.100.1 (20ddd0171 2026-11-25)` on `Linux 6.18.66 x86_64`. This is one publication-profile run; power/thermal record: /home/op/.cache/tmp/binostr-poi-publication/host-conditions.jsonl.

Command: `BINOSTR_PUBLICATION_BENCH=1 cargo bench --bench zero_copy -- --noplot`. The publication profile uses 100 samples, a five-second warm-up, a ten-second target measurement, and 95% confidence intervals. Times below are for 1,000 events; the last column normalizes the midpoint per event.

| Path | Safety/materialization contract | Criterion interval | Approx. ns/event |
|---|---|---:|---:|
| Notepack checked selective kind + pubkey | selected-field parser checks | 20.66–20.73 µs | 20.7 |
| FlatBuffers selective, exact buffer preverified | exact immutable buffer verified earlier | 23.97–24.08 µs | 24.0 |
| FlexBuffers checked selective kind + pubkey | root, vector, bounds, and selected types checked; skipped subtrees not fully verified | 72.12–72.27 µs | 72.2 |
| Cap’n Proto selective checked | message reader and selected fields checked | 342.36–343.81 µs | 343.0 |
| BEVE selective, exact buffer preverified | exact immutable buffer verified earlier; selected paths checked | 397.31–398.72 µs | 397.9 |
| DannyPack custom reference full materialization | complete owned event | 458.17–459.41 µs | 458.8 |
| Notepack custom reference full materialization | complete owned event | 564.58–567.33 µs | 565.8 |
| FlatBuffers selective, verify each read | whole buffer verified before selected fields | 689.88–691.37 µs | 690.6 |
| postcard reference full materialization | complete owned event | 764.32–766.24 µs | 765.2 |
| BEVE selective, verify each read | whole value verified before selected paths | 797.96–813.53 µs | 805.0 |
| bincode reference full materialization | complete owned event | 823.13–828.89 µs | 825.7 |
| MessagePack full materialization | complete owned event | 836.60–841.64 µs | 838.7 |
| Cap’n Proto packed custom profile full materialization | complete owned event | 984.22–988.62 µs | 986.2 |
| Thrift Compact full materialization | complete owned event | 1.0081–1.0133 ms | 1,010.4 |
| Protocol Buffers binary full materialization | complete owned event | 1.1145–1.1163 ms | 1,115.4 |
| FlexBuffers full materialization | complete owned event | 1.1606–1.1696 ms | 1,164.6 |
| FlatBuffers full materialization | complete owned event | 1.2085–1.2130 ms | 1,210.6 |
| BEVE emerging reference full materialization | complete owned event | 1.2130–1.2148 ms | 1,213.9 |
| Avro binary datum full materialization | complete owned event | 1.5310–1.5378 ms | 1,533.9 |
| CBOR packed full materialization | complete owned event | 1.5370–1.5486 ms | 1,542.0 |
| BSON full materialization | complete owned event | 3.2693–3.2822 ms | 3,274.7 |
| JSON full materialization | complete owned event | 3.7973–3.8165 ms | 3,805.3 |

Selective paths are not equivalent safety contracts. “Preverified” means the exact immutable buffer was fully verified earlier; that cost must be paid once at an ingress or trust boundary. Checked selected-field paths validate navigation, bounds, and selected types but may not validate skipped subtrees. Full materialization creates the complete owned event. The Cap’n Proto profile also contains custom packed byte blobs.
