# Controlled transport comparison

controlled loopback workload suite; publication/network gates reported separately

Profile publication; variant timing. Allocation-variant timings diagnostic only.

Declared cells 909. Successful 907. Failed/missing 2.

| Case | Codec | PMD | TCP bytes median [min, max] | Byte savings % | CPU change % |
|---|---|---|---:|---:|---:|
| mixed | cbor_packed | off | 3.80557e+06 [3805573, 3805573] | 11.5 | -15.1 |
| mixed | cbor_packed | reset | 3.10559e+06 [3105590, 3105590] | 4.3 | 31.9 |
| mixed | cbor_packed | takeover | 3.02292e+06 [3022917, 3022941] | -0.6 | -46.7 |
| mixed | json | off | 4.29777e+06 [4297769, 4297769] | 0.0 | 0.0 |
| mixed | json | reset | 3.24361e+06 [3243608, 3243613] | 0.0 | 0.0 |
| mixed | json | takeover | 3.00485e+06 [3004846, 3004853] | 0.0 | 0.0 |
| mixed | msgpack | off | 3.80612e+06 [3806121, 3806121] | 11.4 | 18.1 |
| mixed | msgpack | reset | 3.11166e+06 [3111656, 3111660] | 4.1 | -7.4 |
| mixed | msgpack | takeover | 3.02373e+06 [3023732, 3023741] | -0.6 | -31.8 |
| sync:90:hex | cbor_packed | off | 85877 [85877, 85877] | 20.6 | -15.6 |
| sync:90:hex | cbor_packed | reset | 64821 [64821, 64821] | 8.8 | -5.9 |
| sync:90:hex | cbor_packed | takeover | 59828 [59828, 59828] | -4.8 | -9.2 |
| sync:90:hex | json | off | 108100 [108100, 108100] | 0.0 | 0.0 |
| sync:90:hex | json | reset | 71055 [71055, 71055] | 0.0 | 0.0 |
| sync:90:hex | json | takeover | 57079 [57079, 57079] | 0.0 | 0.0 |
| sync:90:hex | msgpack | off | 85980 [85980, 85980] | 20.5 | 0.3 |
| sync:90:hex | msgpack | reset | 65160 [65160, 65160] | 8.3 | 16.2 |
| sync:90:hex | msgpack | takeover | 59857 [59857, 59857] | -4.9 | -31.1 |
| sync:90:raw | cbor_packed | off | 61261 [61261, 61261] | 28.7 | -46.8 |
| sync:90:raw | cbor_packed | reset | 61069 [61069, 61069] | 5.8 | 97.6 |
| sync:90:raw | cbor_packed | takeover | 54111 [54111, 54111] | 9.6 | 38.1 |
| sync:90:raw | msgpack | off | 61364 [61364, 61364] | 28.6 | -23.3 |
| sync:90:raw | msgpack | reset | 61346 [61346, 61346] | 5.9 | -21.0 |
| sync:90:raw | msgpack | takeover | 54153 [54153, 54153] | 9.5 | 54.5 |

Largest observed CPU increases; descriptive, no significance claim.

| Case | Codec | PMD | CPU increase % |
|---|---|---|---:|
| publish_fetch | cbor_packed | reset | 134.9 |
| reconnect:idle | cbor_packed | takeover | 129.8 |
| kind:10002 | msgpack | takeover | 107.5 |
| sync:50:raw | msgpack | takeover | 99.6 |
| sync:90:raw | cbor_packed | reset | 97.6 |

Binary/hex compares matching JSON. Raw compares same-codec hex. Negative savings retained.
Per-run publish/live p50/p95/p99, sample counts, CPU/RSS, allocation availability, packet metrics and failures in JSON.
Repetition points/median/range are descriptive. Smoke has no publication ranking. External campaigns separate.
