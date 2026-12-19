# Controlled Nostr transport benchmark plan

Status: implementation and predeclared campaigns executed. Full native timing/allocation schedules each recorded 909 cells; 905 valid pairs. Actual FIPS 0–4-hop clean and 1–4-hop shaped campaigns retained. Descriptive publication gate closed after raw-evidence and local verification audit. Failures, overloads, capture gaps and unsupported stock-strfry takeover remain explicit; all-cells-successful is false. [Results and acceptance gaps](../results/transport/README.md); [commands and limits](transport-profile.md).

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

Initial audit, 2026-12-14: formatting passed; offline tests blocked by uncached Notepack Git dependency. Schema compilers, `tc`, capture tools and TUN absent; Docker socket inaccessible. Installed FIPS version banner lacked revision proof. Recheck prerequisites at execution; historical observations are not current capability results.

Style references: rustic-applesauce [AGENTS.md](https://github.com/jodobear/rustic-applesauce/blob/1166fbe254088abfe5ca2402e4a55a6e4ae47977/AGENTS.md), [STYLE.md](https://github.com/jodobear/rustic-applesauce/blob/1166fbe254088abfe5ca2402e4a55a6e4ae47977/STYLE.md), contribution guidance at same commit. Borrow behavior ownership, minimal mechanisms and caller-visible proofs. Keep binostr's edition, formatting, validation library and contribution rules.

## Experiment contract

### Comparison matrix

| Axis | Required values |
|---|---|
| Rust codec | NIP-01 JSON, packed CBOR, MessagePack |
| Compression | Off; permessage-deflate with takeover both directions; permessage-deflate without takeover both directions |
| Reconciliation payload | Standard NIP-77 hex; experimental native raw bytes for CBOR/MessagePack |
| Network | Direct loopback; constrained direct path; actual FIPS chain, 1/2/3/4 hops |
| FIPS zero-hop reference | Both endpoints in node A namespace, direct loopback. No FIPS data hop; label explicitly. |
| Cache state | Reset semantic state, fixed warmed-code policy; warmed semantic caches diagnostic only |
| Load | Fixed offered rate; bounded saturation; finite bulk/sync completion |
| Peer | Shared Rust relay for codec conclusions; separate stock-strfry JSON campaign |

Nine primary codec/compression cells per applicable scenario. Standard hex remains text for every codec, including binary codecs. Never apply event-tag hex packing to Negentropy payload strings.

Raw scope: native CBOR byte string / MessagePack binary field, same NEG message shape and Negentropy bytes. JSON/raw unsupported in this profile. Additional JSON binary carrier outside scope. Standard JSON/hex is interoperability baseline; binary envelopes remain experimental even when carrying hex.

Use one WebSocket message per protocol message. Keep logical boundaries, flush policy, TCP_NODELAY, concurrency, compression level/window and compression threshold equivalent. Record any fixed library settings. JSON accepts ordinary WebSocket upgrade without custom subprotocol; binary/raw profiles require explicit version negotiation. Native batching separate diagnostic. Primary connections use `ws://`; no WSS/TLS cost claim.

### Equivalent execution

- Build signed datasets and expected operation schedule once. Replay identical IDs, order, filters, subscription IDs, payloads and initial sets across paired cells.
- Preload same semantic store, prevalidated during setup. One filter/policy owner follows pinned NIP-01: AND within filter, OR across filters, empty lists match nothing, inclusive time bounds, initial-query limit only, newest-first with lowest-ID tie break, dedup by ID. Apply replacement/addressable and ephemeral rules before deriving expected stored sets.
- Reuse existing structure, ID and signature validation on every received EVENT/AUTH and every delivered event. Message adapters enforce envelope/inflation limits; event-only bounded decode insufficient. Cap compressed/inflated bytes, nesting, collections, subscriptions, store events/bytes, queued bytes and outstanding work. Size caps admit same semantic workload in all codecs; rejection-only cases separate.
- Default disables serialized-response, query-result and signature caches. Store/index ownership shared. Warmed diagnostic follows identical reset/warm-up policy across codecs; record cache policy hash.
- Same bounded queues, outstanding operations and worker count. Report drop/lag/backpressure; never improve throughput by silently skipping work.
- Receiver checks original subscription/oracle and intended recipient after validation. Valid but misrouted events fail case. Record offered operations never issued because capacity exhausted; latency of completed operations alone cannot describe overload.
- Build AUTH for actual connection challenge, relay URL and current recorded timestamp. Rust peers may use same challenge stream/epoch within paired block; stock strfry controls its challenges. Freeze ordinary event fixtures, retain runtime AUTH transcript separately. Reconnect requires new challenge; kind 22242 never enters store, fan-out or sync sets.
- Setup includes fixture generation, preload and route convergence. Record setup separately. Connection/auth/reconnect costs belong to scenarios that exercise them.
- Warm code using disjoint IDs; drain operations, restore semantic store and reset counters. Primary session starts fresh after warm-up, with empty compression history. Warm-session diagnostic records identical logical prelude; semantic-cache policy unchanged. Record process RSS high-water scope, including setup if OS counter cannot reset.

### Workload manifest

Sizes below are proposed defaults, configurable and stored with results. Smoke uses smaller counts; never cite smoke as publication evidence.

| Scenario | Inputs and completion proof |
|---|---|
| Mixed traffic | Seeded signed event pool plus operation trace. Publish, fetch, live delivery, COUNT, AUTH and reconnect rates explicit. Separate legacy-corpus replay from synthetic mix; publish actual mix. |
| Individual kinds | Existing `0, 1, 3, 4, 7, 10002, 30023`, plus signed encrypted-message fixtures. Preserve unknown kinds in corpus replay. Every reported kind states sample count. |
| Large filters | ID/author/tag lists of 1/64/1024 items; multiple OR filters; time bounds and limit. Oracle supplies exact IDs and distinct count. Frame-limit rejection explicit. |
| Encrypted messages | Seeded, valid NIP-04 and NIP-44/NIP-59 outer-event fixtures from pinned existing implementation or licensed vectors. Record source, padding/size distributions; no custom encryption. Fixture generation/decryption outside timed transport. If unavailable, record gap rather than repeated filler. |
| Subscriptions/live feed | 1/16/64 clients, bounded subscriptions, known overlap/fan-out. Wait for EOSE on snapshot-disabled subscription before publishing; Nostr has no separate subscription ACK. All expected recipients validate delivery. |
| Reconnect | Controlled socket close during idle/live/sync; reconnect, re-AUTH, resubscribe, catch-up, duplicate accounting. Preserve unknown publish outcomes. |
| Bulk | 1k/10k/50k events; bounded pipelining. Timed completion requires all expected events validated, not queued or merely sent. |
| NIP-77 | 0/50/90/99/100% overlap plus empty sets; define overlap as intersection/union. Use policy-compatible stored sets, equal timestamps, concurrent IDs. Exclude ephemeral/AUTH and conflicting replacement versions from finite union oracle. Complete missing-event transfers on same connection. |

Coverage is enumerated, not Cartesian. Required loopback suite runs all nine cells for mixed traffic, each listed kind, encrypted fixtures, large filters, subscriptions, reconnect, bulk and every sync-overlap case. Size/client-count variants vary one factor against documented base case. Network suite runs fixed mixed and 90%-overlap full-sync cases across all nine cells at each configured path/shaping profile; raw sync adds six binary-codec cells. Cache, saturation and further workload/network combinations are diagnostics.

Manifest lists base counts, mix weights, rate, queue limits, timeout, repetitions and case IDs before publication. Expose `run --dry-run` with case count, lower-bound duration and disk estimate. Omitted required cases keep campaign incomplete. Pair hex/raw with same Negentropy inputs, raw-byte frame budget and sorted missing-ID batches. Transfer batching follows ID count, independent of encoded size.

### Measurement definitions

| Metric | Definition / evidence |
|---|---|
| Application bytes | Complete serialized protocol payloads per direction, before WebSocket compression. |
| WebSocket bytes | Actual frame headers, masking keys, compressed payloads, fragmentation and control frames. Handshake bytes separate and included in session total. |
| Network bytes/packets | Capture at declared layer. Include TCP ACKs/retransmits and FIPS underlay overhead. Store original packet lengths, capture-drop stats, interface/direction and offload config. |
| Aggregate hop bytes | Sum observed TX per unique directed underlay edge once, both directions. Report selected-path total and whole five-node mesh total separately. Receiver RX corroborates; never add it or TUN/bridge copies. |
| Idle mesh traffic | Equal-duration idle windows before/after case, same topology/shaping. Retain gross traffic and idle rates. Report estimated incremental traffic separately, with uncertainty and negative estimates visible. |
| CPU | User/system CPU seconds and wall-normalized utilization for client, relay and each FIPS daemon. Driver/capture overhead separate. |
| Allocations | Rust global-allocator requests across endpoint path in separate release run. Native allocator/backend gaps explicit. Same source/dependencies/toolchain/profile/workload; instrumented executable identity differs. FIPS/strfry allocation counts unavailable unless independent tooling measures them. |
| Memory | Per-process peak RSS and sampled simultaneous total; sampling cadence recorded. Sum of individual peaks never called simultaneous peak. |
| Validated throughput | Unique expected events validated and accepted per second. Fan-out deliveries counted separately from unique events. Rejects, duplicates, lag and timeouts separate. |
| Latency | Schedule/start before encoding through validated completion. Publish includes successful OK; REQ completion requires oracle IDs plus EOSE, which alone proves no completeness. Live delivery logs share host CLOCK_MONOTONIC, not process-relative Instant epochs. Retain scheduled/actual start and completion; no extra wire ACK. |
| Tails | Per-run p50/p95/p99 from raw operation samples. Report sample count, censored/time-out operations. Never average percentiles into pooled percentile. |
| Sync time | End-to-end start includes filter selection/index construction unless explicitly cached; also report NEG wire exchange, transfer and validated convergence. Stage intervals may overlap, so total is not their sum. Bytes partition by message class, plus other session overhead. |

No physical-wire claim beyond capture layer. Record snaplen, capture position relative to qdisc, qdisc drops and GRO/GSO/TSO. Observe actual transmitted bytes; simulated dropped-on-link bytes are not inferred wire measurements. Compare low-rate instrumented/control runs once; if capture/logging changes throughput materially, isolate overhead before campaign.

Record common measurement start/end for bytes, CPU and throughput; session/setup totals separate. Streaming issues for fixed window, then bounded drain. Throughput denominator includes drain through completion or cutoff; unresolved work stays failed/censored. Retain offered-window and drain duration. Normalize flanking idle rates to actual measurement duration when estimating incremental mesh traffic.

### Result contract

- Versioned JSON authoritative; raw latency JSONL/CSV and captures retained locally with hashes. Generated concise Markdown compares matching cases.
- Manifest records clean source/build identity, lockfile hash, toolchain/features, kernel/host/CPU, power/thermal notes, commands, seeds, dataset/schedule/config hashes, external revisions/images and instrumented executable identities. Keep large captures/samples outside tracked source tree so collecting evidence cannot dirty publication revision.
- Case records peer implementation, codec/profile, requested/negotiated compression, workload/cache policy, load, topology/hops, impairment units/scope and timing boundaries.
- Execution outcome separate from evidence origin. Outcomes include success/failed/unsupported/unavailable; metrics identify measured/simulated/unavailable and reason. Unavailable values are null, never zero.
- Real daemon measurements under netem are measured results in emulated network. Arithmetic models, if retained at all, are simulated. Neither implies physical multi-host deployment evidence.
- Capture loss invalidates byte/packet metrics; route failure invalidates FIPS case. Preserve other valid metrics and failure evidence. Failed/unsupported/unavailable cells remain in coverage report; never rank only fastest completed subset.
- Repetition aggregation requires same peer, codec, payload mode, actual PMD parameters, dataset, policy, network, build variant and definitions. Paired comparisons may vary only named experimental axis. Baseline regression comparison may vary source revision explicitly; other contract fields must match. Timing/allocation join checks shared build inputs, not equal executable hashes. Host/peer series stay separate.

## Implementation map

Create files only when owning slice needs them. Names below define intended ownership, not scaffolding to generate upfront.

| Path | Responsibility |
|---|---|
| `AGENTS.md`, `STYLE.md` | Short binostr-specific guidance. Point to CONTRIBUTING/methodology; avoid copied architecture inventory. |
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

Checked boxes mean implemented and exercised; failed outcomes and unavailable metrics remain explicit acceptance gaps. Execution authorized. Record verified progress below. Coherent Conventional Commits on feature branch; stage named files after reviewing diff. Keep implementation, evidence and owning docs together; no push/merge implied.

### 1. Reproducible foundation and dependency proof

Files: Cargo manifest/lock, `rust-toolchain.toml`, `transport.toml`, private workload code, concise guidance/profile docs.

- [x] Restore runnable baseline with locked dependencies/schema compilers; record pre-existing failures. Keep unrelated codec upgrades outside change.
- [x] Inspect WebSocket candidates for both-direction PMD, frame access and dictionary reset. Prove these in smallest real connection before choosing dependency; retain useful probe in eventual shared path. Codec matrix belongs to phase 2.
- [x] Select existing maintained Negentropy V1 library; verify bounded reference vectors and two-library-instance exchange. Check pinned strfry protocol version in source; actual cross-peer exchange belongs to phase 5.
- [x] Pin external FIPS/strfry commits, submodules, build inputs, image content IDs and tools. Accept external checkout paths; verify source and binary identity. Run prepared immutable images in publication; upstream mutable `latest` tag alone is not pin.
- [x] Add seed/epoch manifest and signed synthetic fixtures with `secp256k1`; reuse existing ID computation. Freeze RNG/version, signing randomness and selection order. Optional tracked corpus keeps provenance warning.
- [x] Add short AGENTS/STYLE guidance only for rules that change work here. Keep current validation library/formatting. No imported GSD workflow or unrelated SDK architecture.

Proof: same seed/config produces identical signed fixture manifest twice; existing validator accepts all events. Small WS probe observes compression/dictionary behavior in both directions; Negentropy vectors/exchange pass. Prerequisite failure actionable.

Gate: selected dependencies demonstrate required capabilities without full protocol/client implementation. Record unresolved external compatibility; never claim phase-2/5 proof from phase-1 probes.

### 2. Small real-WebSocket publish/fetch slice

Files: `src/protocol.rs`, `src/lib.rs`, benchmark entry/private session code, protocol tests/vectors, Python interop checker.

- [x] Add EVENT publish/delivery, REQ, OK, EOSE and CLOSE using shared filter/store rules above. Reuse positional event serde; reject trailing items under transport profile. Keep protocol adapters limited to benchmark requirements.
- [x] Add minimal in-memory store and real TCP/WS client/server. One implementation for all codecs; same validation, filter selection, no-cache defaults and bounded queues.
- [x] Run all nine cells. Standard JSON text frames work without custom subprotocol; binary profiles use negotiated version. Enforce message/decompression/queue bounds before accumulation and avoid codec-specific size exclusions.
- [x] Persist handshake and observed frames per direction, including actual compressed-message count. Verify RSV1 on first data fragment only, reconstructed payload and takeover parameters. Independent inflater probe checks cross-message history/reset; size reduction or absent `no_context_takeover` alone proves neither. Fresh connection resets state. Reject silent downgrade; PMD may legitimately leave messages uncompressed, so record threshold/observations.
- [x] Extend independent Python decoding for new JSON/CBOR/MessagePack envelopes. Preserve existing interop vectors.

Proof: signed publish/fetch oracle matches; altered ID/signature rejected; denied PMD cannot appear compressed. Probe demonstrates actual history use when enabled and independence when disabled in both directions. Valid fragmentation round-trips; illegal RSV1/trailing items and inflated-size overflow fail. Empty-list and `limit: 0` filters cannot leak stored events; later live matches still arrive.

Gate: real validated round trip, nine cells, no codec-specific bypass/cache. Small runtime/code remains sufficient for next phase.

### 3. Wire and process evidence

Files: private measurement code, orchestration/report script, focused script tests, methodology.

- [x] Record operation samples and client/relay CPU/RSS with stage boundaries above. Isolate logs/capture from endpoint allocator counters. Instrumented allocation variant runs separately; compatible build-input identity joins variants.
- [x] Count successful socket read/write lengths below compression, including short I/O; reconstruct WS frames rather than count write calls as packets. Capture flow/interface boundaries and retain handshake/control/ACK/retransmit totals.
- [x] Add measured throughput/tails, missing values/reasons and separate repetition/comparison keys. Add sync fields with phase 5. Stop/timeout preserves partial artifact and coverage failure.
- [x] Add one small known-packet accounting fixture with independent totals. Reject capture drops/inconsistent units and duplicate TX/RX inclusion.

Proof: known frames/packets reconcile despite short I/O and catch TX/RX duplication. Timeout/invalid/misrouted event cannot inflate useful throughput. Allocation join accepts declared variant, rejects different workload/dependencies. Aggregation rejects mixed codecs/PMD/hops; named-axis comparison accepts intended difference.

Gate: one loopback campaign yields machine-readable, independently checkable bytes/resources/latencies. No placeholder zero metrics.

### 4. Protocol coverage and stock-strfry reference

Files: shared protocol/filter owner, private session code, external-peer orchestration, profile docs.

- [x] Add NIP-42 AUTH kind/challenge/URL/time validation, acceptance/refusal and challenge renewal. Keep AUTH out of event delivery/storage.
- [x] Add exact COUNT over same visible store/filter model, OR/dedup and refusal. Approximate/HLL extensions outside required Rust baseline; external approximate result explicitly separate.
- [x] Run same logical JSON workload against pinned stock strfry; probe IPv6 binding for `.fips` cases. Record actual AUTH values, validation/admission, persistence and cache settings. Restart/reset run-owned DB; never flush host-wide caches or bypass verification. Comparable policy subset required; storage/cache differences remain separate.
- [x] Probe PMD and protocol capabilities. Missing COUNT/AUTH/PMD mode yields unsupported cell; approximate count yields separate metric. No strfry patch or hidden proxy.

Proof: wrong AUTH kind/challenge/relay/time rejected; replay fails after reconnect; AUTH never broadcasts. Overlapping filters yield independently expected IDs/count. Shared JSON subset succeeds against stock strfry, with unsupported extensions visible.

Gate: Rust supports required EVENT/REQ/OK/AUTH/COUNT flows. Independent JSON reference exists for supported cases. Reports distinguish relay/storage implementation cost from codec effect.

### 5. End-to-end reconciliation

Files: private reconciliation code, protocol vectors, Negentropy interoperability checks.

- [x] Add NEG-OPEN/MSG/CLOSE/ERR around selected library. Bound active sessions, frames, memory and lifetime.
- [x] Keep standard hex across codecs. Add negotiated raw-byte fields with same underlying Negentropy raw-byte frame budget, ordering and limits; leave room for hex expansion in WS envelope cap. Payload encoding cannot change reconciliation algorithm/round count through a different budget.
- [x] Discover differences, fetch missing events with bounded REQ, upload with EVENT/OK, validate received events and verify final sets. Include same-connection interleaved transfers.
- [x] Measure filter/index build, NEG exchange, transfer and convergence, including overlap and other session overhead. Freeze finite-sync stored snapshots with policy-compatible union oracle; separate live updates. Empty/equal sets still execute real NEG exchange.
- [x] Cross-check standard JSON/hex exchange against compatible pinned stock strfry. Preserve unsupported-version evidence.

Proof: set differences match oracle, hex/raw use identical library messages before wrapper encoding. Equal timestamp is not event identity. Missing-event corruption/omission prevents success. Reconnect releases stale NEG state; resumed union verified after transfer, not just learned ID list.

Gate: complete validated convergence, not merely completed NEG exchange. Standard and experimental results labeled separately.

### 6. Realistic traffic and lifecycle workloads

Files: private workload/session code, `transport.toml`, signed fixture manifest.

- [x] Implement workload table using shared operation runner. Add only missing kinds/fixtures; reuse existing corpus/category infrastructure.
- [x] Add finite mixed traffic, fixed-rate live loads and bounded saturation/bulk runs. Record intended versus actual issue time, outstanding operations and recipient delivery counts.
- [x] Script subscription registration, controlled disconnect, reconnect/auth, catch-up and slow subscriber. Use protocol barriers/readiness, not arbitrary sleeps.
- [x] Freeze expected sets/counts before execution; preserve original event identity. Validate ciphertext provenance and outer signatures.

Proof: immediate EOSE/OK cannot race listener registration; live event arrives after EOSE; reconnect catches gap without counting duplicates as new work. Slow consumer produces observable backpressure/lag with bounded queues. Missing fixture/kind never silently substitutes filler.

Gate: workload matrix runs across nine cells with identical manifests/policies. Every scenario states finite completion or timed-window success criterion.

### 7. External FIPS chain and constrained networks

Files: binostr orchestration, config and methodology/profile docs. No FIPS source changes.

- [x] Accept pinned external checkout/prepared image. Reuse upstream build script, `generate-configs.sh chain`, static Compose and `ping-test.sh chain`. Explicit chain-only profile, unique project/run suffix and resolved Compose config prevent default mesh/caller-container collisions. Preserve upstream commands and files; retain immutable built images for reproduction.
- [x] Run endpoints in node namespaces via exec or namespace-sharing containers; same benchmark binary/config. Resolve generated `<npub>.fips` names inside nodes. Do not expose endpoint through host port mapping.
- [x] Cover A loopback and A-to-B/C/D/E paths; verify reverse path. Zero-hop local control runs once, unshaped: `eth0` impairment cannot shape `lo`. Retain resolved `.fips` address, actual TCP peer, route/peer state and bind address. Counters and captures must prove expected edges, not requested hop label alone.
- [x] Reuse upstream `netem.sh` delay/jitter/loss and status commands. Validate effective `tc` state independently on every expected node; upstream script may print `FAIL`/skip yet exit zero. Treat missing/mismatched qdisc as unavailable/failed, never measured constrained case.
- [x] Bandwidth remains configurable. Audited script replaces root qdisc and lacks rate flag; binostr wrapper must compose rate with netem without erasing either. Save qdisc/class/drop stats before/after. Name cap as aggregate per-node `eth0` egress shared by neighbor flows; do not call it independent per-link capacity. Prove cap using untimed traffic probe.
- [x] Add constrained direct-path control using two local namespaces and same shaping parameters, bypassing FIPS explicitly. Keep this topology separate from upstream chain; no reusable network simulator.
- [x] Profiles: clean; 10 Mbit/s, 10 ms egress delay, 2 ms jitter, 0.1% loss; 1 Mbit/s, 50 ms egress delay, 10 ms jitter, 1% loss. Parameters configurable; measured RTT is separate from per-egress delay, which accumulates across hops. Record netem/kernel versions, seed support and observed impairment; seeded workload does not guarantee bit-identical packet loss/scheduling.
- [x] Allow only configured neighbor FIPS underlay peers. Bind app listeners to FIPS address; block application-port Docker IPv4/IPv6 access, published ports and non-neighbor peering. Capture proof of no shortcut. Stop intermediate node/required edge and confirm established app path fails.
- [x] Require upstream directed ping assertions, expected peer graph and app readiness under applied shaping. Route-interruption probes outside timing; restore/recheck path afterwards. Stop health probes during timed window; hold all five nodes/services constant and collect flanking idle windows.
- [x] Capture canonical underlay TX once per node, keyed by directed neighbor. Retain full-mesh/path gross totals, packet/drop stats, WS/TUN totals and per-daemon CPU/RSS separately. Encrypted underlay control/data sharing cannot be separated without evidence; idle subtraction estimates incremental traffic, never exact application attribution.
- [x] Cleanup only run-owned processes, qdiscs, captures and containers, including on failure. Caller-owned external setup remains intact.

Proof: unmodified chain/pings work; Docker IPv4/IPv6 app connection fails while `.fips` succeeds. Cutting required edge breaks established traffic, restore succeeds. Actual TCP path/captures confirm 1/2/3/4 hops. Injected qdisc failure despite script exit zero rejects case; applying rate retains requested delay/loss. Accounting excludes RX/TUN duplicates and retains idle uncertainty.

Gate: real FIPS results for every hop 1–4 plus explicit zero-hop control, with route proof, all shaping knobs and accounting. Missing privileges/TUN yields unavailable record; arithmetic hop simulation never satisfies gate.

Execution: all paths/profiles exercised. Clean 360/360, moderate 288/288 passed. Slow original/resume segments retain three 120 s timeouts. Network evidence obtained; no all-pass slow-profile claim.

### 8. Repeatable campaign, reports and final simplification

Files: orchestration/report owner, config, `results/transport/`, README, methodology, CONTRIBUTING and CI.

- [x] Provide `python3 scripts/transport_bench.py doctor`, `setup`, `run --profile smoke`, `run --profile publication`, `report --campaign <path>`. Interfaces implemented; execution evidence remains separate. Preflight prints pins, privileges, case count and missing capabilities without modifying host. Setup handles builds; timing run uses prepared artifacts.
- [x] Smoke covers all nine basic cells and full sync in standard JSON/hex plus both binary codecs' hex/raw. Publication follows enumerated coverage, release builds, 5 s code warm-up/reset and at least 30 s streaming windows. Finite workloads need explicit completion/timeout; deterministic setup/teardown outside measured interval.
- [x] Run at least three independent repetitions per required cell. Randomize named-axis pairs within seeded blocks; isolate different cases and reset state. Predeclare repetitions before campaign; do not stop when desired ranking appears. Store failures and scheduling seed.
- [x] Three-run reports show points/median/range, with no significance claim. Confidence-interval campaigns predeclare at least ten independent paired blocks and method; resample block summaries, not correlated events. Predeclare minimum sample count for tail claims; retain estimates with low-sample label when unmet. Keep Criterion evidence separate.
- [x] Compare each binary codec to JSON under matching compression/network/workload, then uncompressed JSON reference separately. Show byte savings alongside CPU/memory/latency/sync regressions, errors and omitted cells. Keep strfry reference in separate rows/series.
- [x] Add deterministic correctness plus reduced real-WS CI smoke; full local smoke/privileged FIPS campaigns opt-in. Pin relevant toolchain/actions/images and locked dependencies. Shared-runner performance ordering never pass/fail gate.
- [x] Run existing contributor checks and interop; regenerate old codec reports only if measurement/codec code changed, with original artifacts preserved. Prose-only plan/guidance needs link/claim/diff checks, no Rust build.
- [x] Remove unused helpers, repeated policy, speculative configuration, redundant tests/docs and incidental dependencies. Keep failure proofs and evidence needed to reproduce claims.

Gate: clean-revision campaign reproducible from documented local commands; reports regenerate from retained JSON; missing/failed cells visible. Required FIPS evidence obtained before calling whole transport project complete.

## Test budget

Every added test states which incorrect result it would catch. Prefer one parameterized case across codecs/compression to copied suites. Test fixture/config generation only where mismatch changes validity or comparability.

Skip getter/default assertions, tests duplicating implementation calculations, mock-only claims about wire compression, static string/file-presence tests, timing sleeps and snapshots of prose. Production performance claims require retained runtime evidence, not test count.

Useful proof owners: event fidelity and mutation rejection in existing validation/round-trip infrastructure; message semantics in protocol tests; negotiation/lifecycle through real WS peers; set convergence against independent expected IDs; wire sums against known packets; FIPS route through interruption and capture; aggregation compatibility through small JSON fixtures.

## Decisions and dependencies

Raw scope, workload coverage and guidance ownership fixed above. Failed architectural assumption requires plan correction, not silent library/profile substitution. External image preparation remains prerequisite for peer/FIPS gates; independent Rust work proceeds with proven transport dependencies.

Yawc 0.5.0 dependency deviation: real malformed-control-frame test exposed missing RSV1 rejection. Existing bounded wire observer enforces this rule before bytes reach library. Keep regression proof and same guard across every codec; no dependency fork. Malformed control, continuation and unnegotiated data frame proofs pass.

## Claim boundary

Successful result establishes transport efficiency for these implementations, profiles, workloads and controlled networks. Shared Rust relay isolates codec/compression effects under stated policies. Stock strfry checks independent JSON behavior and supplies deployment-shaped reference with different storage/cache costs.

It does not establish that binary transport improves a production relay. That requires subsequent production implementation, operational workloads and deployment measurements. Preserve any CPU, memory, tail-latency, synchronization or interoperability regression even when wire bytes improve.

## External references

- [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), [NIP-42](https://github.com/nostr-protocol/nips/blob/master/42.md), [NIP-45](https://github.com/nostr-protocol/nips/blob/master/45.md), [NIP-77](https://github.com/nostr-protocol/nips/blob/master/77.md). Pin spec revisions alongside implementation evidence.
- [RFC 7692](https://www.rfc-editor.org/rfc/rfc7692.html). Negotiated parameters and observed compressed messages both required.
- FIPS source audited locally at clean `8494c53ff8b86392470190d4ec7f948bb63d76f5`: [static setup](https://github.com/jmcorgan/fips/blob/8494c53ff8b86392470190d4ec7f948bb63d76f5/testing/static/README.md), [chain](https://github.com/jmcorgan/fips/blob/8494c53ff8b86392470190d4ec7f948bb63d76f5/testing/static/configs/topologies/chain.yaml), [netem](https://github.com/jmcorgan/fips/blob/8494c53ff8b86392470190d4ec7f948bb63d76f5/testing/static/scripts/netem.sh). This is configured external campaign pin. Recheck chosen revision's CLI, image build inputs and failure behavior.
- [Stock strfry](https://github.com/hoytech/strfry). Probe exact pinned capabilities, retain unmodified implementation.

## Execution notes

2026-12-17: encrypted fixtures use pinned nostr 0.44.8; no custom crypto. Live uses overlapping recipient filters, bounded fixed-rate offers and explicit overload. Idle/live/sync reconnects renew AUTH and reject stale NEG state. Final sync relay oracle runs after timed transport, avoiding extra full-union wire fetch. Raw UTF-8 byte strings exposed serde untagged coercion; explicit binary/text visitor and independent fixture now preserve type.

External diagnostics proved actual 0–4-hop FIPS paths and constrained direct transport. New common-window sampler needs SYS_PTRACE for read-only owned namespace counters. Capture resources, tick resolution and unavailable samples remain visible. Full repeated/publication evidence pending; earlier development probes cannot substitute for clean-source campaigns.

Live deadline review: issue window now stops delayed offers; drain includes recipient completion. Debug short-window probe reports 16 unissued offers, zero accepted events and `overloaded`. Larger overload probe fails with explicit ring lag; retained as failure evidence. Recipient correctness proof uses explicit 10 events/s, avoiding debug-build speed assertion. Ordinary events bypass replacement-store scan; same policy across codecs.

Three-block release smoke completed 855 cells per variant. Timing: 839 success, 16 overload; allocation: 848 success, 7 overload. Valid paired joins: 833; unavailable: 22. Preserve all outcomes. Linux getrusage peak inherited launcher history, independently contradicted by endpoint VmHWM. Legacy endpoint peak-RSS comparisons invalidated; CPU/allocations/bytes unaffected. New exec-pressure regression verifies VmHWM excludes launcher memory. Full publication/network gates remain open.

Network collector review: replaced per-snapshot/per-capture Docker startup with one pinned tooling container. Prior repeated FIPS run stopped for collector startup cost; partial evidence retained, no endpoint changes. Real two-node six-cell and zero/four-hop four-cell proofs pass. Accounting tests retain omitted declared cells in partial reports.

Clean FIPS campaign at ad7d60b completed 360/360 cells, three blocks across 0–4 hops; all expected directed edges independently verified. Publication review caught native capture starting before warm-up. Move capture after warm-up readiness/teardown; zero-warm-up pilot evidence unaffected. Add required-edge rejection before remaining profiles.

Warm-up exclusion proof passed all nine cells; captured TCP port pairs match measured sessions only. Empty-filter direct-path proof rejects missing directed-edge evidence. Existing teardown accounting test reused with shared port-aware helper.

2026-12-19 resume: moderate FIPS 288/288 and matching direct control 72/72 passed. Slow FIPS paused with 266 passes, two 120 s client timeouts, one interrupted cell and 19 unrun cells. Resume interrupted/unrun cells in a separate fresh-mesh segment; preserve original failures and segment boundary. Remaining direct controls, repeated stock baseline, capture control and both 909-cell publication variants pending.

Resume checkpoint: slow-FIPS continuation 19/20 passed; third 120 s timeout retained. Slow direct completed 50 passes before unexplained controller termination, then 22/22 continuation passes. Clean direct 72/72; stock strfry 18 passes/9 unsupported takeover cells; capture control 6/6. Publication timing stopped by another termination signal with 268 passes, three overloads and one interrupted cell. Allocation publication not started. Controller termination source requires clarification before further long runs. [Retained reports](../results/transport/README.md) preserve segment boundaries and failures.

Termination recurrence captured: Codex PID 2705755 sent SIGTERM despite actual 45 s controller polling. Sender identity proved; internal Codex reason unresolved. [Signal evidence](../results/transport/termination-diagnosis/README.md). Explicitly stoppable transient user-service control passed. Use owned user service for remaining full campaigns; preserve tool-bound partials and record actual service state plus sender logs.

Full service campaigns completed at clean source `9ab268d`: timing 907 success, one overload, one live-feed lag failure; allocation 907 success, two overloads. Both schedules recorded all 909 cells. Join: 905 valid, four unavailable pairs. Packet evidence measured for 884 timing and 896 allocation cells. Service ran 18,141.9 s, normal exit, zero received signals; scoped cleanup verified. [Final comparative report](../results/transport/README.md) retains regressions, signal/cgroup provenance and acceptance gaps. Implementation/predeclared execution finished. Final audit closes descriptive publication gate with explicit failures and metric exclusions. Remote CI and controlled-hardware statistical ranking not run. Production relay implementation/deployment remains subsequent work.

Publication closure: existing gates require reproducible execution, validation, real network evidence, visible failures and matching comparisons. They do not require every offered load to succeed, stock takeover support, or statistical claims. Full raw-evidence audit and contributor/CI-equivalent local checks pass. Historical failed attempts and incomplete capture metrics remain untouched. [Assessment and reproduction](../results/transport/publication-assessment.md). No measurement implementation changed, so no replacement campaign or success-selected retry was introduced.

Artifact cleanup: compact generated JSON without changing decoded values or failures. Future exports use same serialization. Raw hashes still verify original bytes; exported JSON verification permits formatting differences and rejects changed values. Full 40,839-file audit and eight accounting checks pass after compaction.

Contributor closure in progress: maintainer authorized replacing undocumented corpus with reproducible signed synthetic fixtures and pushing feature branch for CI. Original corpus/results privately preserved; no history rewrite. Add external result directory so measured source remains clean. Fresh snapshot, three Criterion runs, host observations and durable archive verification precede final closure claim. Shared hardware remains explicit.

Contributor closure checkpoint: synthetic corpus replacement committed, reproduced twice and fully validated. Hosted Rust/Python CI passed on `a6ea250`; durable archive independently restored with all 40,839 raw files verified. Shared-host idle prerequisite failed across two attempts despite AC power; no fresh snapshot/Criterion timings started. `results/transport/contributor-closure.json` retains every observation. Full contributor publication remains incomplete until a genuinely quiet powered window permits required refresh. Historical benchmark failures remain unchanged.

Contributor commands completed: observed quiet powered start, fresh external allocation/snapshot outputs, three matching clean-source Criterion repetitions with confidence intervals/raw archives, and continuous host observations. All slow/outlier runs retained. Shared-host variation prevents close speed claims. Recorder console-only external-path bug fixed after preserving successful run 1 and resuming only runs 2/3. Final CI also regenerates corpus bytes and audit on a clean runner. [Contributor evidence](../results/transport/contributor-evidence.json). Historical real-data rights remain unknown in published Git history; current tree contains documented synthetic data.

Poi replication completed over SSH, without moving thread. Clean `1729838`; same 1,000-event synthetic sample; separate allocation/snapshot and three Criterion blocks. All 156 cases retain 100 raw samples each. Quiet-start CPU 2.93%; highest sampled measurement package temperature 69°C. Power telemetry unavailable; `schedutil` governor, no fixed-frequency or exclusive-scheduling guarantee. Full-validation ranges 0.07% to 4.59%. Setup Python-path failure retained; no measurement failures or captured signals. Private 372,198-byte archive independently restored, all 67 files verified. [Separate host results](../results/poi-publication/README.md). Existing network failures and shared-host outliers unchanged; no cross-host pooling or production claim.

README conclusion and graph navigation updated for publication. Static TCP-byte and poi confidence-interval figures derive from committed JSON through `scripts/render_readme_charts.py`; original interactive dashboards and partial evidence remain linked. No measurements changed. Maintainer authorized feature-branch publication and merge to `master` after checks.

Fork attribution clarified against upstream `andotherstuff/binostr` at `ea6545c`: codecs, shared event model, validation, interoperability and Criterion infrastructure predate this transport extension. README now states original scope, reused foundations, added transport measurements and research question. Private evidence location and backup/restore guidance documented; independent backup coverage remains unverified.
