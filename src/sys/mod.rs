//! System-level interface modules for TaskView.
//!
//! - [`mach`]: CPU ticks, memory statistics and sysctls
//! - [`iokit`]: GPU `PerformanceStatistics` from the IORegistry
//! - [`iohid`]: temperature sensors exposed through IOHID
//! - [`cf`]: minimal CoreFoundation helpers shared by the two readers above

pub mod cf;
pub mod iohid;
pub mod iokit;
pub mod mach;
