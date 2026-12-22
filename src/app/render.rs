//! Pure formatting and threshold logic shared by the status bar, popover and
//! settings window (no AppKit dependencies, unit-testable).

use crate::sampler::memory::format_bytes;
use crate::sampler::snapshot::{GpuStats, MemoryStats, Snapshot, TempGroup, TempStats};
use crate::settings::{DisplayStyle, Settings};

/// The four metrics TaskView can display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    Cpu,
    Ram,
    Gpu,
    Temp,
}

impl Metric {
    pub const ALL: [Metric; 4] = [Metric::Cpu, Metric::Ram, Metric::Gpu, Metric::Temp];

    /// Label used on the menu bar in "Full" style.
    pub fn full_label(self) -> &'static str {
        match self {
            Metric::Cpu => "CPU",
            Metric::Ram => "RAM",
            Metric::Gpu => "GPU",
            Metric::Temp => "Temp",
        }
    }

    /// Label used in the settings window.
    pub fn title(self) -> &'static str {
        match self {
            Metric::Cpu => "CPU",
            Metric::Ram => "RAM",
            Metric::Gpu => "GPU",
            Metric::Temp => "Nhiệt độ",
        }
    }

    /// Human readable description shown under the settings label.
    pub fn subtitle(self) -> &'static str {
        match self {
            Metric::Cpu => "Mức sử dụng CPU và từng core",
            Metric::Ram => "Bộ nhớ, swap và áp lực bộ nhớ",
            Metric::Gpu => "Mức sử dụng GPU và bộ nhớ GPU",
            Metric::Temp => "Nhiệt độ CPU die và các cảm biến",
        }
    }

    /// Whether the metric is enabled in settings.
    pub fn enabled(self, settings: &Settings) -> bool {
        match self {
            Metric::Cpu => settings.show_cpu,
            Metric::Ram => settings.show_ram,
            Metric::Gpu => settings.show_gpu,
            Metric::Temp => settings.show_temp,
        }
    }

    /// Updates the matching visibility flag.
    pub fn set_enabled(self, settings: &mut Settings, enabled: bool) {
        match self {
            Metric::Cpu => settings.show_cpu = enabled,
            Metric::Ram => settings.show_ram = enabled,
            Metric::Gpu => settings.show_gpu = enabled,
            Metric::Temp => settings.show_temp = enabled,
        }
    }
}

/// Threshold colour level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Normal,
    Warn,
    Crit,
}

/// One rendered status-bar metric.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusSegment {
    pub metric: Metric,
    /// Text after the icon, e.g. `CPU 12%` or `68°C`.
    pub text: String,
    pub tier: Tier,
}

/// Result of formatting a snapshot for the menu bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusModel {
    pub segments: Vec<StatusSegment>,
    /// Stable change-detection key; the title is only rebuilt when it changes.
    pub key: String,
}

/// Colour tier for a percentage metric.
pub fn tier_percent(pct: f32, settings: &Settings) -> Tier {
    if !settings.colorize {
        return Tier::Normal;
    }
    if pct >= settings.crit_pct {
        Tier::Crit
    } else if pct >= settings.warn_pct {
        Tier::Warn
    } else {
        Tier::Normal
    }
}

/// Colour tier for a temperature reading.
pub fn tier_temperature(celsius: f32, settings: &Settings) -> Tier {
    if !settings.colorize {
        return Tier::Normal;
    }
    if celsius >= settings.crit_temp_c {
        Tier::Crit
    } else if celsius >= settings.warn_temp_c {
        Tier::Warn
    } else {
        Tier::Normal
    }
}

/// Colour tier for memory, raised by the kernel memory pressure level.
pub fn tier_memory(mem: &MemoryStats, settings: &Settings) -> Tier {
    let by_usage = tier_percent(mem.used_pct(), settings);
    if !settings.colorize {
        return Tier::Normal;
    }
    let by_pressure = match mem.pressure_level {
        4 => Tier::Crit,
        2 => Tier::Warn,
        _ => Tier::Normal,
    };
    by_usage.max(by_pressure)
}

