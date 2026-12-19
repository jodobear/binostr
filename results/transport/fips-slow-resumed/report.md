# Network transport comparison

measured finite transport in Docker/netem; emulated network; gross TX includes idle mesh

Declared 20. Recorded 20; successful 19; missing 0. Raw per-edge packets, idle windows, CPU/RSS, tails and oracle evidence retained per cell.

| Hops or direct links | Case | Codec | PMD | Aggregate TX median [min, max] | Savings % |
|---:|---|---|---|---:|---:|
| 1 | mixed | cbor_packed | takeover | 74215 [74215, 74215] | unavailable |
| 1 | sync:90:hex | cbor_packed | off | 29552 [29552, 29552] | unavailable |
| 1 | sync:90:hex | msgpack | off | 15013 [15013, 15013] | unavailable |
| 1 | sync:90:raw | cbor_packed | off | 32726 [32726, 32726] | -10.7 |
| 1 | sync:90:raw | msgpack | reset | 16629 [16629, 16629] | unavailable |
| 2 | mixed | json | reset | 164791 [164791, 164791] | 0.0 |
| 2 | sync:90:raw | cbor_packed | reset | 55770 [55770, 55770] | unavailable |
| 2 | sync:90:raw | cbor_packed | takeover | 45223 [45223, 45223] | unavailable |
| 2 | sync:90:raw | msgpack | reset | 34562 [34562, 34562] | unavailable |
| 3 | sync:90:hex | json | off | 73366 [73366, 73366] | 0.0 |
| 3 | sync:90:hex | msgpack | reset | 40578 [40578, 40578] | unavailable |
| 3 | sync:90:raw | cbor_packed | takeover | 47600 [47600, 47600] | unavailable |
| 4 | mixed | json | off | 270730 [270730, 270730] | 0.0 |
| 4 | mixed | msgpack | off | 183308 [183308, 183308] | 32.3 |
| 4 | sync:90:hex | cbor_packed | off | 107372 [107372, 107372] | unavailable |
| 4 | sync:90:hex | cbor_packed | reset | unavailable | unavailable |
| 4 | sync:90:hex | json | takeover | 76935 [76935, 76935] | 0.0 |
| 4 | sync:90:hex | msgpack | off | 63542 [63542, 63542] | unavailable |
| 4 | sync:90:hex | msgpack | takeover | 122770 [122770, 122770] | -59.6 |
| 4 | sync:90:raw | msgpack | takeover | 79016 [79016, 79016] | 35.6 |
