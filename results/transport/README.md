# Transport checkpoint

Controlled Rust relay/client transport over real WebSockets. Synthetic signed workloads; netem emulates impairments. Production deployment remains untested. Full publication incomplete.

| Campaign | Retained outcomes |
|---|---|
| Corrected resource calibration | 72 passed |
| Clean FIPS, 0–4 hops | 360 passed |
| Moderate FIPS, 1–4 hops | 288 passed |
| Moderate direct control | 72 passed |
| Slow FIPS before user pause | 266 passed, 2 timeouts, 1 interrupted |
| Slow FIPS fresh-mesh continuation | 19 passed, 1 timeout |
| Slow direct before external stop | 50 passed, 1 interrupted |
| Slow direct continuation | 22 passed |
| Clean direct control | 72 passed |
| Stock strfry | 18 passed, 9 bidirectional-takeover cells unsupported |
| Publication timing before external stop | 268 passed, 3 overloaded, 1 interrupted |

[Checkpoint JSON](checkpoint.json) lists reports and retained raw sources. Each report directory contains machine-readable results and evidence hashes. Raw captures, latency samples and executable artifacts remain under `/home/yo/.cache/tmp`. Resumed segments stay separate; original failures remain visible.

[Resource calibration](resource-calibration/report.md), [clean FIPS](fips-clean/report.md), [moderate FIPS](fips-moderate/report.md), [slow FIPS partial](fips-slow-partial/report.md), [slow FIPS continuation](fips-slow-resumed/report.md), [stock strfry](stock-strfry/report.md), [partial publication timing](publication-timing-partial/report.md).

Capture-on/off control passed six cells at 100 offered events/s. Retained control artifacts: `/home/yo/.cache/tmp/binostr-capture-overhead`. No observed low-rate throughput penalty; three blocks provide descriptive evidence only.

Three slow-FIPS client timeouts hit 120 s across different codec/compression/payload settings. Cause unresolved. Two later controller terminations also interrupted campaigns; termination source unresolved. Cleanup left no owned benchmark jobs running.

Remaining: resolve controller stops; complete timing coverage and 909 allocation cells; join compatible variants; investigate timeout evidence; produce final comparative synthesis. Capture bytes/packets describe declared virtual-link layers. Shared-host CPU/tails remain descriptive. Legacy getrusage peak RSS lacks reliable endpoint scope; processed legacy reports mark it unavailable.
