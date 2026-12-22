//! Mach-level system calls for CPU and memory statistics.
//!
//! All FFI calls are isolated in small helpers and degrade to `None`/empty
//! results when the kernel refuses a request. No function here panics.

use std::ffi::{c_char, c_int, c_void};
use std::mem::size_of;
use std::ptr;

use libc::{
    CPU_STATE_IDLE, CPU_STATE_NICE, CPU_STATE_SYSTEM, CPU_STATE_USER, CTL_VM, HOST_VM_INFO64,
    HOST_VM_INFO64_COUNT, PROCESSOR_CPU_LOAD_INFO, VM_SWAPUSAGE, host_t, mach_msg_type_number_t,
    natural_t, vm_address_t, vm_size_t, xsw_usage,
};
use mach2::vm_statistics::vm_statistics64;

use crate::sampler::snapshot::MemoryStats;

unsafe extern "C" {
    /// Returns the VM page size of the host (16 KiB on Apple Silicon).
    fn host_page_size(host: host_t, out_page_size: *mut vm_size_t) -> libc::kern_return_t;
}

/// Raw tick counters of one logical core.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuTicks {
    pub user: u32,
    pub system: u32,
    pub idle: u32,
    pub nice: u32,
}

impl CpuTicks {
    /// Sum of the four counters with wrapping arithmetic (ticks are `u32`).
    pub fn total(&self) -> u64 {
        self.user as u64 + self.system as u64 + self.idle as u64 + self.nice as u64
    }
}

/// Raw memory statistics from `host_statistics64` plus sysctl extras.
#[derive(Clone, Debug, Default)]
pub struct MemoryRaw {
    pub page_size: u64,
    pub total_bytes: u64,
    pub active_count: u64,
    pub inactive_count: u64,
    pub speculative_count: u64,
    pub wire_count: u64,
    pub compressor_page_count: u64,
    pub purgeable_count: u64,
    pub external_page_count: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub pressure_level: u32,
}

/// Reads CPU tick counters for every logical core.
///
/// Returns an empty vector when the kernel call fails. The buffer allocated by
/// `host_processor_info` is always released with `vm_deallocate`.
pub fn read_cpu_ticks() -> Vec<CpuTicks> {
    // SAFETY: all pointers refer to local variables; the returned array is
    // copied immediately and then deallocated with its reported size.
    unsafe {
        let host = mach2::mach_init::mach_host_self() as host_t;
        let mut cpu_count: natural_t = 0;
        let mut info_ptr: *mut libc::integer_t = ptr::null_mut();
        let mut info_count: mach_msg_type_number_t = 0;

        let rc = libc::host_processor_info(
            host,
            PROCESSOR_CPU_LOAD_INFO,
            &mut cpu_count,
            &mut info_ptr,
            &mut info_count,
        );
        if rc != 0 || info_ptr.is_null() || cpu_count == 0 {
            return Vec::new();
        }

        let cores = cpu_count as usize;
        let expected = cores * CPU_STATE_MAX_USIZE;
        let result = if (info_count as usize) >= expected {
            // SAFETY: info_count elements were written by the kernel and the
            // array is at least `expected` integers long.
            let slice = std::slice::from_raw_parts(info_ptr as *const i32, expected);
            let mut ticks = Vec::with_capacity(cores);
            for core in 0..cores {
                let base = core * CPU_STATE_MAX_USIZE;
                ticks.push(CpuTicks {
                    user: slice[base + CPU_STATE_USER_USIZE] as u32,
                    system: slice[base + CPU_STATE_SYSTEM_USIZE] as u32,
                    idle: slice[base + CPU_STATE_IDLE_USIZE] as u32,
                    nice: slice[base + CPU_STATE_NICE_USIZE] as u32,
                });
            }
            ticks
        } else {
            Vec::new()
        };

        // Free the kernel-allocated processor info array.
        let _ = libc::vm_deallocate(
            mach2::traps::mach_task_self(),
            info_ptr as vm_address_t,
            info_count as usize * size_of::<i32>() as vm_size_t,
        );

        result
    }
}

const CPU_STATE_USER_USIZE: usize = CPU_STATE_USER as usize;
const CPU_STATE_SYSTEM_USIZE: usize = CPU_STATE_SYSTEM as usize;
const CPU_STATE_IDLE_USIZE: usize = CPU_STATE_IDLE as usize;
const CPU_STATE_NICE_USIZE: usize = CPU_STATE_NICE as usize;
const CPU_STATE_MAX_USIZE: usize = 4;

