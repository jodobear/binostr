# Publication assessment

Decision: accept descriptive controlled-transport publication with disclosed failures and unavailable metrics. All-cells-successful remains false. Production deployment and causal CPU/tail rankings remain outside demonstrated scope.

## Failure findings

| Evidence | Finding | Publication treatment |
|---|---|---|
| Timing CBOR/reset, block 0, `live:64` | 45 of 3,000 offers unissued | Retain overloaded outcome; exclude from successful paired comparison |
| Timing CBOR/off, block 1, `live:64` | Relay broadcast receiver lagged by one event; client reset | Retain failed outcome; no validated throughput credited |
| Allocation MessagePack/off and takeover, block 1, `live:64` | 182 and 204 offers unissued | Retain overloads; allocation join unavailable |
| Native packet captures | Kernel-drop counters positive in 23 timing and 13 allocation cells; two timing readiness timeouts | Exclude invalid packet metrics. Timing drop cells include failed live cell; 24 completed timing cells lack packet evidence |
| Slow FIPS, three attempts | Clients exceeded 120 s; last relay also reports `Elapsed(())`; no event-validation diagnostic | Root cause unresolved. Retain failures, stderr, captures and fresh-mesh segment boundary; no successful-only ranking of affected unmatched blocks |
| Stock strfry takeover | Actual response requires client dictionary reset | Unsupported bidirectional-takeover cells retained; no stock modification |

Unissued offers follow bounded pending capacity/deadline in `examples/transport/lifecycle.rs`; relay reports broadcast lag in `examples/transport/session.rs`. These are observable capacity outcomes. Shared-host scheduling/capture contention may contribute, but retained evidence does not establish causality. No queue/rate tuning or retry replaced failed cells.

Capture logs establish kernel drops, not their scheduling/storage cause. Existing collector correctly invalidated these metrics. Successful socket byte counters retain independent TX/RX parity and compression checks. No inference fills missing packet counts. Sampled simultaneous RSS remains unavailable when no complete aligned sample exists.

## Verified closure

`publication-audit.json` checks raw evidence against committed file sizes/SHA-256, exported top-level artifact values, outcome counts, both 909-cell schedules, network coverage unions, cleanup and 905 compatible pairs. Raw JSON hashes verify original bytes; exported formatting may differ. Coverage union does not pool fresh-mesh repetitions. Failed variants remain four unavailable allocation joins. Tamper control changes equal-length scratch bytes and requires rejection; original evidence untouched.

Contributor/CI-equivalent local checks reran: formatting, clippy, 86 Rust tests, deterministic vectors, nine-cell release WebSockets, independent Python decoders, eight accounting tests, existing Criterion summary regeneration and tracked-artifact diff. Logs and hashes retained. Remote hosted CI unavailable in this local publication; no claim that it ran.

Reproduce audit from repository root, retaining raw directories named in evidence manifests:

```sh
python3 scripts/verify_transport_publication.py \
  --checks results/transport/publication-checks.json \
  --output /home/yo/.cache/tmp/binostr-publication-closure/rechecked.json
```

Earlier 8–16 h estimate assumed collector changes and replacement timing/allocation campaigns. Investigation found existing failure/exclusion behavior correct. Closure therefore uses original complete schedules plus evidence verification, with no measurement changes or replacement runs. Earlier per-campaign completeness flags remain historical; final checkpoint/audit records scoped publication decision.

## Contributor follow-up

Current corpus replaced with documented signed synthetic fixtures under maintainer authorization. Independent durable-archive restoration verified all 40,839 original evidence files. Hosted Rust/Python CI passed on `a6ea250` and `ee3f3c6`. Fresh allocation/snapshot and all three Criterion repetitions completed from clean `ee3f3c6`; sample fingerprint and source match across runs. All required commands executed. Shared-host limits remain explicit, with no hardware-isolation or causal performance claim.

Run 1 recorder saved valid data then failed console path formatting outside repository. Error retained; only unrun repetitions resumed. Fix and actual external-output CLI regression prove exit status now matches successful persistence. No timing data changed. [Contributor evidence](contributor-evidence.json), [host observations](host-observations.json), [current Criterion report](../criterion-repeatability.md). First failed idle prerequisites and sandbox-denied socket tests remain archived.
