# Validated-ingest Criterion snapshot

Criterion run on 1,000 events: seed `4776434982410539521`, event-ID fingerprint `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`.

Criterion estimates completed `2026-12-19T22:35:36Z` and were exported `2026-12-19T22:35:36Z` from commit `17298385b44999411c87357615288c5c14af0e0a` with a clean worktree, using `rustc 1.100.1 (20ddd0171 2026-11-25)` on `Linux 6.18.66 x86_64`. This is one publication-profile run; power/thermal record: /home/op/.cache/tmp/binostr-poi-publication/host-conditions.jsonl.

Command: `BINOSTR_PUBLICATION_BENCH=1 cargo bench --bench validated -- --noplot`. The publication profile uses 100 samples, a five-second warm-up, a ten-second target measurement, and 95% confidence intervals. Each interval is the time for 1,000 events; its numeric value in milliseconds equals microseconds/event.

| Format | Bounded decode + ID | Bounded decode + ID + signature |
|---|---:|---:|
| JSON | 17.8031–17.8443 ms | 83.4270–83.7729 ms |
| CBOR packed | 15.4811–15.5231 ms | 80.6661–80.9931 ms |
| MessagePack | 14.7515–14.8301 ms | 79.9107–80.0813 ms |
| FlatBuffers | 15.2131–15.2866 ms | 80.3633–80.6100 ms |
| FlexBuffers | 15.0712–15.0910 ms | 80.6479–81.0916 ms |
| Avro binary datum | 15.5018–15.5615 ms | 81.0780–81.4279 ms |
| BSON | 17.3761–17.5753 ms | 82.6829–82.9684 ms |
| Thrift Compact | 14.9823–15.0559 ms | 80.2833–80.4788 ms |
| BEVE emerging reference | 15.2226–15.2578 ms | 80.4560–80.6992 ms |
| bincode reference | 14.7774–14.8460 ms | 80.0578–80.4786 ms |
| postcard reference | 14.7038–14.7342 ms | 79.9834–80.2320 ms |
| Protocol Buffers binary | 15.1365–15.1900 ms | 80.3896–80.6204 ms |
| Cap’n Proto packed custom profile | 15.0259–15.1002 ms | 80.3246–80.5517 ms |
| DannyPack custom reference | 14.4293–14.4499 ms | 80.4757–81.2932 ms |
| Notepack custom reference | 14.4874–14.5152 ms | 79.8145–80.2073 ms |

Criterion’s raw sample and outlier evidence remains under `target/criterion`; retain it when making a close comparison. Codec differences remain visible after decode plus ID, but BIP-340 verification substantially narrows their share of accepted-event cost.