/// Builds the status bar model for the enabled metrics.
pub fn build_status(snapshot: &Snapshot, settings: &Settings) -> StatusModel {
    let mut segments = Vec::with_capacity(4);

    for metric in Metric::ALL {
        if !metric.enabled(settings) {
            continue;
        }

        let (label, value, tier) = match metric {
            Metric::Cpu => match &snapshot.cpu {
                Some(cpu) => (
                    Some("CPU"),
                    format!("{:.0}%", cpu.total_pct),
                    tier_percent(cpu.total_pct, settings),
                ),
                None => (Some("CPU"), "--".to_string(), Tier::Normal),
            },
            Metric::Ram => match &snapshot.memory {
                Some(mem) => (
                    Some("RAM"),
                    format!("{:.0}%", mem.used_pct()),
                    tier_memory(mem, settings),
                ),
                None => (Some("RAM"), "--".to_string(), Tier::Normal),
            },
            Metric::Gpu => match &snapshot.gpu {
                Some(gpu) => (
                    Some("GPU"),
                    format!("{:.0}%", gpu.utilization_pct),
                    tier_percent(gpu.utilization_pct, settings),
                ),
                None => (Some("GPU"), "--".to_string(), Tier::Normal),
            },
            Metric::Temp => match snapshot.temps.as_ref().and_then(|t| t.cpu_avg_c) {
                Some(avg) => (None, format!("{avg:.0}°C"), tier_temperature(avg, settings)),
                None => (None, "--".to_string(), Tier::Normal),
            },
        };

        let text = match (settings.style, label) {
            (DisplayStyle::Full, Some(label)) => format!("{label} {value}"),
            _ => value,
        };

        segments.push(StatusSegment { metric, text, tier });
    }

    let mut key = String::new();
    for segment in &segments {
        key.push_str(match segment.metric {
            Metric::Cpu => "C",
            Metric::Ram => "R",
            Metric::Gpu => "G",
            Metric::Temp => "T",
        });
        key.push(':');
        key.push_str(&segment.text);
        key.push(':');
        key.push(match segment.tier {
            Tier::Normal => 'n',
            Tier::Warn => 'w',
            Tier::Crit => 'c',
        });
        key.push('|');
    }

    StatusModel { segments, key }
}

/// Formats the CPU sub-line for the popover.
pub fn cpu_subline(snapshot: &Snapshot) -> String {
    match &snapshot.cpu {
        Some(cpu) => match (cpu.p_core_avg(), cpu.e_core_avg()) {
            (Some(p), Some(e)) => format!(
                "P-cores {p:.0}% · E-cores {e:.0}% · {} cores",
                cpu.core_count()
            ),
            _ => format!("{} cores", cpu.core_count()),
        },
        None => "CPU không khả dụng".to_string(),
    }
}

/// Formats the big CPU value for the popover.
pub fn cpu_value(snapshot: &Snapshot) -> String {
    snapshot
        .cpu
        .as_ref()
        .map_or_else(|| "--".to_string(), |c| format!("{:.0}%", c.total_pct))
}

/// Formats the big RAM value for the popover.
pub fn ram_value(snapshot: &Snapshot) -> String {
    snapshot
        .memory
        .as_ref()
        .map_or_else(|| "--".to_string(), |m| format!("{:.0}%", m.used_pct()))
}

pub fn ram_usage_line(mem: &MemoryStats) -> String {
    format!(
        "Đã dùng {} / {} ({:.0}%)",
        format_bytes(mem.used_bytes),
        format_bytes(mem.total_bytes),
        mem.used_pct()
    )
}

pub fn ram_breakdown_line(mem: &MemoryStats) -> String {
    format!(
        "App {} · Wired {} · Comp {} · Cache {}",
        format_bytes(mem.app_bytes),
        format_bytes(mem.wired_bytes),
        format_bytes(mem.compressed_bytes),
        format_bytes(mem.cached_bytes)
    )
}

pub fn ram_swap_line(mem: &MemoryStats) -> String {
    format!(
        "Swap {} / {} ({:.0}%) · Áp lực: {}",
        format_bytes(mem.swap_used_bytes),
        format_bytes(mem.swap_total_bytes),
        mem.swap_pct(),
        mem.pressure_label()
    )
}

pub fn gpu_value(snapshot: &Snapshot) -> String {
    snapshot.gpu.as_ref().map_or_else(
        || "--".to_string(),
        |g| format!("{:.0}%", g.utilization_pct),
    )
}

pub fn gpu_detail_line(gpu: &GpuStats) -> String {
    let renderer = gpu
        .renderer_pct
        .map_or_else(|| "n/a".to_string(), |v| format!("{v:.0}%"));
    let memory = match (gpu.in_use_memory_bytes, gpu.alloc_memory_bytes) {
        (Some(used), Some(alloc)) => format!("{} / {}", format_bytes(used), format_bytes(alloc)),
        (Some(used), None) => format_bytes(used),
        _ => "n/a".to_string(),
    };
    format!("Renderer {renderer} · Bộ nhớ GPU {memory}")
}

