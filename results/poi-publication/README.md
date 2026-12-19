# Poi codec publication replication

Three independent release Criterion repetitions completed over SSH. Allocation report and public snapshot completed first. Every repetition uses 1,000 identical synthetic events, clean source and the existing codec/validation implementations. Existing native, strfry and FIPS campaigns remain unchanged.

Source `17298385b44999411c87357615288c5c14af0e0a`. Campaign `poi-synthetic-2026-12-20`. Seed `4776434982410539521`. Event-ID fingerprint `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`.

Host `poi`, Intel(R) Core(TM) i5-4590T CPU @ 2.00GHz, 4 logical CPUs, `Linux 6.18.66 x86_64`. Rust `rustc 1.100.1 (20ddd0171 2026-11-25)`. Pinned Nix input, copied tool identities and exact commands in [campaign metadata](campaign.json).

Quiet-start CPU busy 2.93% over 60 seconds, below 5% threshold. Highest sampled CPU-package temperature during measurements 69°C. Governor `schedutil`. Desktop chassis has no AC-online sensor, so power telemetry remains unavailable. No fixed-frequency or exclusive-scheduling guarantee. [Host observations](host-observations.json).

## Comparison

Values are µs/event. Run columns retain each independent point estimate; range is maximum minus minimum divided by median. Each run uses 100 samples, five-second warm-up, ten-second target and 95% confidence intervals. Criterion extends collection when necessary.

| Format | Owned decode runs | Fully validated runs | Validation range |
|---|---:|---:|---:|
| JSON | 3.785, 3.824, 3.805 | 81.957, 83.461, 83.584 | 1.95% |
| Packed CBOR | 1.521, 1.522, 1.542 | 79.475, 81.054, 80.814 | 1.95% |
| MessagePack | 0.855, 0.834, 0.839 | 83.666, 80.098, 79.987 | 4.59% |

Full-validation ranges across all 15 formats span 0.07% to 4.59%. Decode and full validation have different costs; decode speed alone cannot establish validated throughput. No cross-host speed ranking or production-relay claim.

[Per-run confidence-interval chart](comparison.html), [all-format repeatability](criterion-repeatability.md), [final snapshot](latest.md), [validated ingest](validated-ingest.md), [selective access](selective-access.md). Machine-readable JSON sits beside each report; [allocations](allocations.json) run separately from timings.

## Evidence and limits

- All three runs retained. Raw archives contain 52 cases per repetition, each with 100 samples. Exported JSON retains per-run confidence intervals.
- One setup attempt failed before measurements because the service shell could not find Python. Original log/outcome retained. Corrected launch uses absolute Python, explicit PATH and home-cache TMPDIR.
- No TERM/INT/HUP captured during the successful campaign. Transient system service ran as `op` and survived SSH disconnections. No persistent service or power-setting changes.
- Criterion improved/regressed labels compare identical-code repetitions. They describe variation here, not source-code regressions.
- Earlier shared-host outliers, network failures, unavailable metrics and undocumented historical-corpus rights remain unchanged. Hosts and corpus generations remain separate.
- [Evidence manifest](evidence-manifest.json) hashes every archived file. Private raw archive `.local-artifacts/transport-publication/poi-publication.tar.gz` includes runner, setup failure, raw Criterion samples, logs, host observations and tool pins. Git contains compact reports and hashes. Back up private archive with study.

## Reproduce

Use source commit above, `rust-toolchain.toml`, `Cargo.lock`, schema tools and pinned Nix input in campaign metadata. Keep checkout clean. Build before quiet-start check. Set `TMPDIR` and `CARGO_TARGET_DIR` under host home cache. Set external `BINOSTR_RESULTS_DIR` and retained `BINOSTR_HOST_CONDITIONS`. Run `allocation_report`, then `public_report`. For each of three repetitions:

```sh
BINOSTR_PUBLICATION_BENCH=1 cargo bench --locked --bench zero_copy -- --noplot
BINOSTR_PUBLICATION_BENCH=1 cargo bench --locked --bench validated -- --noplot
python3 scripts/export_criterion.py
python3 scripts/record_criterion_run.py record NEW_HOST_CAMPAIGN run-N
```

Use a fresh campaign name; replace `N` with repetition number. Preserve each `target/criterion` before next repetition. Exact executed commands and prerequisites are retained in campaign metadata and raw runner. Full orchestration: [transport profile](../../docs/transport-profile.md).
