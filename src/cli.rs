//! Command line handling for TaskView.
//!
//! The GUI is the default mode; `--dump`, `--help` and `--version` are
//! handled synchronously and return an exit code.

use std::io::Write;
use std::thread;
use std::time::Duration;

use crate::sampler::memory::format_bytes;
use crate::sampler::snapshot::{Snapshot, TempGroup};
use crate::sampler::{SampleOptions, Sampler};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns `Some(exit_code)` for handled CLI modes, or `None` when the app
/// should launch its menu bar UI (no arguments).
pub fn try_run(args: &[String]) -> Option<i32> {
    if args.is_empty() {
        return None;
    }

    match args[0].as_str() {
        "--help" | "-h" => {
            print_help();
            Some(0)
        }
        "--version" | "-V" => {
            println!("TaskView {VERSION}");
            Some(0)
        }
        "--dump" => Some(run_dump(args.get(1).map(String::as_str))),
        "--login" => Some(run_login(args.get(1).map(String::as_str))),
        other => {
            eprintln!("TaskView: unknown argument `{other}`");
            eprintln!("Try `TaskView --help` for usage.");
            Some(2)
        }
    }
}

fn print_help() {
    println!(
        "\
TaskView {VERSION} - lightweight macOS menu bar system monitor (CPU, RAM, GPU, temperature)
Author: duyvo26

USAGE:
  TaskView                       Launch the menu bar app
  TaskView --dump [SECONDS]      Print one sampled frame per second (default 1, range 1-3600)
  TaskView --login [status|on|off] Show, enable or disable launch at login (SMAppService)
  TaskView --version             Print version
  TaskView --help                Print this help
"
    );
}

/// Handles `--login [status|on|off]` by talking to `SMAppService.mainApp`.
fn run_login(action: Option<&str>) -> i32 {
    use crate::app::launch;

    match action.unwrap_or("status") {
        "status" => {
            println!("{}", launch::status_text());
            let bundled = if launch::is_bundled() { "yes" } else { "no" };
            println!("bundled_app: {bundled}");
            0
        }
        "on" => match launch::set_enabled(true) {
            Ok(()) => {
                println!("{}", launch::status_text());
                0
            }
            Err(error) => {
                eprintln!("TaskView: could not enable launch at login: {error}");
                1
            }
        },
        "off" => match launch::set_enabled(false) {
            Ok(()) => {
                println!("{}", launch::status_text());
                0
            }
            Err(error) => {
                eprintln!("TaskView: could not disable launch at login: {error}");
                1
            }
        },
        _ => {
            eprintln!("TaskView: --login expects status, on or off");
            2
        }
    }
}

fn run_dump(seconds_arg: Option<&str>) -> i32 {
    let seconds = match seconds_arg {
        None => 1_u64,
        Some(text) => match text.parse::<u64>() {
            Ok(0) | Err(_) => {
                eprintln!("TaskView: --dump expects a whole number of seconds between 1 and 3600");
                return 2;
            }
            Ok(value) => value,
        },
    };
    if seconds > 3600 {
        eprintln!("TaskView: --dump seconds must be at most 3600");
        return 2;
    }

    let options = SampleOptions {
        interval_ms: 1000,
        temp_interval_ms: 0,
        full_temps: true,
    };
    let mut sampler = Sampler::new();

    for frame in 1..=seconds {
        let snapshot = sampler.sample(&options);
        println!("{}", format_frame(frame, &snapshot));
        let _ = std::io::stdout().flush();
        if frame < seconds {
            thread::sleep(Duration::from_millis(1000));
        }
    }
    0
}

