//! Menu bar application UI (AppKit via `objc2`).
//!
//! Everything here runs on the main thread. The only background thread is the
//! sampler owned by [`crate::sampler::SamplerHandle`].

pub mod delegate;
pub mod icons;
pub mod launch;
pub mod panels;
pub mod render;
pub mod title;
pub mod ui;

use objc2::MainThreadMarker;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

pub const APP_NAME: &str = "TaskView";
pub const AUTHOR: &str = "duyvo26";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Runs the menu bar app on the main thread until the user quits it.
pub fn run() -> i32 {
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("TaskView: the menu bar UI must start on the main thread");
        return 1;
    };

    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let delegate = delegate::AppDelegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
    0
}
