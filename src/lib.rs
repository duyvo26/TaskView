//! TaskView - lightweight macOS menu bar system monitor.
//!
//! Modules:
//! - [`sys`]: native Mach / IOKit / IOHID readers
//! - [`sampler`]: sampling engine, worker thread and snapshot types
//! - [`settings`]: persisted user preferences
//! - [`cli`]: `--dump`, `--help`, `--version`
//! - [`app`]: AppKit menu bar UI (status item, popover, settings window)

pub mod app;
pub mod cli;
pub mod sampler;
pub mod settings;
pub mod sys;
