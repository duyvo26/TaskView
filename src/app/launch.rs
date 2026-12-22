//! Launch at login support via `SMAppService.mainApp` (macOS 13+).
//!
//! `SMAppService` registers the running app bundle as a login item. When
//! TaskView runs as a loose binary (for example `cargo run`), registration
//! fails; the settings window surfaces the returned message instead of
//! crashing.

use objc2_service_management::{SMAppService, SMAppServiceStatus};

/// Current login item status reported by the system.
pub fn status() -> SMAppServiceStatus {
    // SAFETY: mainAppService returns a +1 retained service object; status is a
    // plain read of the login item registration.
    let service = unsafe { SMAppService::mainAppService() };
    unsafe { service.status() }
}

/// True when the login item is registered (enabled or awaiting user approval).
pub fn is_enabled() -> bool {
    let current = status();
    current == SMAppServiceStatus::Enabled || current == SMAppServiceStatus::RequiresApproval
}

/// Human readable state for the settings window.
pub fn status_text() -> &'static str {
    let current = status();
    if current == SMAppServiceStatus::Enabled {
        "Đang bật — TaskView sẽ tự khởi động khi đăng nhập"
    } else if current == SMAppServiceStatus::RequiresApproval {
        "Đang chờ phê duyệt trong Cài đặt Hệ thống › Đăng nhập"
    } else if current == SMAppServiceStatus::NotRegistered {
        "Đang tắt"
    } else if is_bundled() {
        "Đang tắt — bật để TaskView tự khởi động cùng hệ thống"
    } else {
        "Chỉ hoạt động khi chạy TaskView.app (bản .app đã đóng gói)"
    }
}

/// Registers or unregisters TaskView as a login item.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let service = unsafe { SMAppService::mainAppService() };
    if enabled {
        let current = unsafe { service.status() };
        if current == SMAppServiceStatus::Enabled || current == SMAppServiceStatus::RequiresApproval
        {
            return Ok(());
        }
        // SAFETY: registerAndReturnError either registers the main app or
        // returns an NSError describing why it could not.
        unsafe { service.registerAndReturnError() }
            .map_err(|error| error.localizedDescription().to_string())
    } else {
        match unsafe { service.unregisterAndReturnError() } {
            Ok(()) => Ok(()),
            Err(error) => {
                let current = unsafe { service.status() };
                if current == SMAppServiceStatus::NotRegistered {
                    Ok(())
                } else {
                    Err(error.localizedDescription().to_string())
                }
            }
        }
    }
}

/// True when the process is running from a `.app` bundle that has an identifier.
pub fn is_bundled() -> bool {
    let bundle = objc2_foundation::NSBundle::mainBundle();
    bundle.bundleIdentifier().is_some()
}
