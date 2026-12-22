//! CPU usage sampler based on Mach processor tick counters.

use crate::sampler::snapshot::CpuStats;
use crate::sys::mach::{CpuTicks, read_core_counts, read_cpu_ticks};

/// Computes `(total_pct, per_core_pct)` from two consecutive tick snapshots.
///
/// Deltas use wrapping subtraction because the kernel counters are `u32` and may
/// wrap around. Cores with no elapsed ticks report 0 %. When the two snapshots
/// have different lengths, the result is all zeros.
pub fn compute_usage(prev: &[CpuTicks], cur: &[CpuTicks]) -> (f32, Vec<f32>) {
    if prev.len() != cur.len() || cur.is_empty() {
        return (0.0, vec![0.0; cur.len()]);
    }

    let mut per_core = Vec::with_capacity(cur.len());
    let mut sum_busy: u64 = 0;
    let mut sum_total: u64 = 0;

    for (old, new) in prev.iter().zip(cur.iter()) {
        let d_user = new.user.wrapping_sub(old.user) as u64;
        let d_system = new.system.wrapping_sub(old.system) as u64;
        let d_idle = new.idle.wrapping_sub(old.idle) as u64;
        let d_nice = new.nice.wrapping_sub(old.nice) as u64;

        let busy = d_user.saturating_add(d_system).saturating_add(d_nice);
        let total = busy.saturating_add(d_idle);

        let pct = if total == 0 {
            0.0
        } else {
            ((busy as f64 / total as f64) * 100.0) as f32
        };
        per_core.push(pct.clamp(0.0, 100.0));

        sum_busy = sum_busy.saturating_add(busy);
        sum_total = sum_total.saturating_add(total);
    }

    let total_pct = if sum_total == 0 {
        0.0
    } else {
        (((sum_busy as f64 / sum_total as f64) * 100.0) as f32).clamp(0.0, 100.0)
    };

    (total_pct, per_core)
}

/// Stateful CPU sampler: keeps the previous tick snapshot for delta calculation.
pub struct CpuSampler {
    prev: Option<Vec<CpuTicks>>,
    /// Number of performance cores, or 0 when the P/E split is unknown.
    p_cores: usize,
}

impl CpuSampler {
    /// Creates the sampler and reads the static P/E core counts once.
    pub fn new() -> Self {
        let (p, e) = read_core_counts();
        Self {
            prev: None,
            p_cores: if e > 0 { p } else { 0 },
        }
    }

    /// Drops the baseline so the next sample reports 0 % (used after resume).
    pub fn reset(&mut self) {
        self.prev = None;
    }

    /// Samples CPU usage. Returns `None` when tick counters are unavailable.
    pub fn sample(&mut self) -> Option<CpuStats> {
        let current = read_cpu_ticks();
        if current.is_empty() {
            self.prev = None;
            return None;
        }

        let core_count = current.len();
        let p_cores = if self.p_cores > 0 && self.p_cores < core_count {
            self.p_cores
        } else {
            0
        };

        let (total_pct, per_core_pct) = match self.prev.take() {
            Some(prev) if prev.len() == core_count => compute_usage(&prev, &current),
            _ => (0.0, vec![0.0; core_count]),
        };

        self.prev = Some(current);
        Some(CpuStats {
            total_pct,
            per_core_pct,
            p_cores,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticks(user: u32, system: u32, idle: u32, nice: u32) -> CpuTicks {
        CpuTicks {
            user,
            system,
            idle,
            nice,
        }
    }

    #[test]
    fn first_sample_is_zero() {
        let (total, per_core) = compute_usage(&[], &[ticks(10, 5, 100, 0)]);
        assert_eq!(total, 0.0);
        assert_eq!(per_core, vec![0.0]);
    }

    #[test]
    fn computes_per_core_and_total_deltas() {
        let prev = [ticks(100, 50, 850, 0), ticks(10, 0, 90, 0)];
        let cur = [ticks(140, 70, 890, 0), ticks(30, 0, 130, 0)];
        // Core 1: busy delta 60, idle delta 40 -> 60 %
        // Core 2: busy delta 20, idle delta 40 -> 33.333 %
        // Total: busy 80, total 160 -> 50 %
        let (total, per_core) = compute_usage(&prev, &cur);
        assert!((per_core[0] - 60.0).abs() < 0.01);
        assert!((per_core[1] - 33.333_336).abs() < 0.01);
        assert!((total - 50.0).abs() < 0.01);
    }

    #[test]
    fn handles_tick_wraparound() {
        let prev = [ticks(u32::MAX - 10, 0, 100, 0)];
        let cur = [ticks(9, 0, 112, 0)];
        // user delta = 20, idle delta = 12 -> 62.5 %
        let (total, per_core) = compute_usage(&prev, &cur);
        assert!((per_core[0] - 62.5).abs() < 0.01);
        assert!((total - 62.5).abs() < 0.01);
    }

    #[test]
    fn no_elapsed_ticks_reports_zero_instead_of_nan() {
        let t = [ticks(5, 5, 5, 5)];
        let (total, per_core) = compute_usage(&t, &t);
        assert_eq!(total, 0.0);
        assert_eq!(per_core, vec![0.0]);
    }
}
