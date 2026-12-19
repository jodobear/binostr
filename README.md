# Binostr

Reproducible codec and transport benchmarks for [Nostr NIP-01 events](https://github.com/nostr-protocol/nips/blob/master/01.md).

**These results do not justify binary transport's added complexity as the default. JSON plus compression remains the sensible choice. Binary savings often shrink or reverse with compression, with occasional CPU and latency regressions.**

Binary can help bandwidth-constrained synchronization. Production-relay benefit remains unproven.

## Origin and research question

Fork of [andotherstuff/binostr](https://github.com/andotherstuff/binostr), by Jeff Gardner with contributions from Danny Morabito. Starting point: [`ea6545c`](https://github.com/andotherstuff/binostr/commit/ea6545cbff118450ebe6e727d72477305c545229).

| Existing work | This fork's contribution |
|---|---|
| Codec implementations, shared positional event model, fixtures, NIP-01 validation and independent interoperability checks | Reused these foundations for one benchmark-only Rust relay/client across codecs |
| Serialization size/speed, batch/compressed-stream measurements and repeated Criterion confidence intervals | Added real WebSockets, verified permessage-deflate/context takeover, full protocol workloads and missing-event transfers |
| Codec-level performance evidence | Added actual FIPS paths, stock strfry reference, per-hop/resource accounting, reproducible synthetic corpus and retained network failures |

Research question: do binary codecs' size/parsing advantages survive WebSocket framing, compression, signed-event validation and multi-hop transport? This extends upstream's codec study into a controlled transport experiment. Production-relay deployment remains a separate question.

## Results

### Transport efficiency

Benchmark-only Rust relay/client, real TCP/WebSockets, identical validation and caching across JSON, packed CBOR and MessagePack. Actual permessage-deflate negotiation and context takeover verified. Stock strfry and external FIPS supply independent references.

![TCP byte savings against matching JSON for mixed traffic](docs/figures/transport-byte-savings.svg)

Mixed 1,000-event workload, three matching successful blocks. Positive saves TCP bytes; negative costs more. CPU/tail comparisons remain descriptive under shared-host scheduling. [Data and regressions](results/transport/README.md).

### Decode and validation

![Three poi repetitions with per-run 95 percent confidence intervals for owned decode and fully validated ingest](docs/figures/poi-codec-confidence.svg)

`poi`: clean `1729838`, same 1,000 synthetic events, three release Criterion repetitions. Faster decode yields much smaller gains after ID/signature validation. All-format full-validation ranges span 0.07% to 4.59%. Earlier shared-host ranges of 12.6% to 582.1% remain separate. [Poi report](results/poi-publication/README.md), [earlier shared-host report](results/criterion-repeatability.md).

### Reports and interactive graphs

| Evidence | Report | Graphs |
|---|---|---|
| Complete WebSocket timing/allocation campaigns | [Results, failures and comparisons](results/transport/README.md) | [Full timing dashboard](results/transport/publication-timing/comparison.html) |
| Independent codec replication on `poi` | [Snapshot and confidence intervals](results/poi-publication/README.md) | [Decode and validation](results/poi-publication/comparison.html) |
| Resource-accounting calibration | [Report](results/transport/resource-calibration/report.md) | [Dashboard](results/transport/resource-calibration/comparison.html) |
| Earlier incomplete timing campaigns | [First partial](results/transport/publication-timing-partial/report.md), [polled partial](results/transport/publication-watched-partial/report.md) | [First partial](results/transport/publication-timing-partial/comparison.html), [polled partial](results/transport/publication-watched-partial/comparison.html) |
| Actual FIPS, 0 to 4 hops | [Clean](results/transport/fips-clean/report.md), [moderate](results/transport/fips-moderate/report.md), [slow partial](results/transport/fips-slow-partial/report.md), [slow continuation](results/transport/fips-slow-resumed/report.md) | Per-hop metrics in linked reports |
| Stock strfry JSON baseline | [Report](results/transport/stock-strfry/report.md) | Unsupported takeover cells retained |

GitHub does not render interactive HTML inline. Download an HTML file and open locally. Embedded SVGs come from committed JSON via [chart generator](scripts/render_readme_charts.py), using Matplotlib 3.10.1.

## Scope and limits

- EVENT, REQ, OK, AUTH, COUNT and NIP-77 reconciliation, including missing-event transfers. Mixed traffic, kinds, filters, encrypted messages, subscriptions, live feeds, reconnects and bulk sync.
- Standard hex and experimental raw NIP-77 remain distinct. Raw can save bytes and still synchronize slower.
- Real FIPS paths verified; netem simulates impairments. Virtual-link/TCP bytes do not establish physical-wire costs or production deployment gains.
- Overload/lag, three slow-FIPS timeouts, unavailable captures and unsupported stock takeover remain visible. [Publication assessment](results/transport/publication-assessment.md).
- Current corpus: 50,000 deterministic signed synthetic events. [Provenance and privacy review](data/README.md), [manifest](data/corpus-manifest.json). Historical real-corpus rights remain undocumented in Git history; replacement did not erase history.
- Raw evidence stays in ignored `.local-artifacts/transport-publication/`; Git retains compact results and hashes. Back up the entire private directory to independent storage. [Contents, verification and restore](docs/evidence-backup.md).

## Reproduce

Use pinned Rust toolchain and schema compilers listed in [transport setup](docs/transport-profile.md). Full checks, independent Python interoperability and repetition recording: [CONTRIBUTING.md](CONTRIBUTING.md).

```sh
cargo test --locked --all-features --tests --examples
cargo run --release --locked --example allocation_report
cargo run --release --locked --example public_report
BINOSTR_PUBLICATION_BENCH=1 cargo bench --locked --bench zero_copy -- --noplot
BINOSTR_PUBLICATION_BENCH=1 cargo bench --locked --bench validated -- --noplot
python3 scripts/export_criterion.py
```

Preserve seed, event-ID fingerprint, clean source, host metadata and every repetition. Use external `BINOSTR_RESULTS_DIR` during measurement. [Network orchestration](docs/transport-profile.md), [acceptance plan](docs/transport-benchmark-plan.md), [methodology](docs/methodology.md).

## Codec profiles

| Category | Profiles |
|---|---|
| Nostr baseline | NIP-01 JSON |
| Interoperability candidates | Packed CBOR, MessagePack, Protocol Buffers binary, FlatBuffers, FlexBuffers, Avro binary datum, BSON, Thrift Compact |
| Emerging reference | BEVE Version 2 |
| Standard envelope with custom packing | Cap'n Proto packed |
| Rust-only references | bincode, postcard |
| Nostr-specific references | DannyPack, Notepack |

[Selection policy and disabled profiles](docs/format-selection.md), [schemas and mappings](docs/), [SDK boundaries](docs/sdk-design.md).

## Contributing and license

Follow [CONTRIBUTING.md](CONTRIBUTING.md) and [STYLE.md](STYLE.md). Reuse codecs, fixtures and validation; preserve signed fields and arbitrary tag strings. No performance-order CI assertions.

[MIT](LICENSE), including current synthetic corpus. Historical real-event corpus rights remain unknown.
