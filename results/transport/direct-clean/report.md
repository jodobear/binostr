# Network transport comparison

measured finite transport in Docker/netem; emulated network; gross TX includes idle mesh

Declared 72. Recorded 72; successful 72; missing 0. Raw per-edge packets, idle windows, CPU/RSS, tails and oracle evidence retained per cell.

| Hops or direct links | Case | Codec | PMD | Aggregate TX median [min, max] | Savings % |
|---:|---|---|---|---:|---:|
| 1 | mixed | cbor_packed | off | 20261 [20129, 20327] | 28.8 |
| 1 | mixed | cbor_packed | reset | 20397 [20334, 20466] | 11.8 |
| 1 | mixed | cbor_packed | takeover | 18773 [18709, 18969] | -3.6 |
| 1 | mixed | json | off | 28452 [28320, 28518] | 0.0 |
| 1 | mixed | json | reset | 23114 [23113, 23247] | 0.0 |
| 1 | mixed | json | takeover | 18116 [18112, 18191] | 0.0 |
| 1 | mixed | msgpack | off | 20276 [20210, 20408] | 28.7 |
| 1 | mixed | msgpack | reset | 20616 [20484, 20616] | 10.8 |
| 1 | mixed | msgpack | takeover | 18705 [18651, 18710] | -3.3 |
| 1 | sync:90:hex | cbor_packed | off | 4735 [4735, 4735] | 7.6 |
| 1 | sync:90:hex | cbor_packed | reset | 4172 [4172, 4172] | 1.7 |
| 1 | sync:90:hex | cbor_packed | takeover | 4051 [4051, 4051] | -0.0 |
| 1 | sync:90:hex | json | off | 5125 [5125, 5125] | 0.0 |
| 1 | sync:90:hex | json | reset | 4244 [4244, 4244] | 0.0 |
| 1 | sync:90:hex | json | takeover | 4050 [4050, 4050] | 0.0 |
| 1 | sync:90:hex | msgpack | off | 4741 [4741, 4741] | 7.5 |
| 1 | sync:90:hex | msgpack | reset | 4195 [4195, 4195] | 1.2 |
| 1 | sync:90:hex | msgpack | takeover | 4079 [4079, 4079] | -0.7 |
| 1 | sync:90:raw | cbor_packed | off | 3773 [3773, 3773] | 20.3 |
| 1 | sync:90:raw | cbor_packed | reset | 4045 [4045, 4045] | 3.0 |
| 1 | sync:90:raw | cbor_packed | takeover | 3890 [3890, 3890] | 4.0 |
| 1 | sync:90:raw | msgpack | off | 3779 [3779, 3779] | 20.3 |
| 1 | sync:90:raw | msgpack | reset | 4058 [4058, 4058] | 3.3 |
| 1 | sync:90:raw | msgpack | takeover | 3909 [3909, 3909] | 4.2 |
