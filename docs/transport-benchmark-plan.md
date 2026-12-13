# Controlled Nostr transport benchmark plan

Status: draft for review. Implementation paused. This change adds plan only.

Question: does binary encoding improve Nostr transport efficiency under controlled conditions?

Primary comparison uses same benchmark-only, in-memory Rust relay/client, changing codec and negotiated compression. Stock strfry supplies independent JSON reference. Production relay implementation and deployment study remain subsequent work.

## Scope and working rules

- Preserve NIP-01 identity/signatures, arbitrary tag strings, existing codec profiles.
- Reuse codecs, seeded loader/sampler, limits, validation, fixtures, Criterion and Python interop infrastructure.
- Use real TCP/WebSocket connections. Apply same workload, validation, caching, relay policy and resource limits across codecs.
- Keep FIPS external, pinned, independently runnable. Reuse upstream static chain and scripts. Change no FIPS source or tracked config.
- Keep strfry stock, pinned, external. Its storage/cache differences stay visible in reports.
- Start private and concrete. Add dependency, trait, process or module only for named requirement existing code cannot satisfy.
- One owner per rule. Units in names. Typed failures at boundaries. Bounded queues; observable lag, rejection, timeout and unknown write outcome.
- Comments explain surprising invariants. Docs state decisions, commands and limits once. README links owning docs.
- Tests prove distinct observable failures. Reuse fixtures; prefer small tables, independent expected values and scripted peers. Synchronize explicitly; avoid timing sleeps.
- Each implementation slice includes behavior, useful proof and owning docs. Simplify diff before moving on. Rough review target: 200 added handwritten Rust lines per commit, including tests. Coherent behavior/proof takes precedence over line count.
- No generic relay SDK, persistent Rust backend, custom cryptography/Negentropy, strfry fork, FIPS fork, dashboard, plugin system or new codec family.

## Audit inputs

Audit base: `ea6545cbff118450ebe6e727d72477305c545229`.

| Existing owner | Reuse or limitation |
|---|---|
| `src/event.rs`, `src/validation.rs` | Shared event, canonical ID, BIP-340 verification, event limits. Structure limits currently run after codec allocation. |
| `src/json.rs`, `src/cbor.rs`, `src/msgpack.rs`, `src/positional.rs` | Existing event mappings. CBOR/MessagePack share typed positional representation. |
| `src/stats.rs` | Codec registry and bounded event decode. Compression helpers measure offline streams. |
| `src/loader.rs`, `src/sampler.rs` | Stable loading, seeded sampling. Use seeded entry points. |
| `benches/common.rs` | Criterion profiles and seed. Synthetic fallback lacks valid IDs/signatures; exclude from transport publication path. |
| `tests/roundtrip.rs`, `tests/malformed.rs`, `vectors/interop-v1.json` | Semantic edge cases, hostile-input checks, independent encoding fixtures. Interop fixture is unsigned. |
| `examples/allocation_report.rs`, `examples/public_report.rs` | Separate allocation/timing processes, result metadata. Percentiles describe codec chunks, not network operations. |
| `scripts/record_criterion_run.py` | Compatible-run checks and retained evidence. Extend pattern; preserve old artifact schema. |
| `docs/methodology.md`, `CONTRIBUTING.md`, `data/README.md` | Fairness/reproduction requirements; corpus provenance unresolved. |

Audit verification: formatting passed. Offline tests blocked by uncached Notepack Git dependency. Local schema compilers, `tc`, capture tools and TUN absent. Installed FIPS identifies as `0.6.0-dev`, exact revision unverified. Docker socket inaccessible. These observations are prerequisites, not benchmark results.

