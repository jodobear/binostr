# Controlled transport comparison

controlled loopback workload suite; publication/network gates reported separately

Profile smoke; variant timing. Allocation-variant timings diagnostic only.

Declared cells 72. Successful 72. Failed/missing 0.

| Case | Codec | PMD | TCP bytes median [min, max] | Byte savings % | CPU change % |
|---|---|---|---:|---:|---:|
| mixed | cbor_packed | off | 13775 [13775, 13775] | 37.1 | 47.8 |
| mixed | cbor_packed | reset | 14044 [14044, 14046] | 14.9 | 66.6 |
| mixed | cbor_packed | takeover | 12489 [12479, 12494] | -4.3 | 1.5 |
| mixed | json | off | 21900 [21900, 21900] | 0.0 | 0.0 |
| mixed | json | reset | 16496 [16494, 16497] | 0.0 | 0.0 |
| mixed | json | takeover | 11970 [11963, 11972] | 0.0 | 0.0 |
| mixed | msgpack | off | 13790 [13790, 13790] | 37.0 | -20.8 |
| mixed | msgpack | reset | 14130 [14128, 14130] | 14.3 | 20.7 |
| mixed | msgpack | takeover | 12494 [12493, 12500] | -4.4 | 2.9 |
| sync:90:hex | cbor_packed | off | 3200 [3200, 3200] | 10.9 | -29.4 |
| sync:90:hex | cbor_packed | reset | 2637 [2637, 2637] | 2.7 | -0.4 |
| sync:90:hex | cbor_packed | takeover | 2516 [2516, 2516] | -0.0 | 13.0 |
| sync:90:hex | json | off | 3590 [3590, 3590] | 0.0 | 0.0 |
| sync:90:hex | json | reset | 2709 [2709, 2709] | 0.0 | 0.0 |
| sync:90:hex | json | takeover | 2515 [2515, 2515] | 0.0 | 0.0 |
| sync:90:hex | msgpack | off | 3206 [3206, 3206] | 10.7 | -1.0 |
| sync:90:hex | msgpack | reset | 2660 [2660, 2660] | 1.8 | 13.3 |
| sync:90:hex | msgpack | takeover | 2544 [2544, 2544] | -1.2 | -4.7 |
| sync:90:raw | cbor_packed | off | 2238 [2238, 2238] | 30.1 | 7.4 |
| sync:90:raw | cbor_packed | reset | 2510 [2510, 2510] | 4.8 | -6.3 |
| sync:90:raw | cbor_packed | takeover | 2355 [2355, 2355] | 6.4 | -17.7 |
| sync:90:raw | msgpack | off | 2244 [2244, 2244] | 30.0 | -16.5 |
| sync:90:raw | msgpack | reset | 2523 [2523, 2523] | 5.2 | -12.4 |
| sync:90:raw | msgpack | takeover | 2374 [2374, 2374] | 6.7 | -14.4 |

Largest observed CPU increases; descriptive, no significance claim.

| Case | Codec | PMD | CPU increase % |
|---|---|---|---:|
| mixed | cbor_packed | reset | 66.6 |
| mixed | cbor_packed | off | 47.8 |
| mixed | msgpack | reset | 20.7 |
| sync:90:hex | msgpack | reset | 13.3 |
| sync:90:hex | cbor_packed | takeover | 13.0 |

Binary/hex compares matching JSON. Raw compares same-codec hex. Negative savings retained.
Per-run publish/live p50/p95/p99, sample counts, CPU/RSS, allocation availability, packet metrics and failures in JSON.
Repetition points/median/range are descriptive. Smoke has no publication ranking. External campaigns separate.
