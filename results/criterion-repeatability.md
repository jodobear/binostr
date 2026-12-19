# Criterion repeatability across independent runs

This report compares 3 independent publication-profile Criterion runs on 1,000 events. Values are point estimates from each run; the per-run JSON files retain each Criterion confidence interval.

Campaign: `synthetic-linux-2026-12-19`. Commit: `ee3f3c65392f20e090bd4e67915f17124fd99d28` (clean worktree). Toolchain: `rustc 1.100.1 (20ddd0171 2026-11-25)`. Host: `Linux 6.12.107+deb13-amd64 x86_64`.

Seed: `4776434982410539521`. Event-ID fingerprint: `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`. Run labels: `run-1`, `run-2`, `run-3`.

## Owned decode and validated ingest

| Format | Owned decode runs (µs/event) | Median | Range | Fully validated runs (µs/event) | Median | Range |
|---|---:|---:|---:|---:|---:|---:|
| json | 2.325, 2.677, 5.709 | 2.677 | 126.46% | 39.475, 43.902, 38.912 | 39.475 | 12.64% |
| cbor_packed | 0.985, 1.275, 1.540 | 1.275 | 43.53% | 36.073, 75.308, 34.956 | 36.073 | 111.86% |
| msgpack | 0.524, 0.771, 0.855 | 0.771 | 42.92% | 35.539, 182.588, 34.789 | 35.539 | 415.88% |
| flatbuffers | 0.727, 1.040, 1.005 | 1.005 | 31.14% | 35.296, 134.890, 36.268 | 36.268 | 274.61% |
| flexbuffers | 0.737, 1.043, 0.962 | 0.962 | 31.79% | 40.570, 247.344, 35.053 | 40.570 | 523.27% |
| avro | 1.016, 3.301, 1.480 | 1.480 | 154.37% | 47.222, 209.348, 36.104 | 47.222 | 366.87% |
| bson | 2.120, 5.691, 2.158 | 2.158 | 165.44% | 43.785, 250.441, 44.947 | 44.947 | 459.77% |
| thrift_compact | 0.600, 1.941, 0.571 | 0.600 | 228.31% | 45.196, 130.595, 38.525 | 45.196 | 203.71% |
| beve | 0.694, 1.665, 0.698 | 0.698 | 139.09% | 41.904, 54.534, 40.006 | 41.904 | 34.67% |
| bincode | 0.457, 1.609, 0.535 | 0.535 | 215.52% | 34.989, 247.222, 39.041 | 39.041 | 543.62% |
| postcard | 0.481, 1.702, 0.468 | 0.481 | 256.54% | 41.396, 255.092, 37.656 | 41.396 | 525.25% |
| proto_binary | 0.647, 1.969, 0.735 | 0.735 | 179.80% | 38.085, 241.404, 67.281 | 67.281 | 302.19% |
| capnp_packed | 0.534, 1.876, 0.731 | 0.731 | 183.59% | 37.859, 265.562, 39.116 | 39.116 | 582.13% |
| dannypack | 0.239, 0.741, 0.237 | 0.239 | 210.29% | 38.513, 202.701, 40.686 | 40.686 | 403.55% |
| notepack | 0.330, 1.400, 0.332 | 0.332 | 322.37% | 38.503, 198.667, 35.447 | 38.503 | 423.92% |

## Selective paths

| Path | Safety contract | Runs (ns/event) | Median | Range |
|---|---|---:|---:|---:|
| Notepack checked selective kind + pubkey | selected-field parser checks | 10.7, 15.6, 11.9 | 11.9 | 40.71% |
| FlatBuffers selective, exact buffer preverified | exact immutable buffer verified earlier | 9.4, 19.2, 9.1 | 9.4 | 108.04% |
| FlexBuffers checked selective kind + pubkey | root, vector, bounds, and selected types checked; skipped subtrees not fully verified | 39.2, 182.9, 39.2 | 39.2 | 366.51% |
| Cap’n Proto selective checked | message reader and selected fields checked | 152.8, 879.0, 163.1 | 163.1 | 445.31% |
| BEVE selective, exact buffer preverified | exact immutable buffer verified earlier; selected paths checked | 199.2, 349.1, 201.4 | 201.4 | 74.43% |
| BEVE selective, verify each read | whole value verified before selected paths | 415.2, 1787.1, 428.6 | 428.6 | 320.10% |
| FlatBuffers selective, verify each read | whole buffer verified before selected fields | 427.0, 1591.5, 397.3 | 427.0 | 279.69% |

A small cross-run range supports repeatability on this host, but it does not make close rankings portable across machines or runtimes. Compare safety contracts and full validation cost before interpreting raw codec ordering.
