# Controlled transport profile

Implemented dependency proof: `cargo run --locked --example transport_probe`. Requires pinned Rust and schema compilers in `transport.toml`. Proof runs real TCP/WebSocket connections; prints JSON, no performance ranking.

- Yawc 0.5.0, default features disabled. HTTP/1.1, plain `ws://`, Rust DEFLATE backend; balanced compression, threshold zero, 15-bit windows.
- Off, takeover in both directions, reset in both directions. Captured handshake/RSV1 and independent inflater verify actual behavior. Repeated seeded binary probe must need previous dictionary only in takeover mode.
- Frame/inflated-message and backpressure limit 2 MiB. Inspection buffer 4 MiB per direction; retains first four data payloads only. Byte counts use successful I/O lengths. These are TCP-stream bytes, not packet/link measurements.
- Negentropy 0.5.3, V1, 4096-byte raw message budget. Includes allocation-bound fixes in RUSTSEC-2026-0365. Probe verifies actual missing IDs against signed seeded fixtures.
- Soketto 0.8.1 offers reset-only compression; Ratchet 1.2.1's inflate path lacks required output bound. Neither selected. TLS and proxies outside current experiment.

Fixture generator uses pinned `rand` StdRng, SHA-256-derived test keys, deterministic BIP-340 signatures and fixed epoch. Existing NIP-01 validation checks every fixture. These are synthetic test inputs, not observed network traffic. External source revisions are preparation pins; binary/image identity and peer compatibility still need verification.

Protocol relay, full campaign, packet capture, stock-strfry interoperability and FIPS measurements remain pending. No production deployment claim.
