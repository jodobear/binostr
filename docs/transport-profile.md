# Controlled transport benchmark

Question: does binary encoding improve transport efficiency under controlled conditions? Shared benchmark-only Rust relay/client isolates codec/compression effects. Production relay deployment remains separate study. [Plan](transport-benchmark-plan.md) owns acceptance gates; this file owns implemented interface and limits.

## Prepare and run

Use Rust/schema versions in `transport.toml`, Python 3.11+, Linux for process/capture metrics. Cargo uses committed lockfile. Keep scratch checkouts, builds and artifacts under `/home/yo/.cache/tmp`, outside source tree.

```sh
export TMPDIR=/home/yo/.cache/tmp
python3 scripts/transport_bench.py doctor
python3 scripts/transport_bench.py setup
python3 scripts/transport_bench.py run --profile smoke --dry-run
python3 scripts/transport_bench.py run --profile smoke --repetitions 3 --campaign "$TMPDIR/binostr-timing"
python3 scripts/transport_bench.py run --profile smoke --repetitions 3 --variant allocation --campaign "$TMPDIR/binostr-allocation"
python3 scripts/transport_bench.py join --timing "$TMPDIR/binostr-timing" --allocation "$TMPDIR/binostr-allocation" --output "$TMPDIR/binostr-joined.json"
python3 scripts/transport_bench.py report --campaign "$TMPDIR/binostr-timing"
```

Setup builds separate release timing/allocation executables; records source, lockfile, toolchain, flags, schema versions and binary hashes. Run rejects changed inputs. Each cell starts fresh endpoint processes/store/connections. Seeded schedule randomizes codec/compression cells within repetition blocks. Publication profile predeclares complete loopback suite, three repetitions, five-second warm-up and 30-second live issue windows. Dry-run prints count, lower-bound duration and artifact estimate. Smoke proves behavior; no publication ranking.

Optional `--tcpdump /path/to/tcpdump --interface lo` needs capture privileges in endpoint namespace. Native and Docker host namespaces can differ. Loopback captures incoming copy once per direction; immediate mode prevents short-session buffering loss. Empty/truncated/dropped captures invalidate packet metrics. TCP observer still measures successful socket bytes. Capture lengths describe declared layer, not physical wire.

Direct endpoint CLI, useful for diagnosis:

```sh
target/release/examples/transport_bench relay 127.0.0.1:0 cbor_packed reset mixed 16 0
target/release/examples/transport_bench client ws://ADDRESS/ cbor_packed reset 16 mixed 0
cargo run --release --locked --example transport_probe
```

Relay emits readiness address, then final JSON. Client defaults to `publish_fetch`, count 16, no warm-up. `local 16` runs nine cells in one process; combined CPU/allocation scope explicitly diagnostic. Orchestrators use `BINOSTR_START_BARRIER=1` to wait until fixtures/oracles exist before triggering measured transport. Warm-up uses disjoint IDs/store, then fresh measured socket/dictionary.

## Protocol and policies

- JSON text, packed CBOR and MessagePack reuse existing event representations. Signed fields untouched. Canonical NIP-01 JSON still determines identity/signature.
- EVENT publish/delivery, REQ, OK, EOSE, CLOSE, AUTH, COUNT, CLOSED, NOTICE, NEG-OPEN/MSG/CLOSE/ERR. Strict complete envelopes, independent Python vectors.
- Binary profiles negotiate `binostr.cbor.v1` / `binostr.msgpack.v1`. Ordinary JSON requires no subprotocol. Raw reconciliation uses `.raw.v1` variants; JSON/raw unsupported.
- Yawc 0.5.0, plain `ws://`, Rust DEFLATE backend, level 6 balanced compression, threshold zero, 15-bit windows, TCP_NODELAY. Off, takeover both directions, reset both directions. Actual response headers and compressed data observations required. Probe independently inflates repeated payloads to prove dictionary use/reset in both directions.
- Yawc misses RSV1 rejection on control/continuation frames. Bounded TCP observer rejects these before library decoder. Existing library owns remaining framing/compression. Malformed, fragmented and inflate-limit proofs use real peers.
- Message/frame/inflated/backpressure limits 2 MiB; observer pending buffer 4 MiB per direction. Payload copies disabled during measurements, enabled only in dependency probe.
- Store caps 50k events/64 MiB charged semantic storage. Replacement/addressable/ephemeral rules, signature validation even for duplicate IDs. Initial per-filter limit, OR/dedup, newest-first/lower-ID tie. Live matching ignores initial limit. No signature/query/serialized-response cache.
- One current-thread runtime per endpoint, shared store across connections. At most 64 subscriptions/connection. Active notification ring 64 events, global notification budget 64 MiB; lag fails visibly. Snapshot sequence prevents duplicate history/live delivery.
- AUTH validates signature, kind 22242, timestamp within 600 seconds, actual relay URL and fresh connection challenge. AUTH never enters event store. COUNT exact over shared visible filter selection.
- Negentropy 0.5.3 V1, 4096-byte raw frame budget for both hex/raw, four active sessions/connection, 30-second lifetime. Hex remains text in every codec. Raw preserves native binary type even for valid UTF-8 bytes. Same library messages, ordered missing-ID batches, same-connection upload/download transfers.

