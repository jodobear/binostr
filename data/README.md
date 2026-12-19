# Synthetic benchmark corpus

Current corpus generated locally from existing signed mixed transport fixtures. No relay collection or real-user events. This replaces undocumented historical data with maintainer authorization; original bytes remain in ignored private archive `.local-artifacts/transport-publication/legacy-corpus` and pre-change source bundle. Published Git history still contains historical data; no history rewrite performed.

## Provenance and reproduction

- Generator: `examples/transport_bench.rs corpus`, shared `examples/transport/workload.rs`, `dataset.rs`, `encrypted.rs`.
- Source: project-authored synthetic templates and deterministic public test keys. No source relays, queries or collection interval apply.
- Seed: `4776434982410539521`. Fixture epoch: `1700000000`, not collection time. Count: 50,000. Kind mix declared by shared `mixed` case; no measured-prevalence claim.
- Encryption/signatures: established pinned libraries; fixture generation and decrypt checks outside timing. Keys are public test inputs.
- Transformation: validate each signed event; existing string-field Protobuf; varint record lengths; gzip with zero mtime. No real events, redactions or filtering.
- Redistribution: synthetic corpus under repository MIT license. Historical corpus rights remain unknown; its bytes are excluded from current data tree.
- Privacy review: only generated text, test identities and ciphertext from known test keys; no personal accounts, scraped messages or network collection. Ciphertext is not evidence of private-user data.
- Limits: transport/codec correctness and controlled performance only. No representation of Nostr population, production workloads or rare/unknown-kind frequency.

```sh
cargo run --release --locked --example transport_bench -- corpus data/sample.pb.gz 50000
cargo run --release --locked --example audit_corpus
```

`corpus-manifest.json` records content hashes and generator inputs. Repeated generation must produce identical compressed bytes. Historical result series remain separate; different corpus fingerprints cannot be pooled.
