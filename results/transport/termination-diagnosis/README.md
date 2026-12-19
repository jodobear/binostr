# Captured controller termination

Supervisor captured SIGTERM from Codex PID 2705755, UID 1000, executable `/home/yo/.bun/install/global/node_modules/@openai/codex-linux-x64/vendor/x86_64-unknown-linux-musl/bin/codex`. Controller recorded the supervisor forwarding that signal; interrupted cell and earlier completed cells remain retained.

This proves signal origin for this recurrence. Codex internal reason remains unknown. Pool eviction was a hypothesis; actual controller polling did not prevent termination.

Bounded transient user-service control passed. Explicit service stop recorded systemd as sender and forwarded shutdown. Long campaigns will use an owned, explicitly stoppable user service outside tool-session process ownership. Poll actual service state/MainPID and retain sender logs. No change to Codex, FIPS or strfry.