pub fn gpu_device_line(gpu: &GpuStats) -> String {
    let model = gpu
        .model
        .clone()
        .unwrap_or_else(|| "GPU không xác định".to_string());
    match gpu.core_count {
        Some(cores) => format!("{model} · {cores} cores"),
        None => model,
    }
}

pub fn temp_value(snapshot: &Snapshot) -> String {
    snapshot
        .temps
        .as_ref()
        .and_then(|t| t.cpu_avg_c)
        .map_or_else(|| "--".to_string(), |v| format!("{v:.0}°C"))
}

pub fn temp_subline(temps: &TempStats) -> String {
    let max = temps
        .cpu_max_c
        .map_or_else(|| "n/a".to_string(), |v| format!("{v:.1}°C"));
    let die = temps
        .sensors
        .iter()
        .filter(|s| s.group == TempGroup::CpuDie)
        .count();
    format!(
        "Max {max} · {die} cảm biến CPU die · {} tổng",
        temps.sensors.len()
    )
}

/// Builds a compact, pre-wrapped sensor report grouped as CPU die, GPU (best
/// effort) and other sensors. Lines are hard-wrapped to `max_chars` characters
/// so the popover label keeps a fixed height without soft wrapping.
pub fn sensor_report(temps: &TempStats, max_chars: usize) -> String {
    if temps.sensors.is_empty() {
        return "Không đọc được cảm biến nhiệt độ".to_string();
    }

    let groups: [(TempGroup, &str); 3] = [
        (TempGroup::CpuDie, "CPU die"),
        (TempGroup::Gpu, "GPU (ước lượng)"),
        (TempGroup::Other, "Khác"),
    ];
    let mut lines: Vec<String> = Vec::new();

    for (group, title) in groups {
        let entries: Vec<String> = temps
            .sensors
            .iter()
            .filter(|s| s.group == group)
            .map(|s| match s.celsius {
                Some(value) => format!("{} {:.1}°", s.name, value),
                None => format!("{} n/a", s.name),
            })
            .collect();
        if entries.is_empty() {
            continue;
        }

        let mut current = format!("{title}: ");
        let mut has_entry = false;
        for entry in entries {
            let separator = if has_entry { " · " } else { "" };
            let projected = current.chars().count() + separator.len() + entry.chars().count();
            if has_entry && projected > max_chars {
                lines.push(current);
                current = format!("  {entry}");
            } else {
                current.push_str(separator);
                current.push_str(&entry);
            }
            has_entry = true;
        }
        lines.push(current);
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::snapshot::{CpuStats, TempSensor};
    use crate::settings::Settings;

    fn sample_snapshot() -> Snapshot {
        Snapshot {
            cpu: Some(CpuStats {
                total_pct: 42.4,
                per_core_pct: vec![30.0, 50.0, 40.0, 44.0, 45.0, 45.0],
                p_cores: 2,
            }),
            memory: Some(MemoryStats {
                total_bytes: 8 * 1024 * 1024 * 1024,
                used_bytes: 6_442_450_944,
                app_bytes: 2_000_000_000,
                wired_bytes: 2_200_000_000,
                compressed_bytes: 2_242_450_944,
                cached_bytes: 1_073_741_824,
                swap_total_bytes: 14 * 1024 * 1024 * 1024,
                swap_used_bytes: 12 * 1024 * 1024 * 1024,
                pressure_level: 1,
            }),
            gpu: Some(GpuStats {
                model: Some("Apple A18 Pro".to_string()),
                core_count: Some(5),
                utilization_pct: 25.0,
                renderer_pct: Some(24.0),
                in_use_memory_bytes: Some(288_000_000),
                alloc_memory_bytes: Some(2_600_000_000),
            }),
            temps: Some(TempStats {
                cpu_avg_c: Some(65.4),
                cpu_max_c: Some(69.0),
                gpu_avg_c: Some(37.0),
                sensors: vec![
                    TempSensor {
                        name: "PMU tdie1".into(),
                        celsius: Some(65.4),
                        group: TempGroup::CpuDie,
                    },
                    TempSensor {
                        name: "PMU2 TR1e".into(),
                        celsius: Some(37.0),
                        group: TempGroup::Gpu,
                    },
                    TempSensor {
                        name: "PMU tcal".into(),
                        celsius: Some(51.8),
                        group: TempGroup::Other,
                    },
                ],
            }),
        }
    }

    #[test]
    fn full_style_includes_labels_and_values() {
        let snapshot = sample_snapshot();
        let settings = Settings::default();
        let model = build_status(&snapshot, &settings);
        let texts: Vec<&str> = model.segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["CPU 42%", "RAM 75%", "GPU 25%", "65°C"]);
        let tier = |metric: Metric| {
            model
                .segments
                .iter()
                .find(|s| s.metric == metric)
                .unwrap()
                .tier
        };
        // RAM at 75 % crosses the default 70 % warning threshold; the others stay normal.
        assert_eq!(tier(Metric::Ram), Tier::Warn);
        assert_eq!(tier(Metric::Cpu), Tier::Normal);
        assert_eq!(tier(Metric::Gpu), Tier::Normal);
        assert_eq!(tier(Metric::Temp), Tier::Normal);
    }

    #[test]
    fn compact_style_has_values_only() {
        let snapshot = sample_snapshot();
        let settings = Settings {
            style: DisplayStyle::Compact,
            ..Default::default()
        };
        let model = build_status(&snapshot, &settings);
        let texts: Vec<&str> = model.segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["42%", "75%", "25%", "65°C"]);
    }

    #[test]
    fn disabled_metrics_are_hidden_and_key_tracks_changes() {
        let snapshot = sample_snapshot();
        let settings = Settings {
            show_gpu: false,
            show_temp: false,
            ..Default::default()
        };
        let model = build_status(&snapshot, &settings);
        assert_eq!(model.segments.len(), 2);
        assert!(
            model
                .segments
                .iter()
                .all(|s| s.metric == Metric::Cpu || s.metric == Metric::Ram)
        );

        let other = build_status(&snapshot, &Settings::default());
        assert_ne!(model.key, other.key);
    }

    #[test]
    fn thresholds_colour_segments() {
        let mut snapshot = sample_snapshot();
        let settings = Settings::default();
        snapshot.cpu.as_mut().unwrap().total_pct = 71.0;
        snapshot.gpu.as_mut().unwrap().utilization_pct = 90.0;
        snapshot.temps.as_mut().unwrap().cpu_avg_c = Some(96.0);
        let model = build_status(&snapshot, &settings);
        let tier = |metric: Metric| {
            model
                .segments
                .iter()
                .find(|s| s.metric == metric)
                .unwrap()
                .tier
        };
        assert_eq!(tier(Metric::Cpu), Tier::Warn);
        assert_eq!(tier(Metric::Gpu), Tier::Crit);
        assert_eq!(tier(Metric::Temp), Tier::Crit);
    }

    #[test]
    fn colour_can_be_disabled() {
        let mut snapshot = sample_snapshot();
        let settings = Settings {
            colorize: false,
            ..Default::default()
        };
        snapshot.cpu.as_mut().unwrap().total_pct = 99.0;
        snapshot.memory.as_mut().unwrap().pressure_level = 4;
        let model = build_status(&snapshot, &settings);
        assert!(model.segments.iter().all(|s| s.tier == Tier::Normal));
    }

    #[test]
    fn memory_pressure_raises_tier() {
        let mut mem = sample_snapshot().memory.unwrap();
        let settings = Settings::default();
        mem.used_bytes = 4 * 1024 * 1024 * 1024; // 50 %, below the warning threshold
        assert_eq!(tier_memory(&mem, &settings), Tier::Normal);
        mem.pressure_level = 2;
        assert_eq!(tier_memory(&mem, &settings), Tier::Warn);
        mem.pressure_level = 4;
        assert_eq!(tier_memory(&mem, &settings), Tier::Crit);
    }

    #[test]
    fn missing_sources_render_placeholder() {
        let snapshot = Snapshot::default();
        let model = build_status(&snapshot, &Settings::default());
        assert_eq!(model.segments.len(), 4);
        assert!(model.segments.iter().all(|s| s.text.contains("--")));
        assert_eq!(cpu_value(&snapshot), "--");
        assert_eq!(temp_value(&snapshot), "--");
    }

    #[test]
    fn sensor_report_wraps_and_groups() {
        let temps = sample_snapshot().temps.unwrap();
        let report = sensor_report(&temps, 30);
        assert!(report.starts_with("CPU die: PMU tdie1 65.4°"));
        assert!(report.contains("GPU (ước lượng): PMU2 TR1e 37.0°"));
        assert!(report.contains("Khác: PMU tcal 51.8°"));
        assert!(report.lines().all(|line| line.chars().count() <= 36));
    }

    #[test]
    fn ram_lines_use_binary_units() {
        let mem = sample_snapshot().memory.unwrap();
        assert!(ram_usage_line(&mem).contains("GB"));
        assert!(ram_usage_line(&mem).contains("(75%)"));
        assert!(ram_breakdown_line(&mem).contains("App "));
        assert!(ram_swap_line(&mem).contains("Áp lực: Normal"));
    }
}
