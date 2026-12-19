# Working on binostr

Read [CONTRIBUTING.md](CONTRIBUTING.md), [STYLE.md](STYLE.md) before edits. Transport work follows [plan](docs/transport-benchmark-plan.md); record actual progress there.

- Trace behavior owner and existing fixtures before adding code. Prefer existing dependencies, private concrete types and one implementation across codecs.
- Preserve signed fields and canonical NIP-01 identity. Reuse `validation`; never substitute unchecked throughput for validated events.
- Keep failures, unavailable metrics and experimental profiles visible. Check real negotiation and actual network path.
- One coherent change per conventional commit. Review staged paths/diff; preserve unrelated edits.
- Verify observable behavior with smallest useful proof. Skip tests that restate implementation or inspect prose.
- Keep one owning doc per rule. Report result, evidence and remaining blocker briefly.