Client verifies transferred events and local union during sync. Controller compares post-transport relay sorted-ID count/SHA-256 to independent expected union. Standalone sync client returns `pending_store_oracle` until controller confirms relay result. No extra full-union fetch inflates timed sync traffic. `BINOSTR_NEG_TRANSCRIPT=1` retains diagnostic library messages; disabled in timing campaigns.

## Workloads and validation

`transport.toml` declares smoke/publication suites. Explicit smoke subsets use repeatable `--scenario CASE`.

| Case | Behavior |
|---|---|
| `publish_fetch`, `auth_count` | Signed publishes/OK, exact fetch through EOSE; optional AUTH/exact COUNT |
| `mixed` | Explicit synthetic kind mix, repeated hot/cold authors, AUTH, eight-publish batches, interleaved ID queries, COUNT |
| `kind:0/1/3/4/7/10002/30023/1059` | Signed kind-specific contents/tags; encrypted fixtures for 4/1059 |
| `filters:1/64/1024` | ID/author/tag lists plus OR time range/limit; independent ID oracle |
| `live:1/16/64[:RATE]` | Overlapping all/even/odd tag recipients; EOSE registration barrier; default 100 events/s |
| `reconnect`, `reconnect:idle`, `reconnect:sync[:raw]` | Deliberate drop, fresh AUTH, catch-up or resumed reconciliation; stale NEG state rejected |
| `bulk[:COUNT]` | Bounded window 32; publication sizes 1k/10k/50k |
| `sync:empty:hex/raw`, `sync:0/50/90/99/100:hex/raw` | Equal timestamps, intersection/union overlap, complete missing-event transfer and final set oracle |

Deterministic `rand` StdRng, SHA-256-derived public test keys, no-aux BIP-340 signatures, fixed epoch. All fixtures validate before timing; all received events validate through existing `validation`. Synthetic traffic has no observed-prevalence claim. Pinned `nostr` 0.44.8 generates/decrypts NIP-04 and NIP-44/NIP-59 fixtures outside timing. Plaintext sizes 32/140/1000/4096/16384 bytes; NIP-59 signed seal/unsigned kind-14 rumor verified before wrapping. No private user data/custom crypto.

Live records scheduled/actual issue/completion host CLOCK_MONOTONIC samples. Full queue or expired issue deadline records unissued offers and `overloaded`, never success. Drain ends after all intended recipients finish. Unique events separate from fan-out deliveries and reconnect replays. Measurement duration includes drain. Linux VmHWM measures peak RSS since exec, including fixtures/warm-up. Raw getrusage peak can include launcher history; retain separately, exclude from endpoint comparisons. Read VmHWM after CPU/allocator snapshots. Legacy results without rss_source have unavailable endpoint peaks. Sampled simultaneous total requires complete aligned live-process sample. Missing short-session samples remain null. Rust allocations measured only in separate instrumented release variant; native allocator gaps explicit.

## Stock strfry reference

Prepare clean checkout/submodules at `transport.toml` pins, build unchanged upstream Dockerfile. Pass immutable image IDs:

```sh
python3 scripts/transport_strfry.py --checkout "$TMPDIR/binostr-strfry" --image sha256:STOCK_IMAGE --tools-image sha256:TOOLS_IMAGE --repetitions 3 --campaign "$TMPDIR/binostr-stock"
```

Fresh run-owned LMDB per cell; no host ports or host cache flush. Import verifies signatures/IDs, skips stock import time checks. Fixed fixture age allowance and public read-policy options retained in command logs. Independent post-session DB scan confirms union. Publish/fetch, AUTH/COUNT and full sync pass JSON off/reset. Stock always requests `client_no_context_takeover`; requested bidirectional takeover stays unsupported. Stock Negentropy reply budget 500000 differs from controlled 4096; large replies may exceed client profile. Keep native persistence/cache/CPU series separate from Rust codec conclusions.

## External FIPS and constrained direct path

Build pinned FIPS using unchanged `testing/scripts/build.sh`; set `CARGO_TARGET_DIR` under external cache checkout. Helper checks clean revision, immutable image ID and image daemon hash against checkout release build. Retain image archives with `docker save`, hashes and package manifests. Mutable package repositories cannot reproduce identical images by source revision alone.

```sh
python3 scripts/transport_network.py --checkout "$TMPDIR/binostr-fips" --image sha256:FIPS_IMAGE --repetitions 3 --campaign "$TMPDIR/binostr-fips-clean"
python3 scripts/transport_network.py --checkout "$TMPDIR/binostr-fips" --image sha256:FIPS_IMAGE --delay-ms 10 --jitter-ms 2 --loss 0.1 --rate-mbit 10 --repetitions 3 --campaign "$TMPDIR/binostr-fips-shaped"
python3 scripts/transport_network.py --network direct --image sha256:TOOLS_IMAGE --delay-ms 50 --jitter-ms 10 --loss 1 --rate-mbit 1 --repetitions 3 --campaign "$TMPDIR/binostr-direct"
```

