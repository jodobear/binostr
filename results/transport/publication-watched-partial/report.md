# Controlled transport comparison

controlled loopback workload suite; publication/network gates reported separately

Profile publication; variant timing. Allocation-variant timings diagnostic only.

Declared cells 909. Successful 117. Failed/missing 792.

| Case | Codec | PMD | TCP bytes median [min, max] | Byte savings % | CPU change % |
|---|---|---|---:|---:|---:|
| mixed | cbor_packed | takeover | 3.02293e+06 [3022932, 3022932] | unavailable | unavailable |
| mixed | msgpack | takeover | 3.02372e+06 [3023725, 3023725] | unavailable | unavailable |
| sync:90:hex | cbor_packed | reset | 64821 [64821, 64821] | 8.8 | -35.3 |
| sync:90:hex | cbor_packed | takeover | 59828 [59828, 59828] | -4.8 | 14.6 |
| sync:90:hex | json | reset | 71055 [71055, 71055] | 0.0 | 0.0 |
| sync:90:hex | json | takeover | 57079 [57079, 57079] | 0.0 | 0.0 |
| sync:90:hex | msgpack | off | 85980 [85980, 85980] | unavailable | unavailable |
| sync:90:raw | cbor_packed | off | 61261 [61261, 61261] | unavailable | unavailable |
| sync:90:raw | cbor_packed | reset | 61069 [61069, 61069] | 5.8 | 50.5 |
| sync:90:raw | cbor_packed | takeover | 54111 [54111, 54111] | 9.6 | -19.7 |
| sync:90:raw | msgpack | off | 61364 [61364, 61364] | 28.6 | -40.0 |

Largest observed CPU increases; descriptive, no significance claim.

| Case | Codec | PMD | CPU increase % |
|---|---|---|---:|
| kind:7 | cbor_packed | reset | 135.6 |
| kind:3 | msgpack | off | 114.8 |
| kind:0 | cbor_packed | takeover | 103.6 |
| kind:4 | cbor_packed | off | 102.1 |
| kind:1059 | cbor_packed | reset | 98.0 |

Binary/hex compares matching JSON. Raw compares same-codec hex. Negative savings retained.
Per-run publish/live p50/p95/p99, sample counts, CPU/RSS, allocation availability, packet metrics and failures in JSON.
Repetition points/median/range are descriptive. Smoke has no publication ranking. External campaigns separate.
