# Captured controller termination

Supervisor captured SIGTERM from Codex PID 2705755, UID 1000, executable `/home/yo/.bun/install/global/node_modules/@openai/codex-linux-x64/vendor/x86_64-unknown-linux-musl/bin/codex`. Controller recorded the supervisor forwarding that signal; interrupted cell and earlier completed cells remain retained.

This proves signal origin for this recurrence. Codex internal reason remains unknown. Pool eviction was a hypothesis; actual controller polling did not prevent termination.

Bounded transient user-service control passed. Explicit service stop recorded systemd as sender and forwarded shutdown. Full timing/allocation campaigns then completed in owned transient service, with actual state/MainPID polling every 45 s. No change to Codex, FIPS or strfry.

[Full-campaign evidence](full-campaign-evidence.json) records 18,141.9 s runtime, normal supervisor exit and zero received signals. Both 909-cell schedules and join finished. Phase exit codes retain failed/overloaded cells; supervisor exit zero does not mean every cell passed. Service inactive afterwards; no owned binostr containers remained.

[Invocation](full-campaign-launch.json), [phase outcomes](full-campaign-status.json), [sender log](full-campaign-supervisor-signals.jsonl) and [cgroup limits](full-campaign-runtime.json) retained. Service cgroup differs from earlier tool-owned runs. Keep CPU/tail comparisons within matching campaign context.
