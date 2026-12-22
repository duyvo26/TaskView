//! Memory usage sampler built on Mach VM statistics and sysctls.

use crate::sampler::snapshot::MemoryStats;
use crate::sys::mach::{calculate_memory_stats, read_memory_raw};

/// Reads one memory frame. Returns `None` when the Mach/sysctl queries fail.
pub fn sample() -> Option<MemoryStats> {
    let raw = read_memory_raw()?;
    Some(calculate_memory_stats(&raw))
}

/// Converts bytes to a binary-unit string using macOS-style GB/MB labels.
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;

    let value = bytes as f64;
    if value >= GIB {
        format!("{:.2} GB", value / GIB)
    } else if value >= MIB {
        format!("{:.1} MB", value / MIB)
    } else if value >= KIB {
        format!("{:.0} KB", value / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_binary_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(16_384), "16 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(8 * 1024 * 1024 * 1024), "8.00 GB");
    }
}
