//! Temperature sampler with built-in throttling.
//!
//! Reading sensors through IOHID is comparatively expensive (about 1.3-4.7 ms
//! per sensor, roughly 100 ms for all sensors on Apple A18 Pro). The sampler
//! therefore refreshes the CPU die subset every `temp_interval_ms` and only
//! reads the full sensor list when the UI needs it (`full_temps`), reusing the
//! cached readings in between.

use std::time::Instant;

use crate::sampler::snapshot::TempStats;
use crate::sys::iohid::HidSensors;

/// Stateful temperature sampler.
pub struct TempSampler {
    sensors: Option<HidSensors>,
    last_temp_read: Option<Instant>,
    last_full_read: Option<Instant>,
    cached: Option<TempStats>,
}

impl TempSampler {
    /// Creates the HID sensor handle when available.
    pub fn new() -> Self {
        Self {
            sensors: HidSensors::new(),
            last_temp_read: None,
            last_full_read: None,
            cached: None,
        }
    }

    /// Clears timers and cached readings (used after sleep/resume and when the
    /// sampling interval changes) so the next sample refreshes everything.
    pub fn reset(&mut self) {
        self.last_temp_read = None;
        self.last_full_read = None;
        self.cached = None;
    }

    /// Returns updated temperature stats, or the cached ones when throttled.
    ///
    /// The first call always performs a full read so the sensor list is
    /// populated. A `temp_interval_ms` of 0 reads on every call.
    pub fn sample(&mut self, temp_interval_ms: u64, full_temps: bool) -> Option<TempStats> {
        let sensors = self.sensors.as_mut()?;
        let now = Instant::now();

        let due_any = match self.last_temp_read {
            None => true,
            Some(last) => now.duration_since(last).as_millis() as u64 >= temp_interval_ms,
        };
        if !due_any {
            return self.cached.clone();
        }

        let due_full = match self.last_full_read {
            None => true,
            Some(last) => now.duration_since(last).as_millis() as u64 >= temp_interval_ms,
        };

        if due_full && (full_temps || self.last_full_read.is_none()) {
            sensors.read_all();
            self.last_full_read = Some(now);
        } else {
            sensors.read_headline_subset();
        }
        self.last_temp_read = Some(now);
        self.cached = Some(sensors.stats());

        self.cached.clone()
    }

    /// Number of sensors discovered at startup (0 when unavailable).
    pub fn sensor_count(&self) -> usize {
        self.sensors.as_ref().map_or(0, HidSensors::sensor_count)
    }
}