/// Renders one snapshot as readable text for `--dump`.
pub fn format_frame(frame: u64, snapshot: &Snapshot) -> String {
    let mut out = String::new();
    out.push_str(&format!("[frame {frame}]\n"));

    match &snapshot.cpu {
        Some(cpu) => {
            let cores: Vec<String> = cpu
                .per_core_pct
                .iter()
                .map(|pct| format!("{pct:.1}"))
                .collect();
            out.push_str(&format!(
                "  CPU: {:.1}%  cores({}): {}  p_cores: {}\n",
                cpu.total_pct,
                cpu.core_count(),
                cores.join(" "),
                cpu.p_cores
            ));
        }
        None => out.push_str("  CPU: n/a\n"),
    }

    match &snapshot.memory {
        Some(mem) => {
            out.push_str(&format!(
                "  RAM: {} / {} ({:.1}%)  app {}  wired {}  compressed {}  cached {}  swap {} / {} ({:.1}%)  pressure {}\n",
                format_bytes(mem.used_bytes),
                format_bytes(mem.total_bytes),
                mem.used_pct(),
                format_bytes(mem.app_bytes),
                format_bytes(mem.wired_bytes),
                format_bytes(mem.compressed_bytes),
                format_bytes(mem.cached_bytes),
                format_bytes(mem.swap_used_bytes),
                format_bytes(mem.swap_total_bytes),
                mem.swap_pct(),
                mem.pressure_label(),
            ));
        }
        None => out.push_str("  RAM: n/a\n"),
    }

    match &snapshot.gpu {
        Some(gpu) => {
            let renderer = gpu
                .renderer_pct
                .map(|v| format!("{v:.0}%"))
                .unwrap_or_else(|| "n/a".to_string());
            let in_use = gpu
                .in_use_memory_bytes
                .map(format_bytes)
                .unwrap_or_else(|| "n/a".to_string());
            let alloc = gpu
                .alloc_memory_bytes
                .map(format_bytes)
                .unwrap_or_else(|| "n/a".to_string());
            let model = gpu.model.clone().unwrap_or_else(|| "unknown".to_string());
            let cores = gpu
                .core_count
                .map(|c| format!("{c} cores"))
                .unwrap_or_else(|| "n/a".to_string());
            out.push_str(&format!(
                "  GPU: {:.0}%  renderer {}  in use {}  alloc {}  {} ({})\n",
                gpu.utilization_pct, renderer, in_use, alloc, model, cores
            ));
        }
        None => out.push_str("  GPU: n/a\n"),
    }

    match &snapshot.temps {
        Some(temps) => {
            let avg = temps
                .cpu_avg_c
                .map(|v| format!("{v:.1} C"))
                .unwrap_or_else(|| "n/a".to_string());
            let max = temps
                .cpu_max_c
                .map(|v| format!("{v:.1} C"))
                .unwrap_or_else(|| "n/a".to_string());
            let gpu = temps
                .gpu_avg_c
                .map(|v| format!("{v:.1} C"))
                .unwrap_or_else(|| "n/a".to_string());
            out.push_str(&format!(
                "  TEMP: CPU avg {avg}  max {max}  GPU avg {gpu}  ({} sensors)\n",
                temps.sensors.len()
            ));
            for sensor in &temps.sensors {
                let value = sensor
                    .celsius
                    .map(|v| format!("{v:.2} C"))
                    .unwrap_or_else(|| "n/a".to_string());
                let group = match sensor.group {
                    TempGroup::CpuDie => "CpuDie",
                    TempGroup::Gpu => "Gpu",
                    TempGroup::Other => "Other",
                };
                out.push_str(&format!(
                    "    {:<24} {:>10}  [{}]\n",
                    sensor.name, value, group
                ));
            }
        }
        None => out.push_str("  TEMP: n/a\n"),
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_argument_returns_error_code() {
        let args = vec!["--nope".to_string()];
        assert_eq!(try_run(&args), Some(2));
    }

    #[test]
    fn version_flag_is_handled() {
        let args = vec!["--version".to_string()];
        assert_eq!(try_run(&args), Some(0));
    }

    #[test]
    fn empty_args_mean_launch_ui() {
        assert_eq!(try_run(&[]), None);
    }
}