Network helper accepts `--dry-run`, `--hops`, `--codec`, `--mode`, `--scenario`, `--count`, timeout and idle duration. Default finite suite mixed + 90%-overlap hex/raw sync. Live/reconnect use loopback suite; network helper rejects them explicitly. Zero-hop control unshaped in node A loopback; FIPS 1–4 hops use A-to-B/C/D/E. Constrained direct uses two namespaces/one link, no FIPS.

Five-node upstream chain, generator, Compose, ping tests and netem remain unchanged. Unique suffix isolates resources. Endpoints execute inside node namespaces, resolve `.fips`, bind mesh IPv6. Neighbor-only UDP2121 guards and IPv4/IPv6 application-port guards prevent Docker shortcuts. Established four-hop WS must fail after pausing intermediate B, then pings recover. Effective qdisc JSON checks all shaping knobs; untimed iperf verifies rate cap. Rate applies aggregate per-node eth0 egress, shared by flows. Loss/jitter are emulated; seeded workload cannot make kernel scheduling/loss bit-identical.

Capture sender host-veth ingress after container qdisc, one TX copy per unique directed neighbor. Common window waits for TCP teardown states to settle before idle-after sampling; FIN/retransmission tails cannot masquerade as idle. Never add receiver RX/TUN copies. Report selected-path and whole-mesh gross bytes/packets; idle subtraction estimate and half-window difference remain separate. Case longer than pre-idle window has unavailable idle estimate. Native process sampler reads only owned node namespaces, requires Docker host PID access plus SYS_PTRACE. Per-daemon CPU window shares capture markers; tick resolution/read skew retained. Capture process counters and sampler overhead separate. Offload flags unavailable unless supplied by capture environment; no physical-wire claim.

All scripts retain failures, raw JSON/captures/logs, generated config, actual peers/qdiscs and cleanup evidence. No FIPS source changes. Publication completeness stays false until full plan gates and retained campaigns pass.

Export compact reports, interactive comparison figure and raw-evidence hashes with `python3 scripts/export_transport.py --source CAMPAIGN --output results/transport/NAME --archive "$TMPDIR/NAME.tar.gz"`. Archive optional, must be new path outside source. Figure uses measured repetition points; no pooled percentiles. Capture filter counts benchmark TCP or FIPS UDP2121, excludes ARP/unrelated underlay services. Capture process counters cover capture lifetime including idle windows; sampler overhead separate.

Tracked generated JSON uses compact serialization. Inspect with `python3 -m json.tool FILE`. Exported JSON values must match retained originals; raw-file sizes/hashes still verify original bytes. Compaction preserves all values, failure records and evidence paths. Markdown reports remain readable.

Capture buffer fixed at 16384 KiB after pilot kernel drops. Future manifests retain tool/hash, invocation, buffer settings and Python version; allocation joins require matching capture policy. SIGTERM follows interrupt cleanup and preserves unavailable partial rows. Network memory log indexes once; per-case summaries reuse aligned samples. Sampler overhead covers its file lifetime, may span cases; never sum repeated counters.

Each native campaign retains executable and sampler copies. Docker node identities, underlay addresses and host PIDs recorded for route/accounting audit and cleanup. Network collection reuses one pinned tooling container; each capture owns its tcpdump child through stdin closure. Partial reports list declared but unrecorded cells.

Native capture starts after fixture/warm-up readiness and warm-up TCP teardown, before measured connections open. Network captures must contain both directions of every expected path edge. Missing edges reject packet evidence.

Long campaigns may run in a scoped transient user service when tool-owned exec sessions terminate unexpectedly. Record unit name/MainPID, controller sender logs and invocation; poll actual service state. Explicit stop must forward SIGTERM and clean owned children. This changes orchestration lifetime only; retain interrupted campaigns separately.

Durable evidence: ignored `.local-artifacts/transport-publication/retained-evidence.tar.gz`, checksummed in `results/transport/durable-archive.json`. Original corpus/reports privately preserved beside it. Extract archive into an empty directory, then use publication verifier `--raw-root EXTRACTED_DIRECTORY`; original absolute paths remain provenance metadata. Independent extraction/hash audit passed. Private archives must be backed up with the study; Git contains manifests, not raw captures.

Clean codec publication outputs can use `BINOSTR_RESULTS_DIR=/home/yo/.cache/tmp/CAMPAIGN/results` for `allocation_report`, `public_report`, Criterion export and run recorder. Keep source committed/clean throughout a campaign; copy results into tracked paths only after all repetitions. `BINOSTR_HOST_CONDITIONS` names retained external power/thermal observations. Synthetic and historical corpus fingerprints must never be pooled.
