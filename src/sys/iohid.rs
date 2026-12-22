//! Temperature sensors read through IOHID.
//!
//! On macOS 26 the client must be created with `IOHIDEventSystemClientCreate`
//! and explicitly matched to the Apple vendor temperature usage page
//! (`0xff00` / usage `5`). `IOHIDEventSystemClientCreateSimpleClient` returns
//! services but `CopyEvent` yields NULL on this OS, so it is not used here.
//! Reading these sensors requires no special privileges.

use std::ffi::c_void;

use crate::sampler::snapshot::{TempGroup, TempSensor, TempStats};
use crate::sys::cf::{
    self, CF_ALLOCATOR_DEFAULT, CFArrayGetCount, CFArrayGetValueAtIndex, CFArrayRef,
    CFDictionaryCreate, CFDictionaryRef, CFTypeRef, CfOwned, cfnumber_i32, cfstring,
    cfstring_to_string,
};

/// Apple vendor HID usage page / usage for temperature sensors.
const HID_PAGE_APPLE_VENDOR: i32 = 0xff00;
const HID_USAGE_APPLE_VENDOR_TEMPERATURE: i32 = 0x0005;
/// `kIOHIDEventTypeTemperature`.
const HID_EVENT_TYPE_TEMPERATURE: i64 = 15;
/// `IOHIDEventFieldBase(kIOHIDEventTypeTemperature) | 0`.
const HID_EVENT_FIELD_TEMPERATURE: i64 = HID_EVENT_TYPE_TEMPERATURE << 16;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOHIDEventSystemClientCreate(allocator: *const c_void) -> *mut c_void;
    fn IOHIDEventSystemClientSetMatching(client: *mut c_void, matching: CFDictionaryRef) -> i32;
    fn IOHIDEventSystemClientCopyServices(client: *mut c_void) -> CFArrayRef;
    fn IOHIDServiceClientCopyProperty(service: *const c_void, key: *const c_void) -> CFTypeRef;
    fn IOHIDServiceClientCopyEvent(
        service: *const c_void,
        event_type: i64,
        matching: i32,
        timestamp: i64,
    ) -> *mut c_void;
    fn IOHIDEventGetFloatValue(event: *mut c_void, field: i64) -> f64;
}

/// Returns true when a raw sensor reading is plausible for a die temperature.
pub fn is_valid_temp(value: f32) -> bool {
    value.is_finite() && value > 10.0 && value <= 120.0
}

/// Best-effort sensor grouping based on the IOHID product name.
///
/// `PMU tdie*` are the CPU / SoC die sensors and drive the headline reading.
/// Names containing `GPU` or starting with `PMU2 TR` are grouped as GPU, which
/// is a heuristic on chips without an explicitly named GPU sensor (verified on
/// the Apple A18 Pro: no GPU-named sensor is exposed).
pub fn classify_sensor(name: &str) -> TempGroup {
    if name.starts_with("PMU tdie") {
        TempGroup::CpuDie
    } else if name.contains("GPU") || name.starts_with("PMU2 TR") {
        TempGroup::Gpu
    } else {
        TempGroup::Other
    }
}

/// A live IOHID temperature sensor collection. All handles are released on drop.
pub struct HidSensors {
    client: *mut c_void,
    /// Retained array that owns the service pointers below.
    services_array: CfOwned,
    services: Vec<*const c_void>,
    names: Vec<String>,
    groups: Vec<TempGroup>,
    last_values: Vec<Option<f32>>,
}

