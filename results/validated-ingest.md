# Validated-ingest Criterion snapshot

Criterion run on 1,000 events: seed `4776434982410539521`, event-ID fingerprint `37cc09c6440e2d47a8c0f9010f86f7aa9c14336a055b640d15e34d34f5ec51c8`.

Criterion estimates completed `2026-12-19T18:13:48Z` and were exported `2026-12-19T18:13:48Z` from commit `ee3f3c65392f20e090bd4e67915f17124fd99d28` with a clean worktree, using `rustc 1.100.1 (20ddd0171 2026-11-25)` on `Linux 6.12.107+deb13-amd64 x86_64`. This is one publication-profile run; power/thermal record: /home/yo/.cache/tmp/binostr-contributor-refresh/host-conditions.jsonl.

Command: `BINOSTR_PUBLICATION_BENCH=1 cargo bench --bench validated -- --noplot`. The publication profile uses 100 samples, a five-second warm-up, a ten-second target measurement, and 95% confidence intervals. Each interval is the time for 1,000 events; its numeric value in milliseconds equals microseconds/event.

| Format | Bounded decode + ID | Bounded decode + ID + signature |
|---|---:|---:|
| JSON | 4.4297–4.5057 ms | 38.0922–39.8514 ms |
| CBOR packed | 2.8551–2.9114 ms | 34.7366–35.1986 ms |
| MessagePack | 2.4338–2.5191 ms | 34.5178–35.0694 ms |
| FlatBuffers | 2.6268–2.6890 ms | 35.8695–36.7124 ms |
| FlexBuffers | 2.7022–2.7859 ms | 34.7156–35.4568 ms |
| Avro binary datum | 3.0349–3.1162 ms | 35.8304–36.4050 ms |
| BSON | 5.0224–5.3039 ms | 44.0076–45.9012 ms |
| Thrift Compact | 2.7275–2.8445 ms | 37.5831–39.7433 ms |
| BEVE emerging reference | 3.0193–3.2015 ms | 39.1226–41.2614 ms |
| bincode reference | 2.7025–2.9097 ms | 38.4959–39.6954 ms |
| postcard reference | 3.0403–3.3221 ms | 37.1262–38.2196 ms |
| Protocol Buffers binary | 3.3460–3.6127 ms | 61.6145–73.6369 ms |
| Cap’n Proto packed custom profile | 2.5630–2.6371 ms | 38.2703–40.0279 ms |
| DannyPack custom reference | 2.2044–2.2668 ms | 38.2092–43.7827 ms |
| Notepack custom reference | 2.3025–2.3947 ms | 35.0029–35.9538 ms |

Criterion’s raw sample and outlier evidence remains under `target/criterion`; retain it when making a close comparison. Codec differences remain visible after decode plus ID, but BIP-340 verification substantially narrows their share of accepted-event cost.