Style references read from rustic-applesauce `docs/contributor-guidance`, commit `1166fbe254088abfe5ca2402e4a55a6e4ae47977`: [AGENTS.md](https://github.com/jodobear/rustic-applesauce/blob/1166fbe254088abfe5ca2402e4a55a6e4ae47977/AGENTS.md), [STYLE.md](https://github.com/jodobear/rustic-applesauce/blob/1166fbe254088abfe5ca2402e4a55a6e4ae47977/STYLE.md), [CONTRIBUTING.md](https://github.com/jodobear/rustic-applesauce/blob/1166fbe254088abfe5ca2402e4a55a6e4ae47977/CONTRIBUTING.md). Adopt behavior ownership, minimal mechanisms, caller-visible tests and single-source docs. Keep binostr's edition, formatting, validation library and contribution rules.

## Experiment contract

### Comparison matrix

| Axis | Required values |
|---|---|
| Rust codec | NIP-01 JSON, packed CBOR, MessagePack |
| Compression | Off; permessage-deflate with takeover both directions; permessage-deflate without takeover both directions |
| Reconciliation payload | Standard NIP-77 hex; experimental native raw bytes for CBOR/MessagePack |
| Network | Direct loopback; constrained direct path; actual FIPS chain, 1/2/3/4 hops |
| FIPS zero-hop reference | Both endpoints in node A namespace, direct loopback. No FIPS data hop; label explicitly. |
| Cache state | Fresh process/state baseline; explicitly warmed state diagnostic |
| Load | Fixed offered rate; bounded saturation; finite bulk/sync completion |
| Peer | Shared Rust relay for codec conclusions; separate stock-strfry JSON campaign |

Nine primary codec/compression cells per applicable scenario. Standard hex remains text for every codec, including binary codecs. Never apply event-tag hex packing to Negentropy payload strings.

Proposed raw scope for review: native CBOR byte string / MessagePack binary field, same NEG message shape and Negentropy bytes. JSON/raw is unsupported because JSON has no byte type. Adding common binary NEG carrier for JSON would require separate negotiated profile and framing comparison; exclude unless requested. Raw encoding is experimental, not standard NIP-77 interoperability.

Use one WebSocket message per protocol message. Keep identical logical boundaries, flush policy, TCP_NODELAY, concurrency and compression level/window where implementation exposes them. Native event batching remains separate diagnostic. Primary local connections use `ws://`; FIPS adds its own encryption. No claims about WSS/TLS cost.

### Equivalent execution

- Build signed datasets and expected operation schedule once. Replay identical IDs, order, filters, subscription IDs, payloads and initial sets across paired cells.
- Preload identical semantic store, prevalidated during setup. Same filter matching, selection/order/limit, replacement, duplicate and ephemeral-event policy for all codecs. Freeze supported policy in profile doc.
- Validate every received EVENT/AUTH event with existing bounded decode, structure, ID and signature checks. Apply AUTH challenge/relay/time checks separately. Receiving clients validate delivered events too.
- Default disables serialized-response, query-result and signature caches. Store/index ownership shared. Warmed diagnostic follows identical reset/warm-up policy across codecs; record cache policy hash.
- Same bounded queues, outstanding operations and worker count. Report drop/lag/backpressure; never improve throughput by silently skipping work.
- Freeze AUTH epoch and challenge sequence per comparison block; record them. Reconnect creates fresh challenge and compression state. Known benchmark keys only.
- Setup includes fixture generation, preload and route convergence. Record setup separately. Connection/auth/reconnect costs belong to scenarios that exercise them.
- Warm-up uses disjoint event IDs. Reset semantic state/counters before measurement. Cold-session and steady-session compression history recorded separately; never warm only one codec.

### Workload manifest

Sizes below are proposed defaults, configurable and stored with results. Smoke uses smaller counts; never cite smoke as publication evidence.

| Scenario | Inputs and completion proof |
|---|---|
| Mixed traffic | Seeded signed event pool plus operation trace. Publish, fetch, live delivery, COUNT, AUTH and reconnect rates explicit. Separate legacy-corpus replay from synthetic mix; publish actual mix. |
| Individual kinds | Existing `0, 1, 3, 4, 7, 10002, 30023`, plus signed encrypted-message fixtures. Preserve unknown kinds in corpus replay. Every reported kind states sample count. |
| Large filters | ID/author/tag lists of 1/64/1024 items; multiple OR filters; time bounds and limit. Oracle supplies exact IDs and distinct count. Frame-limit rejection explicit. |
| Encrypted messages | Public, versioned valid ciphertext fixtures, documented source/license, size/padding distributions. Signed outer events. No repeated filler labeled encrypted; decryption cost outside transport result. |
| Subscriptions/live feed | 1/16/64 clients, bounded subscriptions, known overlap/fan-out. Register before publishing; EOSE separates snapshot/live. All expected recipients validate delivery. |
| Reconnect | Controlled socket close during idle/live/sync; reconnect, re-AUTH, resubscribe, catch-up, duplicate accounting. Preserve unknown publish outcomes. |
| Bulk | 1k/10k/50k events; bounded pipelining. Timed completion requires all expected events validated, not queued or merely sent. |
| NIP-77 | 0/50/90/99/100% overlap, empty/disjoint/identical sets, equal timestamps, bounded messages, concurrent session IDs. Reconcile then upload/download missing events through same connection. |

Full campaign expands all supported cells for each selected workload. Pair hex/raw with identical Negentropy input and subsequent event-transfer schedule. CLI prints case list/count before running. Filters select subsets explicitly; report coverage and omissions.

### Measurement definitions

| Metric | Definition / evidence |
|---|---|
| Application bytes | Complete serialized protocol payloads per direction, before WebSocket compression. |
| WebSocket bytes | Actual frame headers, masking keys, compressed payloads, fragmentation and control frames. Handshake bytes separate and included in session total. |
| Network bytes/packets | Capture at declared layer. Include TCP ACKs/retransmits and FIPS underlay overhead. Store original packet lengths, capture-drop stats, interface/direction and offload config. |
| Aggregate hop bytes | Sum observed TX on each unique directed underlay link once. Receiver RX is cross-check, never added again. No payload-size-times-hop estimate. |
| Idle mesh traffic | Equal-duration idle windows before/after case, same topology/shaping. Retain gross traffic and idle rates. Report estimated incremental traffic separately, with uncertainty and negative estimates visible. |
| CPU | User/system CPU seconds and wall-normalized utilization for client, relay and each FIPS daemon. Driver/capture overhead separate. |
| Allocations | Endpoint full-path allocation/reallocation counts and requested bytes in separate instrumented release run. Same workload/config fingerprints as timing run. External FIPS/strfry allocations unavailable unless existing independent tooling measures them. |
| Memory | Per-process peak RSS and sampled simultaneous total; sampling cadence recorded. Sum of individual peaks never called simultaneous peak. |
| Validated throughput | Unique expected events validated and accepted per second. Fan-out deliveries counted separately from unique events. Rejects, duplicates, lag and timeouts separate. |
| Latency | Operation start through validated completion; publish includes OK, fetch includes all expected validated events/EOSE. Live feed correlates endpoint logs on shared host monotonic clock. No extra wire ACK added for measurement. Record scheduled-start queue delay; avoid coordinated omission. |
| Tails | Per-run p50/p95/p99 from raw operation samples. Report sample count, censored/time-out operations. Never average percentiles into pooled percentile. |
| Sync time | NEG start through verified target-set convergence. Reconciliation, missing-event transfer and total duration/bytes separate. |

No physical-wire-byte claim beyond capture layer. Record GRO/GSO/TSO and packet-capture limitations; packet counts invalid when capture/offload state prevents interpretation.

### Result contract

- Versioned JSON authoritative; raw latency JSONL/CSV and captures retained locally with hashes. Generated concise Markdown compares matching cases.
- Manifest records source/dirty state, executable and lockfile hashes, toolchain, kernel/host/CPU, power/thermal notes, commands, seeds, dataset/schedule/config hashes, library features, external revisions and image digests.
- Case records peer implementation, codec/profile, requested/negotiated compression, workload/cache policy, load, topology/hops, impairment units/scope and timing boundaries.
- Execution outcome separate from evidence origin. Outcomes include success/failed/unsupported/unavailable; metrics identify measured/simulated/unavailable and reason. Unavailable values are null, never zero.
- Real daemon measurements under netem are measured results in emulated network. Arithmetic models, if retained at all, are simulated. Neither implies physical multi-host deployment evidence.
- Capture-loss or route-proof failure invalidates affected metric/case. Preserve partial evidence and failure reason; exclude from successful comparisons.
- Aggregation rejects different workload, validation/cache policy, revision/build, compression parameters or measurement definitions. Cross-peer/host comparisons remain separate series.

## Implementation map

Create files only when owning slice needs them. Names below define intended ownership, not scaffolding to generate upfront.

| Path | Responsibility |
|---|---|
| `AGENTS.md`, `STYLE.md` | Short binostr-specific guidance, if approved with plan. Point to CONTRIBUTING/methodology. No copied architecture inventory. |
| `src/protocol.rs` | Shared message/filter model and codec adapters using existing event representations. Split only if real size warrants it. |
| `examples/transport_bench.rs` | Benchmark CLI; client, relay and allocation modes. Benchmark-only entry point. |
| `examples/transport/` | Private workload, session, measurement, reconciliation code. One owner each, no public transport framework. |
| `transport.toml` | Smoke/publication profiles, network/workload parameters, external pins. |
| `scripts/transport_bench.py` | Python-stdlib preflight, process/campaign lifecycle, upstream FIPS invocation, capture and report commands. Split FIPS helper only if needed. |
| `scripts/test_transport_bench.py` | Small independent accounting/aggregation checks added with owner. |
| `tests/protocol.rs`, `vectors/transport-v1.json` | Cross-codec semantics and deterministic message vectors; reuse existing fixture content. |
| `docs/transport-profile.md` | Wire semantics, negotiation, raw experiment, policies and resource bounds. |
| `docs/methodology.md` | Measurement definitions and inference limits. |
| `results/transport/` | Separate campaign artifacts. Preserve existing codec result files. |

## Phases and acceptance gates

Run phases in order. Each phase may contain several coherent commits. No implementation until plan review.

### 1. Reproducible foundation and dependency proof

Files: Cargo manifest/lock, `rust-toolchain.toml`, `transport.toml`, private workload code, concise guidance/profile docs.

- [ ] Restore runnable baseline with locked dependencies/schema compilers; record pre-existing failures. Keep unrelated codec upgrades outside change.
- [ ] Inspect locked WebSocket candidates for both-direction PMD negotiation, frame access and dictionary reset. Prove required behavior in smallest real connection before committing dependency choice. Prefer one implementation; no handwritten WebSocket stack.
- [ ] Select existing maintained Rust Negentropy V1 library. Verify stock-strfry interoperability/version and bounds before relying on it.
- [ ] Pin exact external FIPS/strfry commits, submodules/build recipe, images and tools. Accept external checkout paths; verify revision, clean source and binary identity. Never trust version banner alone.
- [ ] Add seed/epoch manifest and signed synthetic fixtures with `secp256k1`; reuse existing ID computation. Freeze RNG/version, signing randomness and selection order. Optional tracked corpus keeps provenance warning.
- [ ] Add short AGENTS/STYLE guidance only for rules that change work here. Keep current validation library/formatting. No imported GSD workflow or unrelated SDK architecture.

Proof: same seed/config produces byte-identical signed fixture manifest twice; existing validator accepts all events. Small WS proof observes PMD frames and both takeover modes. Negentropy reference exchange succeeds. Missing prerequisite has actionable reason.

Gate: exact dependency/pin choices documented; nine-cell transport support proven feasible. Any unsupported library capability revises plan before bulk implementation.

### 2. Small real-WebSocket publish/fetch slice

Files: `src/protocol.rs`, `src/lib.rs`, benchmark entry/private session code, protocol tests/vectors, Python interop checker.

- [ ] Add EVENT publish/delivery, REQ, OK, EOSE and CLOSE message/filter semantics. Reuse shared positional event serde internally; never wrap binary event as opaque nested blob to avoid adapter work.
- [ ] Add minimal in-memory store and real TCP/WS client/server. One implementation for all codecs; same validation, filter selection, no-cache defaults and bounded queues.
- [ ] Run publish, fetch and validation through all nine cells. Client text frames for standard JSON, binary frames for binary profiles. Explicit experimental subprotocol/version selection.
- [ ] Persist opening handshake and observed frame/compression evidence. Check actual RSV1, payload transforms, sender/receiver takeover parameters and fresh dictionary after reconnect. Reject silent downgrade.
- [ ] Extend independent Python decoding for new JSON/CBOR/MessagePack envelopes. Preserve existing interop vectors.

Proof: signed publish/fetch oracle matches across codecs; changed content/signature rejected; denied PMD cannot appear compressed; repeated-message probe distinguishes retained/reset dictionaries. Fragmentation and oversized decompressed message fail safely through real connection.

Gate: real validated round trip, nine cells, no codec-specific bypass/cache. Small runtime/code remains sufficient for next phase.

### 3. Wire and process evidence

Files: private measurement code, orchestration/report script, focused script tests, methodology.

- [ ] Record raw operation samples and client/relay process CPU/RSS. Use separate allocation-instrumented executable path; exclude counters from timing binary.
- [ ] Count actual WS writes/reads below compression. Capture network traffic and identify process/flow/interface boundaries. Retain handshake/control/ACK/retransmit totals.
- [ ] Add measured throughput/tails/sync-stage fields, missing values/reasons and compatibility checks. Stop/timeout produces partial artifact rather than success.
- [ ] Add one small known-packet accounting fixture with independent totals. Reject capture drops/inconsistent units and duplicate TX/RX inclusion.

Proof: frame totals reconcile with observed bytes at matching layer; packet fixture catches double counting. Timeout/invalid event cannot inflate useful throughput. Allocation join rejects mismatched workload/build. Compatible-run fixture aggregates; one incompatible field rejects.

Gate: one loopback campaign yields machine-readable, independently checkable bytes/resources/latencies. No placeholder zero metrics.

### 4. Protocol coverage and stock-strfry reference

Files: shared protocol/filter owner, private session code, external-peer orchestration, profile docs.

- [ ] Add AUTH challenge/response and NIP-42 checks; COUNT exact result and refusal. Include CLOSED/NOTICE only where scenarios need them.
- [ ] Enforce snapshot/live distinction, multi-filter OR/dedup/limit, duplicate publish and configured replacement/ephemeral policy. Same implementation across codecs.
- [ ] Run same JSON client/fixtures against pinned unmodified strfry. Reset database/cache state per recorded policy; retain strfry validation and admission settings. Never use verification-bypass flags for benchmark claims.
- [ ] Probe capabilities and actual PMD parameters. Missing COUNT/AUTH/PMD mode becomes explicit unsupported cell, not patched strfry or hidden proxy behavior.

Proof: wrong AUTH challenge/relay rejected; old challenge fails after reconnect. Overlapping filters produce independently expected IDs/count, not sum of overlapping matches. Shared subset succeeds against stock strfry.

Gate: Rust supports required EVENT/REQ/OK/AUTH/COUNT flows. Independent JSON reference exists for supported cases. Reports distinguish relay/storage implementation cost from codec effect.

### 5. End-to-end reconciliation

Files: private reconciliation code, protocol vectors, Negentropy interoperability checks.

- [ ] Add NEG-OPEN/MSG/CLOSE/ERR around selected library. Bound active sessions, frames, memory and lifetime.
- [ ] Keep standard hex path intact across codecs. Add separately negotiated raw-byte CBOR/MessagePack fields without changing Negentropy algorithm/settings.
- [ ] Discover differences, fetch missing events with bounded REQ, upload with EVENT/OK, validate received events and verify final sets. Include same-connection interleaved transfers.
- [ ] Measure reconciliation-only, transfers and total convergence. Freeze snapshot for finite sync; handle subsequent live updates in distinct scenario.
- [ ] Cross-check standard JSON/hex exchange against compatible pinned stock strfry. Preserve unsupported-version evidence.

Proof: empty/equal/disjoint/partial-overlap and equal-timestamp cases match independent set differences. Hex/raw discover same IDs. Missing-event transfer failure prevents sync success. Reconnect discards stale NEG session and resumes according to explicit policy.

Gate: complete validated convergence, not merely completed NEG exchange. Standard and experimental results labeled separately.

### 6. Realistic traffic and lifecycle workloads

Files: private workload/session code, `transport.toml`, signed fixture manifest.

- [ ] Implement workload table using shared operation runner. Add only missing kinds/fixtures; reuse existing corpus/category infrastructure.
- [ ] Add fixed-rate mixed/live loads and bounded saturation/bulk runs. Record intended versus actual issue time, outstanding operations and recipient delivery counts.
- [ ] Script subscription registration, controlled disconnect, reconnect/auth, catch-up and slow subscriber. Use protocol barriers/readiness, not arbitrary sleeps.
- [ ] Freeze expected sets/counts before execution; preserve original event identity. Validate ciphertext provenance and outer signatures.

Proof: immediate EOSE/OK cannot race listener registration; live event arrives after EOSE; reconnect catches gap without counting duplicates as new work. Slow consumer produces observable backpressure/lag with bounded queues. Missing fixture/kind never silently substitutes filler.

Gate: workload matrix runs across nine cells with identical manifests/policies. Every scenario states finite completion or timed-window success criterion.

### 7. External FIPS chain and constrained networks

Files: binostr orchestration, config and methodology/profile docs. No FIPS source changes.

- [ ] Accept pinned external checkout. Run upstream `testing/scripts/build.sh`, `testing/static/scripts/generate-configs.sh chain`, chain Compose profile and `ping-test.sh chain`. Use supported run suffix/project isolation; preserve independently runnable upstream commands.
- [ ] Run endpoints in node namespaces via exec or namespace-sharing containers; same benchmark binary/config. Resolve generated `<npub>.fips` names inside nodes. Do not expose endpoint through host port mapping.
- [ ] Cover node A loopback reference and A-to-B/C/D/E paths, plus reverse-path verification. Store resolved FIPS IPv6 addresses, route/peer state, active path and endpoint bind addresses.
- [ ] Reuse upstream `netem.sh` for delay/jitter/loss, retain `status` evidence. Config supports bandwidth, per-egress delay, jitter and loss independently. Verify pinned script support before passing flags. If rate option absent, add minimal binostr-owned `tc` composition without replacing upstream topology/scripts. Record effective qdisc tree and rate scope.
- [ ] Add constrained direct-path control using two local namespaces and same shaping parameters, bypassing FIPS explicitly. Keep this topology separate from upstream chain; no reusable network simulator.
- [ ] Proposed profiles: clean; 10 Mbit/s, 10 ms egress delay, 2 ms jitter, 0.1% loss; 1 Mbit/s, 50 ms egress delay, 10 ms jitter, 1% loss. Apply to stated underlay interfaces; configured delay is not end-to-end RTT. Parameters configurable; record stochastic seed when supported and actual observed impairment.
- [ ] Allow only configured neighbor FIPS underlay peers. Bind app listeners to FIPS address; block application-port Docker IPv4/IPv6 access, published ports and non-neighbor peering. Capture proof of no shortcut. Stop intermediate node/required edge and confirm established app path fails.
- [ ] Establish mesh readiness with upstream ping tests before timing. Stop health probes during timed window. Record equal-duration idle windows around cases; keep all five nodes and background services consistent.
- [ ] Capture each node's underlay TX once, classify actual directed neighbor flows and count gross bytes/packets across links. RX corroborates. Retain endpoint WS and FIPS TUN totals separately; collect CPU/RSS per daemon.
- [ ] Cleanup only run-owned processes, qdiscs, captures and containers, including on failure. Caller-owned external setup remains intact.

Proof: upstream chain/ping works unmodified; direct Docker app connection fails while `.fips` succeeds. Required-hop interruption breaks traffic. Nonzero cases traverse observed 1/2/3/4-hop paths. Known transfer has per-hop evidence; aggregate never includes receiver copy. Idle total and incremental estimate remain distinct.

Gate: real FIPS results for every hop 1–4 plus explicit zero-hop control, with route proof, all shaping knobs and accounting. Missing privileges/TUN yields unavailable record; arithmetic hop simulation never satisfies gate.

### 8. Repeatable campaign, reports and final simplification

Files: orchestration/report owner, config, `results/transport/`, README, methodology, CONTRIBUTING and CI.

- [ ] Provide `python3 scripts/transport_bench.py doctor`, `setup`, `run --profile smoke`, `run --profile publication`, `report --campaign <path>`. These are planned interfaces, unavailable until implementation. Preflight prints pins, privileges, case count and missing capabilities without modifying host. Setup handles builds; timing run uses prepared artifacts.
- [ ] Smoke runs all nine basic cells and one small full sync. Full campaign uses release builds, fresh-state resets, 5 s warm-up and at least 30 s measured window for streaming. Finite workloads use completion time and explicit timeout.
- [ ] Run at least three independent repetitions per required cell. Use seeded randomized order within comparison blocks; keep payload generation/order fixed. Store raw per-run samples and scheduling seed. Repeat more when uncertainty prevents claimed distinction.
- [ ] Report per-run metrics, medians, ranges and confidence intervals with method/sample count. Bootstrap independent run/block summaries, not millions of correlated events. Three runs provide weak uncertainty evidence; say so. Keep Criterion for codec microbenchmark claims.
- [ ] Compare each binary codec to JSON under matching compression/network/workload, then uncompressed JSON reference separately. Show byte savings alongside CPU/memory/latency/sync regressions, errors and omitted cells. Keep strfry reference in separate rows/series.
- [ ] Add deterministic local correctness/smoke CI and opt-in privileged FIPS campaign. Pin CI toolchain/actions/images; use locked builds. Never make shared-runner performance ranking a pass/fail gate.
- [ ] Run existing contributor checks and interop; regenerate old codec reports only if measurement/codec code changed, with original artifacts preserved. Prose-only plan/guidance needs link/claim/diff checks, no Rust build.
- [ ] Remove unused helpers, repeated policy, speculative configuration, redundant tests/docs and incidental dependencies. Keep failure proofs and evidence needed to reproduce claims.

Gate: clean-revision campaign reproducible from documented local commands; reports regenerate from retained JSON; missing/failed cells visible. Required FIPS evidence obtained before calling whole transport project complete.

## Test budget

Every added test states which incorrect result it would catch. Prefer one parameterized case across codecs/compression to copied suites. Test fixture/config generation only where mismatch changes validity or comparability.

Skip getter/default assertions, tests duplicating implementation calculations, mock-only claims about wire compression, static string/file-presence tests, timing sleeps and snapshots of prose. Production performance claims require retained runtime evidence, not test count.

Useful proof owners: event fidelity and mutation rejection in existing validation/round-trip infrastructure; message semantics in protocol tests; negotiation/lifecycle through real WS peers; set convergence against independent expected IDs; wire sums against known packets; FIPS route through interruption and capture; aggregation compatibility through small JSON fixtures.

## Review decisions

1. Approve experimental raw scope: native CBOR/MessagePack fields, standard JSON/hex baseline. A JSON/raw carrier would add separate protocol work.
2. Approve proposed workload sizes and impairment profiles; all remain explicit config values.
3. Approve concise root AGENTS/STYLE docs during phase 1, keeping detailed method in existing owning docs.

External revision/library selections require phase-1 capability proof; no invented versions in plan. Implementation stops on failed architectural assumption rather than hiding substitution.

## Claim boundary

Successful result establishes transport efficiency for these implementations, profiles, workloads and controlled networks. Shared Rust relay isolates codec/compression effects under stated policies. Stock strfry checks independent JSON behavior and supplies deployment-shaped reference with different storage/cache costs.

It does not establish that binary transport improves a production relay. That requires subsequent production implementation, operational workloads and deployment measurements. Preserve any CPU, memory, tail-latency, synchronization or interoperability regression even when wire bytes improve.

## External references

- [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), [NIP-42](https://github.com/nostr-protocol/nips/blob/master/42.md), [NIP-45](https://github.com/nostr-protocol/nips/blob/master/45.md), [NIP-77](https://github.com/nostr-protocol/nips/blob/master/77.md). Pin spec revisions alongside implementation evidence.
- [RFC 7692](https://www.rfc-editor.org/rfc/rfc7692.html). Negotiated parameters and observed compressed messages both required.
- [FIPS static setup](https://github.com/jmcorgan/fips/blob/master/testing/static/README.md), [chain](https://github.com/jmcorgan/fips/blob/master/testing/static/configs/topologies/chain.yaml), [netem](https://github.com/jmcorgan/fips/blob/master/testing/static/scripts/netem.sh). Audited upstream documents describe five-node chain and egress netem; bandwidth flag not assumed.
- [Stock strfry](https://github.com/hoytech/strfry). Probe exact pinned capabilities, retain unmodified implementation.
