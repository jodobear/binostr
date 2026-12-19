# Controlled transport results

Binary encoding reduced bytes in several controlled workloads; compression narrowed or reversed gains. Synthetic signed workloads, real WebSockets and FIPS daemons; netem emulates impairments. Production relay implementation/deployment remains subsequent work.

## Full loopback suite

Clean source `9ab268d`; three seeded blocks, 36 cases, 909 cells per variant. Five-second warm-up/reset; 30-second live windows; bulk 1k/10k/50k. Shared validation/store/cache policy. Actual PMD negotiation and dictionary behavior checked.

| Variant | Passed | Overloaded | Failed | Measured packet cells |
|---|---:|---:|---:|---:|
| Timing | 907 | 1 | 1 | 884 / 909 |
| Allocation | 907 | 2 | 0 | 896 / 909 |

[Timing report](publication-timing/report.md), [full metrics](publication-timing/report.json), [allocation metrics](publication-allocation/report.json), [join](publication-join.json). Join accepts 905 pairs; four unavailable pairs retain outcomes. Instrumented timings excluded. CPU, allocator requests/bytes, RSS, validated throughput, p50/p95/p99 and sync intervals remain machine-readable; missing samples unavailable.

Mixed workload, 1,000 events. TCP stream byte savings against matching JSON. Negative means more bytes. Corpus `0ffb40614451e6f5e6bd2fad3f43dd5433d1a6fa813d38e2c88f3be8ebd84156`.

| PMD | Packed CBOR savings | MessagePack savings |
|---|---:|---:|
| Off | 11.45% | 11.44% |
| Reset both directions | 4.26% | 4.07% |
| Takeover both directions | -0.60% | -0.63% |

Regressions against matching JSON: mixed CBOR/reset median endpoint CPU +31.9%, p95 +56.2%, relay peak RSS +4.9%. MessagePack/off CPU +18.1%, p95 +38.9%, validated throughput -15.9%. Shared-host ranges vary widely; no causal speed ranking. [Comparison points](comparison.json), [interactive figure](publication-timing/comparison.html).

90%-overlap sync, including missing-event transfers: raw CBOR/MessagePack saved 28.7%/28.6% versus same-codec standard hex uncompressed, 5.8%/5.9% with reset, 9.6%/9.5% with takeover. Raw remains nonstandard. CBOR/takeover raw median sync regressed to 65.85 ms versus hex 48.79 ms. Full report retains every overlap and repetition.

One timing `live:64` CBOR/off cell failed with relay ring lag/client reset. Three other variant cells overloaded with unissued offers. No queue/rate tuning or retries erased outcomes. Timing captures unavailable in 24 completed cells: 22 capture/drop failures, two readiness timeouts. Failed cell lacks completed resource record.

## Network campaigns and reference

| Campaign | Retained outcomes |
|---|---|
| Corrected resource calibration | 72 passed |
| Clean FIPS, 0–4 hops | 360 passed |
| Moderate FIPS, 1–4 hops | 288 passed |
| Moderate direct control | 72 passed |
| Slow FIPS before pause | 266 passed, 2 timeouts, 1 interrupted |
| Slow FIPS fresh-mesh continuation | 19 passed, 1 timeout |
| Slow direct before external stop | 50 passed, 1 interrupted |
| Slow direct continuation | 22 passed |
| Clean direct control | 72 passed |
| Stock strfry | 18 passed, 9 takeover cells unsupported |
| Capture on/off control | 6 passed |
| Earlier publication timing | 268 passed, 3 overloaded, 1 interrupted |
| Polled timing recurrence | 117 passed, 1 interrupted |

[Clean FIPS](fips-clean/report.md), [moderate FIPS](fips-moderate/report.md), [slow partial](fips-slow-partial/report.md), [slow continuation](fips-slow-resumed/report.md), [stock strfry](stock-strfry/report.md). Actual .fips routes/edges verified; Docker shortcuts blocked. Unique sender TX avoids RX/TUN double-counting. Gross mesh/path totals, idle estimates and offload limits separate. Virtual-link captures support no physical-wire claim.

Mixed 16-event network workload: clean 1–4-hop FIPS gross-TX savings across binary codecs ranged 14.0–21.1% uncompressed, -4.5–6.1% with takeover. Moderate impairment takeover range: -10.8–2.1%. Do not combine profiles or substitute small-workload ranges for loopback results.

Three slow-FIPS clients timed out at 120 s; cause unresolved. Logs/captures retained. Fresh-mesh segments stay separate, original failures visible. Stock persistence/cache policy and larger Negentropy reply budget differ; independent JSON reference, no Rust-versus-strfry codec-effect CPU claim.

[Capture control](capture-control/summary.json): three paired blocks at 100 offered events/s; no observed throughput penalty or significance claim. [Signal diagnosis](termination-diagnosis/README.md): Codex sent SIGTERM; internal reason unresolved. Owned service completed both full schedules/join in 5 h 2 min, polling every 45 s, zero further signals. Service inactive afterwards; no owned binostr containers remained. Cgroup differs from earlier tool runs; keep CPU/tails within matching context.

## Reproduction and publication decision

[Checkpoint JSON](checkpoint.json) lists campaigns/outcomes/raw paths. Evidence files hash retained captures, latencies, logs, binaries and manifests. Raw sources under `/home/yo/.cache/tmp`, about 5 GiB per full native variant. Preserve sources/pinned image archives before clearing cache. [Transport profile](../../docs/transport-profile.md) owns commands/pins/definitions. Regenerate with `python3 scripts/export_transport.py --source CAMPAIGN --output NEW_DIRECTORY`.

Descriptive publication gate closed. [Machine-readable assessment](publication-audit.json) verifies complete native/segmented-network schedule coverage, retained raw-file hashes, outcome counts, cleanup, compatible join and local checks. All-cells-successful remains false. Earlier all-pass wording conflated observed failures with missing execution evidence. Overload/lag, slow-network timeouts, capture gaps, unsupported stock takeover and shared-host scheduling limit claims. Remote CI not executed. Local checks passed: 86 Rust tests, clippy/fmt, independent codec/envelope vectors, eight Python accounting checks. Legacy getrusage peak RSS invalidated in processed reports. Controlled hardware/statistical ranking and production deployment require subsequent campaigns.

[Failure assessment](publication-assessment.md) records exclusions and unresolved causes. Per-campaign reports retain their historical `publication_complete: false`; they cannot establish global network/verification gates individually. Checkpoint and publication audit own final campaign-wide decision.

Contributor follow-up: [hosted CI](hosted-ci.json) passed; [durable archive](durable-archive.json) independently restored and verified. Current tracked corpus has documented synthetic provenance; original bytes/reports privately preserved. [Contributor closure](contributor-closure.json) records failed prerequisites followed by qualifying powered idle-start and completed fresh snapshot/three-run Criterion campaign. [Continuous host observations](host-observations.json) show shared-host variability; no causal speed ranking. Earlier transport results retain original scope and failures.

[Separate poi codec replication](../poi-publication/README.md) completed three publication-profile Criterion blocks after 2.93% CPU-busy quiet start. Full-validation ranges 0.07% to 4.59%; all raw samples and setup failure retained. No network rerun or cross-host pooling. Earlier shared-host variation and transport failures remain visible.
