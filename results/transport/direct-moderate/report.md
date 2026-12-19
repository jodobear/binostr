# Network transport comparison

measured finite transport in Docker/netem; emulated network; gross TX includes idle mesh

Declared 72. Recorded 72; successful 72; missing 0. Raw per-edge packets, idle windows, CPU/RSS, tails and oracle evidence retained per cell.

| Hops or direct links | Case | Codec | PMD | Aggregate TX median [min, max] | Savings % |
|---:|---|---|---|---:|---:|
| 1 | mixed | cbor_packed | off | 20459 [20261, 20459] | 28.6 |
| 1 | mixed | cbor_packed | reset | 20740 [20730, 20860] | 10.5 |
| 1 | mixed | cbor_packed | takeover | 18908 [18842, 19030] | -2.1 |
| 1 | mixed | json | off | 28650 [28584, 28782] | 0.0 |
| 1 | mixed | json | reset | 23179 [23177, 23245] | 0.0 |
| 1 | mixed | json | takeover | 18513 [18321, 18581] | 0.0 |
| 1 | mixed | msgpack | off | 20474 [20276, 20540] | 28.5 |
| 1 | mixed | msgpack | reset | 20683 [20615, 20749] | 10.8 |
| 1 | mixed | msgpack | takeover | 18907 [18781, 19106] | -2.1 |
| 1 | sync:90:hex | cbor_packed | off | 4735 [4735, 4801] | 7.6 |
| 1 | sync:90:hex | cbor_packed | reset | 4172 [4172, 4238] | 1.7 |
| 1 | sync:90:hex | cbor_packed | takeover | 4051 [4051, 4117] | 1.6 |
| 1 | sync:90:hex | json | off | 5125 [5125, 5125] | 0.0 |
| 1 | sync:90:hex | json | reset | 4244 [4178, 4244] | 0.0 |
| 1 | sync:90:hex | json | takeover | 4116 [4050, 4116] | 0.0 |
| 1 | sync:90:hex | msgpack | off | 4741 [4741, 4807] | 7.5 |
| 1 | sync:90:hex | msgpack | reset | 4195 [4195, 4195] | 1.2 |
| 1 | sync:90:hex | msgpack | takeover | 4079 [4079, 4079] | 0.9 |
| 1 | sync:90:raw | cbor_packed | off | 3773 [3773, 3839] | 20.3 |
| 1 | sync:90:raw | cbor_packed | reset | 4045 [4045, 4045] | 3.0 |
| 1 | sync:90:raw | cbor_packed | takeover | 3890 [3890, 3956] | 4.0 |
| 1 | sync:90:raw | msgpack | off | 3779 [3779, 3845] | 20.3 |
| 1 | sync:90:raw | msgpack | reset | 4058 [4058, 4124] | 3.3 |
| 1 | sync:90:raw | msgpack | takeover | 3909 [3909, 3909] | 4.2 |
