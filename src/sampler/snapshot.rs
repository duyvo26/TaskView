//! Data contract shared between the sampler engine and the UI layer.
//!
//! All values are plain data (no FFI handles) so a [`Snapshot`] can be moved
//! cheaply between the sampler thread and the main (AppKit) thread.

/// Grouping of a temperature sensor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempGroup {
    /// CPU / SoC die sensors (e.g. `PMU tdie1..7`).
    CpuDie,
    /// Best-effort GPU sensor group (only when an explicit GPU sensor exists).
    Gpu,
    /// Everything else (rails, battery, charger, NAND, ...).
    Other,
}

/// A single temperature sensor reading.
#[derive(Clone, Debug)]
pub struct TempSensor {
    /// Sensor product name reported by IOHID (e.g. `PMU tdie3`).
    pub name: String,
    /// Last reading in degrees Celsius, if the sensor returned a value.
    pub celsius: Option<f32>,
    /// Best-effort group classification.
    pub group: TempGroup,
}

/// CPU usage statistics.
#[derive(Clone, Debug, Default)]
pub struct CpuStats {
    /// Overall CPU usage percentage (0.0 - 100.0).
    pub total_pct: f32,
    /// Per-core usage percentages in the order reported by the kernel.
    pub per_core_pct: Vec<f32>,
    /// Number of performance cores (from `hw.perflevel0.logicalcpu`), 0 if unknown.
    pub p_cores: usize,
}

impl CpuStats {
    /// Number of logical cores seen in the per-core list.
    pub fn core_count(&self) -> usize {
        self.per_core_pct.len()
    }

    /// Average usage of the performance cores, when known.
    pub fn p_core_avg(&self) -> Option<f32> {
        if self.p_cores == 0 || self.p_cores >= self.per_core_pct.len() {
            return None;
        }
        let slice = &self.per_core_pct[..self.p_cores];
        Some(slice.iter().sum::<f32>() / slice.len() as f32)
    }

    /// Average usage of the efficiency cores, when known.
    pub fn e_core_avg(&self) -> Option<f32> {
        if self.p_cores == 0 || self.p_cores >= self.per_core_pct.len() {
            return None;
        }
        let slice = &self.per_core_pct[self.p_cores..];
        Some(slice.iter().sum::<f32>() / slice.len() as f32)
    }
}

/// Memory and swap statistics (values in bytes).
#[derive(Clone, Debug, Default)]
pub struct MemoryStats {
    pub total_bytes: u64,
    /// Activity Monitor style "Memory Used": app + wired + compressed.
    pub used_bytes: u64,
    pub app_bytes: u64,
    pub wired_bytes: u64,
    pub compressed_bytes: u64,
    pub cached_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    /// `kern.memorystatus_vm_pressure_level`: 1 normal, 2 warning, 4 critical, 0 unknown.
    pub pressure_level: u32,
}

impl MemoryStats {
    /// Percentage of physical memory in use (0.0 - 100.0).
    pub fn used_pct(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        (self.used_bytes as f64 / self.total_bytes as f64 * 100.0) as f32
    }

    /// Percentage of swap in use (0.0 - 100.0).
    pub fn swap_pct(&self) -> f32 {
        if self.swap_total_bytes == 0 {
            return 0.0;
        }
        (self.swap_used_bytes as f64 / self.swap_total_bytes as f64 * 100.0) as f32
    }

    /// Human readable memory pressure level.
    pub fn pressure_label(&self) -> &'static str {
        match self.pressure_level {
            1 => "Normal",
            2 => "Warning",
            4 => "Critical",
            _ => "Unknown",
        }
    }
}

/// GPU statistics from IORegistry (`IOAccelerator` / `PerformanceStatistics`).
#[derive(Clone, Debug, Default)]
pub struct GpuStats {
    /// GPU model string (e.g. `Apple A18 Pro`).
    pub model: Option<String>,
    /// Number of GPU cores, when reported.
    pub core_count: Option<u32>,
    /// `Device Utilization %` (headline GPU usage).
    pub utilization_pct: f32,
    /// `Renderer Utilization %`.
    pub renderer_pct: Option<f32>,
    /// `In use system memory` in bytes.
    pub in_use_memory_bytes: Option<u64>,
    /// `Alloc system memory` in bytes.
    pub alloc_memory_bytes: Option<u64>,
}

/// Temperature statistics.
#[derive(Clone, Debug, Default)]
pub struct TempStats {
    /// Average of the valid CPU die sensors (headline temperature).
    pub cpu_avg_c: Option<f32>,
    /// Hottest valid CPU die sensor.
    pub cpu_max_c: Option<f32>,
    /// Best-effort GPU temperature, only when GPU sensors are identified.
    pub gpu_avg_c: Option<f32>,
    /// All sensors read during the last full refresh (may be empty on throttled ticks).
    pub sensors: Vec<TempSensor>,
}

/// One sampled frame of all metrics. `None` means the source is unavailable.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub cpu: Option<CpuStats>,
    pub memory: Option<MemoryStats>,
    pub gpu: Option<GpuStats>,
    pub temps: Option<TempStats>,
}
