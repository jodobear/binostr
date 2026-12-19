# Controlled transport comparison

controlled loopback workload suite; publication/network gates reported separately

Profile publication; variant allocation. Allocation-variant timings diagnostic only.

Declared cells 909. Successful 907. Failed/missing 2.

| Case | Codec | PMD | TCP bytes median [min, max] | Byte savings % | CPU change % |
|---|---|---|---:|---:|---:|
| mixed | cbor_packed | off | 3.80557e+06 [3805573, 3805573] | 11.5 | unavailable |
| mixed | cbor_packed | reset | 3.10559e+06 [3105589, 3105592] | 4.3 | unavailable |
| mixed | cbor_packed | takeover | 3.02292e+06 [3022916, 3022930] | -0.6 | unavailable |
| mixed | json | off | 4.29777e+06 [4297769, 4297769] | 0.0 | unavailable |
| mixed | json | reset | 3.24361e+06 [3243609, 3243613] | 0.0 | unavailable |
| mixed | json | takeover | 3.00484e+06 [3004845, 3004845] | 0.0 | unavailable |
| mixed | msgpack | off | 3.80612e+06 [3806121, 3806121] | 11.4 | unavailable |
| mixed | msgpack | reset | 3.11166e+06 [3111656, 3111661] | 4.1 | unavailable |
| mixed | msgpack | takeover | 3.02373e+06 [3023723, 3023736] | -0.6 | unavailable |
| sync:90:hex | cbor_packed | off | 85877 [85877, 85877] | 20.6 | unavailable |
| sync:90:hex | cbor_packed | reset | 64821 [64821, 64821] | 8.8 | unavailable |
| sync:90:hex | cbor_packed | takeover | 59828 [59828, 59828] | -4.8 | unavailable |
| sync:90:hex | json | off | 108100 [108100, 108100] | 0.0 | unavailable |
| sync:90:hex | json | reset | 71055 [71055, 71055] | 0.0 | unavailable |
| sync:90:hex | json | takeover | 57079 [57079, 57079] | 0.0 | unavailable |
| sync:90:hex | msgpack | off | 85980 [85980, 85980] | 20.5 | unavailable |
| sync:90:hex | msgpack | reset | 65160 [65160, 65160] | 8.3 | unavailable |
| sync:90:hex | msgpack | takeover | 59857 [59857, 59857] | -4.9 | unavailable |
| sync:90:raw | cbor_packed | off | 61261 [61261, 61261] | 28.7 | unavailable |
| sync:90:raw | cbor_packed | reset | 61069 [61069, 61069] | 5.8 | unavailable |
| sync:90:raw | cbor_packed | takeover | 54111 [54111, 54111] | 9.6 | unavailable |
| sync:90:raw | msgpack | off | 61364 [61364, 61364] | 28.6 | unavailable |
| sync:90:raw | msgpack | reset | 61346 [61346, 61346] | 5.9 | unavailable |
| sync:90:raw | msgpack | takeover | 54153 [54153, 54153] | 9.5 | unavailable |

Binary/hex compares matching JSON. Raw compares same-codec hex. Negative savings retained.
Per-run publish/live p50/p95/p99, sample counts, CPU/RSS, allocation availability, packet metrics and failures in JSON.
Repetition points/median/range are descriptive. Smoke has no publication ranking. External campaigns separate.
