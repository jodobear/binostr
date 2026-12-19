# Private evidence backup

Private directory, relative to the checkout: `.local-artifacts/transport-publication/`. About 7 GiB on the study host. Git ignores it; cloning GitHub does not restore it. Independent backup coverage has not been verified.

| File or directory | Contents |
|---|---|
| `retained-evidence.tar.gz` | Original transport campaigns, captures, logs, pinned images and raw failures; 7,072,744,275 bytes |
| `contributor-refresh.tar.gz` | Synthetic-corpus publication refresh, repeated Criterion samples, host observations and failed prerequisites; 480,725 bytes |
| `poi-publication.tar.gz` | Separate poi replication, all three raw Criterion runs, setup failure, host/tool metadata and runner; 372,198 bytes |
| `legacy-corpus/`, `historical-results/` | Original corpus and historical reports, preserved before replacement |
| `source*.bundle`, manifests and CI logs | Source snapshots, integrity records and validation evidence |

Back up the whole directory, including small manifests and historical material. Keep an independent copy on another device or backup service, with access restricted to intended custodians. Original corpus provenance remains undocumented; its private preservation does not establish redistribution rights. Temporary working copies under the host cache and the poi campaign cache are not a verified backup of the complete study.

After copying, verify destination bytes against source and the committed manifests. Main archive SHA-256: `f5bcf32c818baa6124cd9154a1816ba429a3a9d33310ab88b3ae058fbb7497c0`. The original archive was independently restored and all 40,839 evidence files verified; poi restoration verified 67 files and all 156 raw estimate intervals. These audits establish integrity at verification time, not continuing backup coverage.

| Archive | Committed integrity record |
|---|---|
| Original transport | [Durable archive manifest](../results/transport/durable-archive.json) |
| Contributor refresh | [Contributor evidence](../results/transport/contributor-evidence.json) |
| Poi replication | [Evidence manifest](../results/poi-publication/evidence-manifest.json), [verification](../results/poi-publication/verification.json) |

To restore original transport evidence, extract into an empty private directory and run:

```sh
python3 scripts/verify_transport_publication.py \
  --raw-root /absolute/path/to/restored-evidence \
  --checks results/transport/publication-checks.json \
  --output /absolute/path/to/verification.json
```

Keep archives and their manifests until replacement backups pass integrity and restore checks. No backup destination or transfer was configured by this documentation change.
