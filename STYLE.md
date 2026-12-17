# Rust style

Follow owning module and rustfmt. Keep unrelated formatting outside diff.

| Concern | Owner |
|---|---|
| Event identity, signatures, structure | `src/event.rs`, `src/validation.rs` |
| Codec choice and existing event mapping | `src/stats.rs`, codec modules, `src/positional.rs` |
| Corpus loading and selection | `src/loader.rs`, `src/sampler.rs` |
| Measurement contract | `docs/methodology.md` |

- Borrow to inspect, move into owner. Add trait only when actual callers need separate implementations.
- Pure decisions take explicit inputs, including time. One owner for concurrent state; release locks before `.await`.
- Bound bytes as well as queue counts. Preserve lag, rejected input, timeout and uncertain publish outcomes.
- Use typed `Result`; propagate with `?`. Panics require established invariant. Keep diagnostics outside timed paths.
- Comments explain non-obvious invariants. Public docs describe effects, limits and failures once.
- Reuse fixtures. Small tables prove pure rules; real scripted peers prove wire/lifecycle behavior. Independent expected values, explicit synchronization, no timing sleeps.
- Each test names caller-visible failure it catches. Getter/default checks, implementation mirrors and prose snapshots need no new tests.