/// Reads `(physical, logical)` core counts: P-cores (`perflevel0`) and E-cores (`perflevel1`).
///
/// Returns `(0, 0)` when the sysctls are missing. On Intel Macs both levels are
/// absent, in which case callers should treat the split as unknown.
pub fn read_core_counts() -> (usize, usize) {
    let p = read_sysctl_u32("hw.perflevel0.logicalcpu").unwrap_or(0) as usize;
    let e = read_sysctl_u32("hw.perflevel1.logicalcpu").unwrap_or(0) as usize;
    (p, e)
}

/// Reads the VM page size via `host_page_size`.
pub fn page_size() -> Option<u64> {
    // SAFETY: out pointer refers to a local variable.
    unsafe {
        let mut size: vm_size_t = 0;
        let rc = host_page_size(mach2::mach_init::mach_host_self() as host_t, &mut size);
        if rc == 0 && size > 0 {
            Some(size as u64)
        } else {
            None
        }
    }
}

/// Reads memory statistics from Mach and sysctl sources.
pub fn read_memory_raw() -> Option<MemoryRaw> {
    let page_size = page_size()?;

    // SAFETY: stats is zero-initialised, the count matches vm_statistics64 and
    // the kernel only writes within the provided buffer.
    unsafe {
        let mut stats: vm_statistics64 = std::mem::zeroed();
        let mut count: mach_msg_type_number_t = HOST_VM_INFO64_COUNT;
        let rc = libc::host_statistics64(
            mach2::mach_init::mach_host_self() as host_t,
            HOST_VM_INFO64 as c_int,
            &mut stats as *mut vm_statistics64 as *mut libc::integer_t,
            &mut count,
        );
        if rc != 0 {
            return None;
        }

        let total_bytes = read_sysctl_u64("hw.memsize")?;
        let (swap_total_bytes, swap_used_bytes) = read_swap_usage();
        let pressure_level = read_memory_pressure();

        Some(MemoryRaw {
            page_size,
            total_bytes,
            active_count: stats.active_count as u64,
            inactive_count: stats.inactive_count as u64,
            speculative_count: stats.speculative_count as u64,
            wire_count: stats.wire_count as u64,
            compressor_page_count: stats.compressor_page_count as u64,
            purgeable_count: stats.purgeable_count as u64,
            external_page_count: stats.external_page_count as u64,
            swap_total_bytes,
            swap_used_bytes,
            pressure_level,
        })
    }
}

/// Converts raw page counts into byte values using the Activity Monitor formulas:
///
/// - `used = active + inactive + speculative + wired + compressor - purgeable - external`
/// - `app  = used - wired - compressed`
/// - `cached = external + purgeable`
///
/// Verified on macOS 26: the result matches the `PhysMem` figure printed by `top`.
pub fn calculate_memory_stats(raw: &MemoryRaw) -> MemoryStats {
    let page = raw.page_size;
    let used_pages = raw
        .active_count
        .saturating_add(raw.inactive_count)
        .saturating_add(raw.speculative_count)
        .saturating_add(raw.wire_count)
        .saturating_add(raw.compressor_page_count)
        .saturating_sub(raw.purgeable_count)
        .saturating_sub(raw.external_page_count);

    let used_bytes = used_pages.saturating_mul(page);
    let wired_bytes = raw.wire_count.saturating_mul(page);
    let compressed_bytes = raw.compressor_page_count.saturating_mul(page);
    let app_bytes = used_bytes
        .saturating_sub(wired_bytes)
        .saturating_sub(compressed_bytes);
    let cached_bytes = raw
        .external_page_count
        .saturating_add(raw.purgeable_count)
        .saturating_mul(page);

    MemoryStats {
        total_bytes: raw.total_bytes,
        used_bytes,
        app_bytes,
        wired_bytes,
        compressed_bytes,
        cached_bytes,
        swap_total_bytes: raw.swap_total_bytes,
        swap_used_bytes: raw.swap_used_bytes,
        pressure_level: raw.pressure_level,
    }
}

/// Reads total and used swap bytes via `sysctl(vm.swapusage)`.
fn read_swap_usage() -> (u64, u64) {
    // SAFETY: xsw and len are valid local buffers; name has two valid MIB entries.
    unsafe {
        let mut xsw: xsw_usage = std::mem::zeroed();
        let mut len = size_of::<xsw_usage>() as libc::size_t;
        let mut mib = [CTL_VM, VM_SWAPUSAGE];
        let rc = libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as libc::c_uint,
            &mut xsw as *mut xsw_usage as *mut c_void,
            &mut len,
            ptr::null_mut(),
            0,
        );
        if rc == 0 {
            (xsw.xsu_total as u64, xsw.xsu_used as u64)
        } else {
            (0, 0)
        }
    }
}

