# Stock strfry JSON reference

Separate native persistence/cache implementation. Bidirectional takeover unsupported.

| Case | PMD | Success / runs | TCP bytes median [min, max] |
|---|---|---:|---:|
| auth_count | off | 3 / 3 | 18541 [18541, 18541] |
| auth_count | reset | 3 / 3 | 13796 [13796, 13801] |
| auth_count | takeover | 0 / 3 | unavailable |
| publish_fetch | off | 3 / 3 | 17771 [17771, 17771] |
| publish_fetch | reset | 3 / 3 | 13138 [13138, 13138] |
| publish_fetch | takeover | 0 / 3 | unavailable |
| sync:90:hex | off | 3 / 3 | 3611 [3611, 3611] |
| sync:90:hex | reset | 3 / 3 | 2707 [2707, 2707] |
| sync:90:hex | takeover | 0 / 3 | unavailable |
