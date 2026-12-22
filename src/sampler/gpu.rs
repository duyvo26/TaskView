//! GPU usage sampler backed by the IORegistry `IOAccelerator` service.

use crate::sampler::snapshot::GpuStats;
use crate::sys::iokit::GpuSource;

/// Wraps the optional GPU source so the rest of the sampler can treat an
/// unavailable GPU as `None` without special cases.
pub struct GpuSampler {
    source: Option<GpuSource>,
}

impl GpuSampler {
    /// Opens the GPU service (once) if present on this machine.
    pub fn new() -> Self {
        Self {
            source: GpuSource::new(),
        }
    }

    /// Reads one GPU frame. Returns `None` when no accelerator is available.
    pub fn sample(&mut self) -> Option<GpuStats> {
        let source = self.source.as_mut()?;
        match source.sample() {
            Some(stats) => Some(stats),
            None => {
                // The cached service may have gone stale; reopen it once.
                self.source = GpuSource::new();
                self.source.as_mut()?.sample()
            }
        }
    }
}
