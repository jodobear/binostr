# Criterion repeatability across independent runs

This report compares 3 independent publication-profile Criterion runs on 1,000 events. Values are point estimates from each run; the per-run JSON files retain each Criterion confidence interval.

Campaign: `poi-synthetic-2026-12-20`. Commit: `17298385b44999411c87357615288c5c14af0e0a` (clean worktree). Toolchain: `rustc 1.100.1 (20ddd0171 2026-11-25)`. Host: `Linux 6.18.66 x86_64`.

Seed: `4776434982410539521`. Event-ID fingerprint: `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`. Run labels: `run-1`, `run-2`, `run-3`.

## Owned decode and validated ingest

| Format | Owned decode runs (µs/event) | Median | Range | Fully validated runs (µs/event) | Median | Range |
|---|---:|---:|---:|---:|---:|---:|
| json | 3.785, 3.824, 3.805 | 3.805 | 1.01% | 81.957, 83.461, 83.584 | 83.461 | 1.95% |
| cbor_packed | 1.521, 1.522, 1.542 | 1.522 | 1.41% | 79.475, 81.054, 80.814 | 80.814 | 1.95% |
| msgpack | 0.855, 0.834, 0.839 | 0.839 | 2.39% | 83.666, 80.098, 79.987 | 80.098 | 4.59% |
| flatbuffers | 1.213, 1.214, 1.211 | 1.213 | 0.32% | 79.344, 80.632, 80.461 | 80.461 | 1.60% |
| flexbuffers | 1.141, 1.173, 1.165 | 1.165 | 2.74% | 80.873, 80.768, 80.851 | 80.851 | 0.13% |
| avro | 1.514, 1.556, 1.534 | 1.534 | 2.77% | 81.460, 81.176, 81.236 | 81.236 | 0.35% |
| bson | 3.437, 3.348, 3.275 | 3.348 | 4.84% | 83.411, 83.079, 82.807 | 83.079 | 0.73% |
| thrift_compact | 1.016, 1.011, 1.010 | 1.011 | 0.55% | 80.426, 80.368, 80.372 | 80.372 | 0.07% |
| beve | 1.230, 1.228, 1.214 | 1.228 | 1.31% | 80.900, 80.682, 80.565 | 80.682 | 0.42% |
| bincode | 0.829, 0.814, 0.826 | 0.826 | 1.88% | 80.245, 80.076, 80.245 | 80.245 | 0.21% |
| postcard | 0.766, 0.788, 0.765 | 0.766 | 2.99% | 79.948, 80.129, 80.096 | 80.096 | 0.23% |
| proto_binary | 1.122, 1.114, 1.115 | 1.115 | 0.75% | 80.759, 80.561, 80.495 | 80.561 | 0.33% |
| capnp_packed | 0.989, 0.982, 0.986 | 0.986 | 0.72% | 80.679, 80.573, 80.422 | 80.573 | 0.32% |
| dannypack | 0.458, 0.457, 0.459 | 0.458 | 0.30% | 79.761, 79.767, 80.868 | 79.767 | 1.39% |
| notepack | 0.570, 0.565, 0.566 | 0.566 | 0.93% | 79.842, 80.000, 79.991 | 79.991 | 0.20% |

## Selective paths

| Path | Safety contract | Runs (ns/event) | Median | Range |
|---|---|---:|---:|---:|
| Notepack checked selective kind + pubkey | selected-field parser checks | 21.3, 21.4, 20.7 | 21.3 | 3.44% |
| FlatBuffers selective, exact buffer preverified | exact immutable buffer verified earlier | 23.9, 24.3, 24.0 | 24.0 | 1.73% |
| FlexBuffers checked selective kind + pubkey | root, vector, bounds, and selected types checked; skipped subtrees not fully verified | 72.8, 72.6, 72.2 | 72.6 | 0.83% |
| Cap’n Proto selective checked | message reader and selected fields checked | 314.3, 319.8, 343.0 | 319.8 | 8.98% |
| BEVE selective, exact buffer preverified | exact immutable buffer verified earlier; selected paths checked | 395.8, 396.0, 397.9 | 396.0 | 0.54% |
| BEVE selective, verify each read | whole value verified before selected paths | 799.3, 794.3, 805.0 | 799.3 | 1.34% |
| FlatBuffers selective, verify each read | whole buffer verified before selected fields | 690.9, 695.3, 690.6 | 690.9 | 0.68% |

A small cross-run range supports repeatability on this host, but it does not make close rankings portable across machines or runtimes. Compare safety contracts and full validation cost before interpreting raw codec ordering.