/// Reads `kern.memorystatus_vm_pressure_level`: 1 normal, 2 warning, 4 critical, 0 unknown.
fn read_memory_pressure() -> u32 {
    match read_sysctl_i32("kern.memorystatus_vm_pressure_level") {
        Some(v) if v > 0 => v as u32,
        _ => 0,
    }
}

fn read_sysctl_u32(name: &str) -> Option<u32> {
    let cstr = std::ffi::CString::new(name).ok()?;
    let mut value: u32 = 0;
    let mut len = size_of::<u32>() as libc::size_t;
    // SAFETY: cstr is NUL terminated, value/len point to locals of matching size.
    let rc = unsafe {
        libc::sysctlbyname(
            cstr.as_ptr(),
            &mut value as *mut u32 as *mut c_void,
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    (rc == 0).then_some(value)
}

fn read_sysctl_u64(name: &str) -> Option<u64> {
    let cstr = std::ffi::CString::new(name).ok()?;
    let mut value: u64 = 0;
    let mut len = size_of::<u64>() as libc::size_t;
    // SAFETY: cstr is NUL terminated, value/len point to locals of matching size.
    let rc = unsafe {
        libc::sysctlbyname(
            cstr.as_ptr(),
            &mut value as *mut u64 as *mut c_void,
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    (rc == 0).then_some(value)
}

fn read_sysctl_i32(name: &str) -> Option<i32> {
    let cstr = std::ffi::CString::new(name).ok()?;
    let mut value: i32 = 0;
    let mut len = size_of::<i32>() as libc::size_t;
    // SAFETY: cstr is NUL terminated, value/len point to locals of matching size.
    let rc = unsafe {
        libc::sysctlbyname(
            cstr.as_ptr(),
            &mut value as *mut i32 as *mut c_void,
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    (rc == 0).then_some(value)
}

/// Formats an error code for diagnostics (unused in hot paths).
#[allow(dead_code)]
pub fn errno_text(code: i32) -> String {
    // SAFETY: strerror returns a pointer to a static NUL-terminated string.
    unsafe {
        std::ffi::CStr::from_ptr(libc::strerror(code) as *const c_char)
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_tick_delta_handles_wraparound() {
        let prev = CpuTicks {
            user: u32::MAX - 10,
            system: 0,
            idle: 0,
            nice: 0,
        };
        let cur = CpuTicks {
            user: 10,
            system: 0,
            idle: 0,
            nice: 0,
        };
        let delta_user = cur.user.wrapping_sub(prev.user);
        assert_eq!(delta_user, 21);
        assert_eq!(cur.total(), 10);
        assert_eq!(prev.total(), (u32::MAX - 10) as u64);
    }

    #[test]
    fn memory_formula_matches_expected_values() {
        let raw = MemoryRaw {
            page_size: 16_384,
            total_bytes: 8_589_934_592,
            active_count: 74_344,
            inactive_count: 72_227,
            speculative_count: 1_549,
            wire_count: 144_546,
            compressor_page_count: 197_596,
            purgeable_count: 4,
            external_page_count: 50_264,
            swap_total_bytes: 15_032_385_536,
            swap_used_bytes: 13_371_965_440,
            pressure_level: 2,
        };
        let stats = calculate_memory_stats(&raw);
        let expected_pages: u64 = 74_344 + 72_227 + 1_549 + 144_546 + 197_596 - 4 - 50_264;
        assert_eq!(stats.used_bytes, expected_pages * 16_384);
        assert_eq!(stats.wired_bytes, 144_546 * 16_384);
        assert_eq!(stats.compressed_bytes, 197_596 * 16_384);
        assert_eq!(
            stats.app_bytes,
            stats.used_bytes - stats.wired_bytes - stats.compressed_bytes
        );
        assert_eq!(stats.cached_bytes, (50_264 + 4) * 16_384);
        assert_eq!(stats.pressure_label(), "Warning");
        assert!(stats.used_pct() > 80.0 && stats.used_pct() <= 100.0);
        assert!(stats.swap_pct() > 80.0 && stats.swap_pct() <= 100.0);
    }
}
