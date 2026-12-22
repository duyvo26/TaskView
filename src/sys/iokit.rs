//! GPU statistics read from the IORegistry `IOAccelerator` service.
//!
//! On Apple Silicon the accelerator node (e.g. `AGXAcceleratorG17P`) exposes a
//! `PerformanceStatistics` dictionary refreshed by the driver. Reading it does
//! not require root privileges.

use std::ffi::{c_char, c_int, c_void};

use crate::sampler::snapshot::GpuStats;
use crate::sys::cf::{
    self, CF_ALLOCATOR_DEFAULT, CFDictionaryGetTypeID, CFTypeRef, CfOwned, cfnumber_to_f64,
    cfstring, cfstring_to_string,
};

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    /// Returns a matching dictionary for `name` (consumed by `IOServiceGetMatchingService`).
    fn IOServiceMatching(name: *const c_char) -> *const c_void;
    /// Looks up the first service matching the dictionary; consumes the dictionary.
    fn IOServiceGetMatchingService(main_port: u32, matching: *const c_void) -> u32;
    /// Releases an IOKit object (service, iterator, ...).
    fn IOObjectRelease(object: u32) -> c_int;
    /// Reads a property from a registry entry. Follows the Create rule.
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: *const c_void,
        allocator: *const c_void,
        options: u32,
    ) -> CFTypeRef;
}

const K_IO_MAIN_PORT_DEFAULT: u32 = 0;

// Property keys (kept as CFStrings for the lifetime of the source).
const KEY_PERFORMANCE_STATISTICS: &str = "PerformanceStatistics";
const KEY_DEVICE_UTILIZATION: &str = "Device Utilization %";
const KEY_RENDERER_UTILIZATION: &str = "Renderer Utilization %";
const KEY_IN_USE_MEMORY: &str = "In use system memory";
const KEY_ALLOC_MEMORY: &str = "Alloc system memory";
const KEY_MODEL: &str = "model";
const KEY_CORE_COUNT: &str = "gpu-core-count";

/// Cached GPU reader. The accelerator service handle stays open for the whole
/// sampler lifetime so each sample only performs one property read.
pub struct GpuSource {
    service: u32,
    model: Option<String>,
    core_count: Option<u32>,
    key_stats: CfOwned,
    key_device: CfOwned,
    key_renderer: CfOwned,
    key_in_use: CfOwned,
    key_alloc: CfOwned,
}

impl GpuSource {
    /// Opens the first `IOAccelerator` service. Returns `None` when no GPU is exposed.
    pub fn new() -> Option<Self> {
        let service = open_accelerator_service()?;

        let model = read_registry_string(service, KEY_MODEL);
        let core_count = read_registry_f64(service, &cfstring(KEY_CORE_COUNT)?).map(|v| v as u32);

        Some(Self {
            service,
            model,
            core_count,
            key_stats: cfstring(KEY_PERFORMANCE_STATISTICS)?,
            key_device: cfstring(KEY_DEVICE_UTILIZATION)?,
            key_renderer: cfstring(KEY_RENDERER_UTILIZATION)?,
            key_in_use: cfstring(KEY_IN_USE_MEMORY)?,
            key_alloc: cfstring(KEY_ALLOC_MEMORY)?,
        })
    }

    /// Reads the current `PerformanceStatistics` dictionary.
    pub fn sample(&mut self) -> Option<GpuStats> {
        let Some(stats) = self.read_stats_dict() else {
            return None;
        };

        // SAFETY: all keys are valid CFStrings and the values returned by
        // CFDictionaryGetValue are borrowed CFNumbers.
        let utilization_pct = unsafe { cf::dict_get_f64(stats.as_type_ref(), self.key_device.0) }
            .map(|v| v.clamp(0.0, 100.0) as f32)
            .unwrap_or(0.0);
        let renderer_pct = unsafe { cf::dict_get_f64(stats.as_type_ref(), self.key_renderer.0) }
            .map(|v| v.clamp(0.0, 100.0) as f32);
        let in_use_memory_bytes =
            unsafe { cf::dict_get_f64(stats.as_type_ref(), self.key_in_use.0) }
                .map(|v| v.max(0.0) as u64);
        let alloc_memory_bytes = unsafe { cf::dict_get_f64(stats.as_type_ref(), self.key_alloc.0) }
            .map(|v| v.max(0.0) as u64);

        Some(GpuStats {
            model: self.model.clone(),
            core_count: self.core_count,
            utilization_pct,
            renderer_pct,
            in_use_memory_bytes,
            alloc_memory_bytes,
        })
    }

