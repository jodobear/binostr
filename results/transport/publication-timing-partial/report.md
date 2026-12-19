# Controlled transport comparison

controlled loopback workload suite; publication/network gates reported separately

Profile publication; variant timing. Allocation-variant timings diagnostic only.

Declared cells 909. Successful 268. Failed/missing 641.

| Case | Codec | PMD | TCP bytes median [min, max] | Byte savings % | CPU change % |
|---|---|---|---:|---:|---:|
| mixed | cbor_packed | off | 3.80557e+06 [3805573, 3805573] | unavailable | unavailable |
| mixed | cbor_packed | reset | 3.10559e+06 [3105589, 3105589] | 4.3 | 7.8 |
| mixed | cbor_packed | takeover | 3.02294e+06 [3022938, 3022938] | -0.6 | -35.1 |
| mixed | json | reset | 3.24361e+06 [3243610, 3243610] | 0.0 | 0.0 |
| mixed | json | takeover | 3.00485e+06 [3004851, 3004851] | 0.0 | 0.0 |
| mixed | msgpack | off | 3.80612e+06 [3806121, 3806121] | unavailable | unavailable |
| mixed | msgpack | reset | 3.11166e+06 [3111660, 3111660] | 4.1 | -12.5 |
| mixed | msgpack | takeover | 3.02374e+06 [3023735, 3023735] | -0.6 | -17.0 |
| sync:90:hex | cbor_packed | off | 85877 [85877, 85877] | 20.6 | 22.2 |
| sync:90:hex | cbor_packed | reset | 64821 [64821, 64821] | 8.8 | -47.2 |
| sync:90:hex | cbor_packed | takeover | 59828 [59828, 59828] | -4.8 | 20.4 |
| sync:90:hex | json | off | 108100 [108100, 108100] | 0.0 | 0.0 |
| sync:90:hex | json | reset | 71055 [71055, 71055] | 0.0 | 0.0 |
| sync:90:hex | json | takeover | 57079 [57079, 57079] | 0.0 | 0.0 |
| sync:90:hex | msgpack | off | 85980 [85980, 85980] | 20.5 | -15.9 |
| sync:90:hex | msgpack | takeover | 59857 [59857, 59857] | -4.9 | -24.8 |
| sync:90:raw | cbor_packed | off | 61261 [61261, 61261] | 28.7 | -64.6 |
| sync:90:raw | cbor_packed | reset | 61069 [61069, 61069] | 5.8 | -12.0 |
| sync:90:raw | cbor_packed | takeover | 54111 [54111, 54111] | 9.6 | 24.7 |
| sync:90:raw | msgpack | off | 61364 [61364, 61364] | 28.6 | 28.2 |

Largest observed CPU increases; descriptive, no significance claim.

| Case | Codec | PMD | CPU increase % |
|---|---|---|---:|
| auth_count | cbor_packed | off | 214.7 |
| bulk:10000 | cbor_packed | takeover | 210.4 |
| kind:3 | cbor_packed | reset | 201.5 |
| bulk:50000 | cbor_packed | reset | 156.6 |
| kind:0 | cbor_packed | off | 147.3 |

Binary/hex compares matching JSON. Raw compares same-codec hex. Negative savings retained.
Per-run publish/live p50/p95/p99, sample counts, CPU/RSS, allocation availability, packet metrics and failures in JSON.
Repetition points/median/range are descriptive. Smoke has no publication ranking. External campaigns separate.
