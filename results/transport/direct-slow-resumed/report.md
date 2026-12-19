# Network transport comparison

measured finite transport in Docker/netem; emulated network; gross TX includes idle mesh

Declared 22. Recorded 22; successful 22; missing 0. Raw per-edge packets, idle windows, CPU/RSS, tails and oracle evidence retained per cell.

| Hops or direct links | Case | Codec | PMD | Aggregate TX median [min, max] | Savings % |
|---:|---|---|---|---:|---:|
| 1 | mixed | cbor_packed | off | 20591 [20591, 20591] | 28.3 |
| 1 | mixed | cbor_packed | reset | 21263 [21263, 21263] | 8.3 |
| 1 | mixed | json | off | 28716 [28716, 28716] | 0.0 |
| 1 | mixed | json | reset | 23178 [23178, 23178] | 0.0 |
| 1 | mixed | json | takeover | 18714 [18714, 18714] | 0.0 |
| 1 | mixed | msgpack | off | 20954 [20954, 20954] | 27.0 |
| 1 | mixed | msgpack | reset | 20882 [20882, 20882] | 9.9 |
| 1 | mixed | msgpack | takeover | 19312 [19312, 19312] | -3.2 |
| 1 | sync:90:hex | cbor_packed | reset | 4238 [4238, 4238] | 1.7 |
| 1 | sync:90:hex | cbor_packed | takeover | 4051 [4051, 4051] | 1.6 |
| 1 | sync:90:hex | json | off | 5191 [5191, 5191] | 0.0 |
| 1 | sync:90:hex | json | reset | 4310 [4310, 4310] | 0.0 |
| 1 | sync:90:hex | json | takeover | 4116 [4116, 4116] | 0.0 |
| 1 | sync:90:hex | msgpack | off | 4807 [4807, 4807] | 7.4 |
| 1 | sync:90:hex | msgpack | reset | 4261 [4261, 4261] | 1.1 |
| 1 | sync:90:hex | msgpack | takeover | 4223 [4223, 4223] | -2.6 |
| 1 | sync:90:raw | cbor_packed | off | 3839 [3839, 3839] | unavailable |
| 1 | sync:90:raw | cbor_packed | reset | 4111 [4111, 4111] | 3.0 |
| 1 | sync:90:raw | cbor_packed | takeover | 3956 [3956, 3956] | 2.3 |
| 1 | sync:90:raw | msgpack | off | 3845 [3845, 3845] | 20.0 |
| 1 | sync:90:raw | msgpack | reset | 4124 [4124, 4124] | 3.2 |
| 1 | sync:90:raw | msgpack | takeover | 3975 [3975, 3975] | 5.9 |
