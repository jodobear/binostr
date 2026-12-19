# Network transport comparison

measured finite transport in Docker/netem; emulated network; gross TX includes idle mesh

Declared 72. Recorded 51; successful 50; missing 21. Raw per-edge packets, idle windows, CPU/RSS, tails and oracle evidence retained per cell.

| Hops or direct links | Case | Codec | PMD | Aggregate TX median [min, max] | Savings % |
|---:|---|---|---|---:|---:|
| 1 | mixed | cbor_packed | off | 20558 [20525, 20591] | 28.9 |
| 1 | mixed | cbor_packed | reset | 20606 [20579, 20633] | 10.8 |
| 1 | mixed | cbor_packed | takeover | 19235 [19230, 19236] | unavailable |
| 1 | mixed | json | off | 28899 [28782, 29016] | 0.0 |
| 1 | mixed | json | reset | 23098 [22783, 23413] | 0.0 |
| 1 | mixed | json | takeover | 18560 [18403, 18717] | 0.0 |
| 1 | mixed | msgpack | off | 20309 [20078, 20540] | 29.7 |
| 1 | mixed | msgpack | reset | 20995 [20916, 21074] | 9.1 |
| 1 | mixed | msgpack | takeover | 19183 [19114, 19252] | -3.4 |
| 1 | sync:90:hex | cbor_packed | off | 4801 [4801, 5943] | unavailable |
| 1 | sync:90:hex | cbor_packed | reset | 4238 [4238, 4238] | 1.7 |
| 1 | sync:90:hex | cbor_packed | takeover | 4546.5 [4117, 4976] | -10.5 |
| 1 | sync:90:hex | json | off | 5191 [5191, 5191] | 0.0 |
| 1 | sync:90:hex | json | reset | 4310 [4310, 4310] | 0.0 |
| 1 | sync:90:hex | json | takeover | 4116 [4116, 4116] | 0.0 |
| 1 | sync:90:hex | msgpack | off | 4807 [4807, 4807] | 7.4 |
| 1 | sync:90:hex | msgpack | reset | 4261 [4261, 4261] | 1.1 |
| 1 | sync:90:hex | msgpack | takeover | 4178 [4145, 4211] | -1.5 |
| 1 | sync:90:raw | cbor_packed | off | 3839 [3839, 3839] | unavailable |
| 1 | sync:90:raw | cbor_packed | reset | 4111 [4111, 4111] | 3.0 |
| 1 | sync:90:raw | cbor_packed | takeover | 4323.5 [3956, 4691] | 4.9 |
| 1 | sync:90:raw | msgpack | off | 3812 [3779, 3845] | 20.7 |
| 1 | sync:90:raw | msgpack | reset | 4124 [4124, 4124] | 3.2 |
| 1 | sync:90:raw | msgpack | takeover | 3975 [3975, 3975] | 4.9 |