    /// Reads `PerformanceStatistics`, retrying with a fresh service lookup once
    /// if the cached registry entry went stale (e.g. after a GPU restart).
    fn read_stats_dict(&mut self) -> Option<CfOwned> {
        let mut prop = self.read_stats_property();
        if prop.is_none() {
            let fresh = open_accelerator_service()?;
            // SAFETY: `fresh` is a valid io_service_t owned by us.
            unsafe { IOObjectRelease(self.service) };
            self.service = fresh;
            prop = self.read_stats_property();
        }
        let prop = prop?;

        // Validate the type before handing it out as a dictionary.
        if !prop.is_kind(CFDictionaryGetTypeID) {
            return None;
        }
        Some(prop)
    }

    fn read_stats_property(&self) -> Option<CfOwned> {
        // SAFETY: service is a live IORegistry entry; key_stats is a valid CFString.
        let prop = unsafe {
            IORegistryEntryCreateCFProperty(self.service, self.key_stats.0, CF_ALLOCATOR_DEFAULT, 0)
        };
        // SAFETY: Create rule; the returned reference (if non-NULL) is owned.
        unsafe { CfOwned::from_owned(prop) }
    }
}

impl Drop for GpuSource {
    fn drop(&mut self) {
        if self.service != 0 {
            // SAFETY: the handle was returned by IOServiceGetMatchingService.
            unsafe { IOObjectRelease(self.service) };
            self.service = 0;
        }
    }
}

/// Finds the first `IOAccelerator` service. `IOServiceMatching` returns a
/// dictionary that is consumed by `IOServiceGetMatchingService`.
fn open_accelerator_service() -> Option<u32> {
    let name = c"IOAccelerator";
    // SAFETY: name is a valid NUL terminated C string.
    let matching = unsafe { IOServiceMatching(name.as_ptr()) };
    if matching.is_null() {
        return None;
    }
    // SAFETY: `matching` is a valid dictionary consumed by the call.
    let service = unsafe { IOServiceGetMatchingService(K_IO_MAIN_PORT_DEFAULT, matching) };
    (service != 0).then_some(service)
}

fn read_registry_string(service: u32, key: &str) -> Option<String> {
    let key_cf = cfstring(key)?;
    // SAFETY: service is a valid IORegistry entry, key_cf a CFString.
    let prop = unsafe {
        IORegistryEntryCreateCFProperty(service, key_cf.as_type_ref(), CF_ALLOCATOR_DEFAULT, 0)
    };
    // SAFETY: Create rule; value is released when the guard drops.
    let prop = unsafe { CfOwned::from_owned(prop) }?;
    if !prop.is_kind(cf::CFStringGetTypeID) {
        return None;
    }
    // SAFETY: type checked just above.
    unsafe { cfstring_to_string(prop.as_type_ref() as cf::CFStringRef) }
}

fn read_registry_f64(service: u32, key_cf: &CfOwned) -> Option<f64> {
    // SAFETY: service is a valid IORegistry entry, key_cf a CFString.
    let prop = unsafe {
        IORegistryEntryCreateCFProperty(service, key_cf.as_type_ref(), CF_ALLOCATOR_DEFAULT, 0)
    };
    let prop = unsafe { CfOwned::from_owned(prop) }?;
    // SAFETY: cfnumber_to_f64 validates the CFNumber type before reading.
    unsafe { cfnumber_to_f64(prop.as_type_ref()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_probe_is_available_on_this_machine() {
        // Hardware dependent: only assert that sampling never panics.
        if let Some(mut src) = GpuSource::new() {
            if let Some(stats) = src.sample() {
                assert!(stats.utilization_pct >= 0.0 && stats.utilization_pct <= 100.0);
            }
        }
    }
}