impl HidSensors {
    /// Creates the HID client, matches the Apple temperature usage and copies
    /// the service list. Returns `None` when any step fails or no sensor exists.
    pub fn new() -> Option<Self> {
        // SAFETY: client creation with the default allocator (NULL) is valid.
        let client = unsafe { IOHIDEventSystemClientCreate(CF_ALLOCATOR_DEFAULT) };
        if client.is_null() {
            return None;
        }

        // Build the matching dictionary { PrimaryUsagePage: 0xff00, PrimaryUsage: 5 }.
        let matching_dict = match build_matching_dictionary() {
            Some(d) => d,
            None => {
                // SAFETY: client was created above and is owned.
                unsafe { cf::CFRelease(client as CFTypeRef) };
                return None;
            }
        };
        // Non-zero status is returned on this OS even though matching succeeds;
        // the followed CopyServices call is the real success check.
        let _ = unsafe { IOHIDEventSystemClientSetMatching(client, matching_dict.as_type_ref()) };

        // SAFETY: client is a valid HID event system client.
        let array = unsafe { IOHIDEventSystemClientCopyServices(client) };
        // SAFETY: Copy rule, the returned array is owned by us.
        let Some(services_array) = (unsafe { CfOwned::from_owned(array as CFTypeRef) }) else {
            // SAFETY: release the client on the failure path.
            unsafe { cf::CFRelease(client as CFTypeRef) };
            return None;
        };

        let count = unsafe { CFArrayGetCount(services_array.as_type_ref()) };
        if count <= 0 {
            unsafe { cf::CFRelease(client as CFTypeRef) };
            return None;
        }

        let Some(product_key) = cfstring("Product") else {
            unsafe { cf::CFRelease(client as CFTypeRef) };
            return None;
        };

        let mut services = Vec::with_capacity(count as usize);
        let mut names = Vec::with_capacity(count as usize);
        let mut groups = Vec::with_capacity(count as usize);

        for index in 0..count {
            // SAFETY: index is within the array bounds; the returned pointer is
            // borrowed from the retained array and stays valid for our lifetime.
            let service = unsafe { CFArrayGetValueAtIndex(services_array.as_type_ref(), index) };
            if service.is_null() {
                continue;
            }

            // SAFETY: service is a valid IOHID service; product_key is a CFString.
            let prop =
                unsafe { IOHIDServiceClientCopyProperty(service, product_key.as_type_ref()) };
            // SAFETY: Copy rule; the property is released when `prop` drops.
            let name = match unsafe { CfOwned::from_owned(prop) } {
                Some(prop) => unsafe { cfstring_to_string(prop.as_type_ref()) },
                None => None,
            }
            .unwrap_or_else(|| format!("Sensor {}", index + 1));

            let group = classify_sensor(&name);
            services.push(service);
            names.push(name);
            groups.push(group);
        }

        if services.is_empty() {
            unsafe { cf::CFRelease(client as CFTypeRef) };
            return None;
        }

        let len = services.len();
        Some(Self {
            client,
            services_array,
            services,
            names,
            groups,
            last_values: vec![None; len],
        })
    }

    /// Number of sensors found at startup.
    pub fn sensor_count(&self) -> usize {
        self.services.len()
    }

    /// Reads every sensor (about 100 ms for 29 sensors on Apple A18 Pro).
    pub fn read_all(&mut self) {
        for index in 0..self.services.len() {
            let value = read_sensor(self.services[index]);
            self.last_values[index] = value;
        }
    }

    /// Reads only CPU die and GPU-group sensors (about 17 ms for the 7 tdie
    /// sensors on Apple A18 Pro). Other sensors keep their last cached reading.
    pub fn read_headline_subset(&mut self) {
        for index in 0..self.services.len() {
            if matches!(self.groups[index], TempGroup::CpuDie | TempGroup::Gpu) {
                let value = read_sensor(self.services[index]);
                self.last_values[index] = value;
            }
        }
    }

    /// Builds aggregate statistics from the cached per-sensor readings.
    pub fn stats(&self) -> TempStats {
        let mut cpu_sum = 0.0_f32;
        let mut cpu_count = 0_u32;
        let mut cpu_max: Option<f32> = None;
        let mut gpu_sum = 0.0_f32;
        let mut gpu_count = 0_u32;
        let mut sensors = Vec::with_capacity(self.names.len());

        for index in 0..self.names.len() {
            let reading = self.last_values[index];
            if let Some(value) = reading {
                if is_valid_temp(value) {
                    match self.groups[index] {
                        TempGroup::CpuDie => {
                            cpu_sum += value;
                            cpu_count += 1;
                            cpu_max = Some(cpu_max.map_or(value, |max| max.max(value)));
                        }
                        TempGroup::Gpu => {
                            gpu_sum += value;
                            gpu_count += 1;
                        }
                        TempGroup::Other => {}
                    }
                }
            }
            sensors.push(TempSensor {
                name: self.names[index].clone(),
                celsius: reading,
                group: self.groups[index],
            });
        }

        TempStats {
            cpu_avg_c: (cpu_count > 0).then(|| cpu_sum / cpu_count as f32),
            cpu_max_c: cpu_max,
            gpu_avg_c: (gpu_count > 0).then(|| gpu_sum / gpu_count as f32),
            sensors,
        }
    }
}

