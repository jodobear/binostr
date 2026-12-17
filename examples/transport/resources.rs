//! Endpoint process counters. Allocation instrumentation is a separate build.
use serde::Serialize;

pub fn start_barrier() -> std::io::Result<()> {
    use std::io::{Read, Write};
    if std::env::var("BINOSTR_START_BARRIER").as_deref() == Ok("1") {
        println!(
            "{}",
            serde_json::json!({"ready": "fixtures and oracle prepared"})
        );
        std::io::stdout().flush()?;
        std::io::stdin().read_exact(&mut [0u8])?;
    }
    Ok(())
}

pub fn monotonic_ns() -> std::io::Result<u64> {
    #[cfg(unix)]
    {
        let mut value = std::mem::MaybeUninit::<libc::timespec>::uninit();
        if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, value.as_mut_ptr()) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let value = unsafe { value.assume_init() };
        Ok(value.tv_sec as u64 * 1_000_000_000 + value.tv_nsec as u64)
    }
    #[cfg(not(unix))]
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "host CLOCK_MONOTONIC unavailable",
    ))
}

#[derive(Serialize)]
pub struct Usage {
    pub user_ns: u64,
    pub system_ns: u64,
    pub peak_rss_bytes: u64,
}
pub fn snapshot() -> Option<Usage> {
    #[cfg(unix)]
    {
        let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
        // getrusage initializes the complete rusage structure on success.
        if unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } != 0 {
            return None;
        }
        let usage = unsafe { usage.assume_init() };
        let ns = |v: libc::timeval| v.tv_sec as u64 * 1_000_000_000 + v.tv_usec as u64 * 1000;
        let rss_unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
        Some(Usage {
            user_ns: ns(usage.ru_utime),
            system_ns: ns(usage.ru_stime),
            peak_rss_bytes: usage.ru_maxrss as u64 * rss_unit,
        })
    }
    #[cfg(not(unix))]
    {
        None
    }
}
pub struct Measurement {
    before: Option<Usage>,
    #[cfg(feature = "allocation-instrumentation")]
    region: stats_alloc::Region<'static, std::alloc::System>,
}
impl Measurement {
    pub fn start() -> Self {
        Self {
            before: snapshot(),
            #[cfg(feature = "allocation-instrumentation")]
            region: stats_alloc::Region::new(&stats_alloc::INSTRUMENTED_SYSTEM),
        }
    }
    pub fn finish(self) -> serde_json::Value {
        let after = snapshot();
        #[cfg(feature = "allocation-instrumentation")]
        let stats = self.region.change();
        let cpu = self.before.zip(after).map(|(before, after)| serde_json::json!({
            "user_ns": after.user_ns - before.user_ns, "system_ns": after.system_ns - before.system_ns,
            "process_peak_rss_bytes": after.peak_rss_bytes, "rss_scope": "process lifetime including setup",
        }));
        #[cfg(feature = "allocation-instrumentation")]
        let allocations = {
            Some(
                serde_json::json!({"allocations": stats.allocations, "reallocations": stats.reallocations,
                "bytes_allocated": stats.bytes_allocated, "bytes_reallocated_delta": stats.bytes_reallocated}),
            )
        };
        #[cfg(not(feature = "allocation-instrumentation"))]
        let allocations: Option<serde_json::Value> = None;
        serde_json::json!({"cpu_memory": cpu, "rust_allocator": allocations,
            "allocation_instrumentation": cfg!(feature = "allocation-instrumentation")})
    }
}
