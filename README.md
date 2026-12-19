# Binostr

Binostr is a reproducible benchmark, robustness suite, and interoperability test bed for binary representations of [Nostr NIP-01 events](https://github.com/nostr-protocol/nips/blob/master/01.md).

The project is standards-first. A custom wire format is a useful performance reference, but not the default choice unless its end-to-end benefit survives validation, framing, allocation, interoperability, evolution, and maintenance costs.

## Evidence and scope

Current corpus uses 50,000 deterministic signed synthetic events from shared transport fixtures. [Provenance, redistribution and privacy review](data/README.md), [content manifest](data/corpus-manifest.json). Synthetic frequencies represent controlled inputs, not measured Nostr prevalence.

[Transport results](results/transport/README.md) retain actual WebSocket/FIPS measurements, failures and resource limits. Fresh [allocation/snapshot](results/latest.md) and [three-run Criterion results](results/criterion-repeatability.md) use clean `ee3f3c6`, 1,000 sampled synthetic events and recorded host conditions. Historical real-corpus results remain separate and privately preserved. Full-validation cross-run ranges span 12.6% to 582.1%; all three runs remain included. This shared-host campaign supports no close speed ordering.

Separate [poi replication](results/poi-publication/README.md) uses clean `1729838`, identical synthetic sample and three publication-profile Criterion runs. Full-validation ranges span 0.07% to 4.59%. Raw samples, setup failure and host observations retained; hosts remain separate. These codec measurements do not replace network campaigns or establish production relay gains.

Choose a codec using validated useful events per second, bounded memory, compression and interoperability in the intended workload. Existing codec representations remain unchanged. [SDK measurement boundaries](docs/sdk-design.md).

## Real-WebSocket transport experiment

Benchmark-only Rust relay/client compares JSON, packed CBOR and MessagePack across off/takeover/reset compression, signed workloads and complete NIP-77 hex/raw transfers. Stock strfry reference and external FIPS 0–4-hop orchestration stay separate. [Commands and limits](docs/transport-profile.md), [acceptance plan](docs/transport-benchmark-plan.md). Controlled transport results cannot establish production relay gains.

## Measured event formats

| Category | Profiles |
|---|---|
| Nostr baseline | NIP-01 JSON |
| Open interoperability candidates | CBOR packed, MessagePack, Protocol Buffers binary, FlatBuffers, FlexBuffers, Apache Avro binary datum, BSON, Apache Thrift Compact |
| Emerging open-format reference | BEVE Version 2 |
| Standard envelope with custom Nostr packing | Cap’n Proto packed |
| Rust-only references | bincode, postcard |
| Nostr-specific references | DannyPack, Notepack |
| Disabled legacy/profile variants | CBOR string-keyed and integer-keyed maps, Protobuf string fields, unpacked Cap’n Proto |

Why these were included, what else was considered, and the current selection policy are documented in [docs/format-selection.md](docs/format-selection.md). Wire definitions live beside it as CDDL, `.proto`, `.fbs`, `.avsc`, `.thrift`, and `.capnp` files, with explicit profiles for [CBOR](docs/nostr.cbor.md), [MessagePack](docs/nostr.msgpack.md), [FlexBuffers](docs/nostr.flexbuffers.md), and the [BEVE reference](docs/nostr.beve.md).

## Reproduce

Prerequisites are the Rust toolchain pinned in `rust-toolchain.toml` and the Cap’n Proto and Protobuf compilers used by `build.rs`. Rustup selects the pinned toolchain automatically.

```bash
# Correctness, corpus round trips, validation, and hostile-input tests
cargo test

# Allocation instrumentation runs separately so it cannot skew timings
cargo run --release --example allocation_report

# Publication snapshot (reads allocations.json; writes latest.{json,md})
cargo run --release --example public_report

# Statistically sampled benchmark suites
cargo bench --bench serialize
cargo bench --bench deserialize
cargo bench --bench by_kind
cargo bench --bench by_category
cargo bench --bench zero_copy
cargo bench --bench validated
cargo bench --bench size_analysis

# Publication-profile confidence intervals and tracked summaries
BINOSTR_PUBLICATION_BENCH=1 cargo bench --bench zero_copy -- --noplot
BINOSTR_PUBLICATION_BENCH=1 cargo bench --bench validated -- --noplot
python3 scripts/export_criterion.py

# Record each of three independent runs under one new campaign label
python3 scripts/record_criterion_run.py record my-host-YYYYMMDD run-1
# Repeat both publication benches and export before recording run-2 and run-3.
```

The benchmark seed is stable. Override it for another reproducible sample:

```bash
BINOSTR_BENCH_SEED=12345 cargo run --release --example public_report
BINOSTR_BENCH_SEED=12345 cargo bench
```

Every run prints or stores the event count, seed, and SHA-256 fingerprint of selected event IDs. Preserve all three with results. Set `BINOSTR_PUBLICATION_BENCH=1` for 100 samples, a ten-second target measurement, five-second warm-up, and 95% confidence intervals. `BINOSTR_FAST_BENCH=1` shortens Criterion runs for development and reduces their statistical rigor.

### Independent Python interoperability

This check also requires `python3`, `protoc`, and `flatc`:

```bash
cargo run --release --example generate_vectors
python3 -m venv .venv-interop
.venv-interop/bin/pip install -r scripts/interop-requirements.txt
.venv-interop/bin/python scripts/verify_python_interop.py
```

The deterministic fixture is [vectors/interop-v1.json](vectors/interop-v1.json). Fixed dependency versions make the test repeatable; update them deliberately and regenerate the evidence.

## Methodology and limitations

[docs/methodology.md](docs/methodology.md) is the normative methodology. In short:

- every codec goes through one registry and must preserve the same semantic event;
- record-stream compression uses identical four-byte length framing;
- native batches are measured separately;
- reports distinguish owned decode, decode+ID, and full cryptographic validation;
- allocation requests and latency percentiles are first-class outputs; and
- decoder truncation and hostile-input tests run across every registered format.

The current synthetic corpus has explicit generation inputs and no collected user data. Historical real-corpus results remain historical. Original bytes are privately preserved; published Git history still contains them. Replacement does not establish missing historical redistribution rights or erase history. See [data/README.md](data/README.md).

## Repository map

```text
src/                    semantic model, codecs, registry, validation
docs/                   methodology, selection analysis, SDK design, schemas
benches/                Criterion throughput, category, and selective-read suites
examples/               report, vector, corpus, size, and batch tools
tests/                  registry-wide round trips and malformed-input checks
vectors/                deterministic cross-language wire fixtures
results/                snapshots, per-run confidence intervals, repeatability evidence
scripts/                interoperability and Criterion evidence exporters
data/                   tracked benchmark corpus
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). At minimum, run `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, and the Python interoperability check.

## License

MIT. See [LICENSE](LICENSE). The current synthetic corpus uses the same license. Historical real-event corpus rights remain unknown; its bytes are excluded from current data tree.

Transport benchmark, repeated campaigns and retained evidence: [results/transport](results/transport/README.md).