impl Drop for HidSensors {
    fn drop(&mut self) {
        if !self.client.is_null() {
            // SAFETY: the client was created by IOHIDEventSystemClientCreate and
            // is released exactly once here. The retained service array is
            // released afterwards by its own Drop implementation.
            unsafe { cf::CFRelease(self.client as CFTypeRef) };
            self.client = std::ptr::null_mut();
        }
        let _ = &self.services_array;
    }
}

/// Creates the `{ PrimaryUsagePage: 0xff00, PrimaryUsage: 5 }` CFDictionary.
fn build_matching_dictionary() -> Option<CfOwned> {
    let key_page = cfstring("PrimaryUsagePage")?;
    let key_usage = cfstring("PrimaryUsage")?;
    let val_page = cfnumber_i32(HID_PAGE_APPLE_VENDOR)?;
    let val_usage = cfnumber_i32(HID_USAGE_APPLE_VENDOR_TEMPERATURE)?;

    let keys = [key_page.as_type_ref(), key_usage.as_type_ref()];
    let values = [val_page.as_type_ref(), val_usage.as_type_ref()];

    // SAFETY: both arrays hold two valid CF objects; the callbacks retain and
    // release keys/values as the dictionary is created and later released.
    let dict = unsafe {
        CFDictionaryCreate(
            CF_ALLOCATOR_DEFAULT,
            keys.as_ptr() as *const *const c_void,
            values.as_ptr() as *const *const c_void,
            2,
            &cf::kCFTypeDictionaryKeyCallBacks,
            &cf::kCFTypeDictionaryValueCallBacks,
        )
    };
    // SAFETY: Create rule, non-null result is owned.
    unsafe { CfOwned::from_owned(dict as CFTypeRef) }
}

/// Reads one sensor event; releases the event before returning.
fn read_sensor(service: *const c_void) -> Option<f32> {
    // SAFETY: service is a valid IOHID service pointer kept alive by the array.
    let event = unsafe { IOHIDServiceClientCopyEvent(service, HID_EVENT_TYPE_TEMPERATURE, 0, 0) };
    if event.is_null() {
        return None;
    }
    // SAFETY: event is a valid IOHID event of type temperature.
    let celsius = unsafe { IOHIDEventGetFloatValue(event, HID_EVENT_FIELD_TEMPERATURE) };
    // SAFETY: Copy rule; the event is released exactly once.
    unsafe { cf::CFRelease(event as CFTypeRef) };

    if celsius.is_finite() && celsius > 0.0 {
        Some(celsius as f32)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_temperature_range() {
        assert!(is_valid_temp(10.5));
        assert!(is_valid_temp(68.0));
        assert!(is_valid_temp(120.0));
        assert!(!is_valid_temp(10.0));
        assert!(!is_valid_temp(0.0));
        assert!(!is_valid_temp(-5.0));
        assert!(!is_valid_temp(150.0));
        assert!(!is_valid_temp(f32::NAN));
    }

    #[test]
    fn sensor_classification() {
        assert_eq!(classify_sensor("PMU tdie3"), TempGroup::CpuDie);
        assert_eq!(classify_sensor("PMU tdie7"), TempGroup::CpuDie);
        assert_eq!(classify_sensor("GPU MTR Temp Sensor"), TempGroup::Gpu);
        assert_eq!(classify_sensor("PMU2 TR1e"), TempGroup::Gpu);
        assert_eq!(classify_sensor("PMU tdev2"), TempGroup::Other);
        assert_eq!(classify_sensor("gas gauge battery"), TempGroup::Other);
        assert_eq!(classify_sensor("NAND CH0 temp"), TempGroup::Other);
    }
}
