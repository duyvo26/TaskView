//! Application delegate: owns the status item, popover, settings window,
//! timer, sampler handle and workspace notifications.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSAppearanceCustomization, NSApplication, NSApplicationDelegate,
    NSControlStateValueOn, NSEvent, NSEventMask, NSEventType, NSMenu, NSMenuItem, NSPopUpButton,
    NSPopover, NSPopoverBehavior, NSPopoverDelegate, NSStatusBar, NSStatusItem, NSSwitch,
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceScreensDidSleepNotification,
    NSWorkspaceScreensDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{NSNotification, NSObjectProtocol, NSRectEdge, NSString, NSTimer};

use crate::app::icons::Icons;
use crate::app::panels::{POPOVER_HEIGHT, POPOVER_WIDTH, PopoverUi, SettingsUi};
use crate::app::render::{self, Metric};
use crate::app::{AUTHOR, VERSION, launch, title, ui::obj_ref};
use crate::sampler::{SampleOptions, SamplerHandle, Snapshot};
use crate::settings::{DisplayStyle, REFRESH_CHOICES_MS, Settings};

/// Latest snapshot shared between the sampler thread and the main thread.
#[derive(Default)]
struct SharedLatest {
    snapshot: Mutex<Option<Snapshot>>,
    /// Incremented (with Release) after a new snapshot is stored.
    serial: AtomicU64,
}

pub struct AppDelegateIvars {
    mtm: MainThreadMarker,
    icons: Icons,
    settings: RefCell<Settings>,
    sampler: SamplerHandle,
    latest: Arc<SharedLatest>,
    status_item: RefCell<Option<Retained<NSStatusItem>>>,
    popover: RefCell<Option<Retained<NSPopover>>>,
    popover_ui: RefCell<Option<PopoverUi>>,
    settings_ui: RefCell<Option<SettingsUi>>,
    timer: RefCell<Option<Retained<NSTimer>>>,
    last_serial: Cell<u64>,
    last_title_key: RefCell<String>,
    last_dark: Cell<bool>,
    popover_open: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TaskViewAppDelegate"]
    #[ivars = AppDelegateIvars]
    pub struct AppDelegate;

    impl AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn application_did_finish_launching(&self, _notification: &NSNotification) {
            self.setup();
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn application_will_terminate(&self, _notification: &NSNotification) {
            self.ivars().sampler.stop();
        }

        #[unsafe(method(statusItemClicked:))]
        fn status_item_clicked(&self, _sender: &AnyObject) {
            self.handle_status_click();
        }

        #[unsafe(method(onTimer:))]
        fn on_timer(&self, _timer: &NSTimer) {
            self.refresh(false);
        }

        #[unsafe(method(popoverDidClose:))]
        fn popover_did_close(&self, _notification: &NSNotification) {
            self.handle_popover_closed();
        }

        #[unsafe(method(workspaceWillSleep:))]
        fn workspace_will_sleep(&self, _notification: &NSNotification) {
            self.ivars().sampler.pause();
        }

        #[unsafe(method(workspaceDidWake:))]
        fn workspace_did_wake(&self, _notification: &NSNotification) {
            self.handle_wake();
        }

        #[unsafe(method(screensDidSleep:))]
        fn screens_did_sleep(&self, _notification: &NSNotification) {
            self.ivars().sampler.pause();
        }

        #[unsafe(method(screensDidWake:))]
        fn screens_did_wake(&self, _notification: &NSNotification) {
            self.handle_wake();
        }

        #[unsafe(method(toggleMetric:))]
        fn toggle_metric_action(&self, sender: &NSMenuItem) {
            let index = sender.tag();
            if let Some(metric) = usize::try_from(index).ok().and_then(|i| Metric::ALL.get(i)).copied() {
                let enabled = {
                    let iv = self.ivars();
                    let mut settings = iv.settings.borrow_mut();
                    let next = !metric.enabled(&settings);
                    metric.set_enabled(&mut settings, next);
                    next
                };
                let _ = enabled;
                self.persist_and_apply();
            }
        }

        #[unsafe(method(setStyle:))]
        fn set_style_action(&self, sender: &NSMenuItem) {
            let style = if sender.tag() == 1 { DisplayStyle::Compact } else { DisplayStyle::Full };
            self.ivars().settings.borrow_mut().style = style;
            self.persist_and_apply();
        }

        #[unsafe(method(setIntervalMs:))]
        fn set_interval_action(&self, sender: &NSMenuItem) {
            if let Some(&ms) = usize::try_from(sender.tag()).ok().and_then(|i| REFRESH_CHOICES_MS.get(i)) {
                self.ivars().settings.borrow_mut().refresh_ms = ms;
                self.persist_and_apply();
            }
        }

        #[unsafe(method(toggleColorize:))]
        fn toggle_colorize_action(&self, _sender: &NSMenuItem) {
            {
                let iv = self.ivars();
                let mut settings = iv.settings.borrow_mut();
                settings.colorize = !settings.colorize;
            }
            self.persist_and_apply();
        }

        #[unsafe(method(openSettings:))]
        fn open_settings_action(&self, _sender: &AnyObject) {
            self.open_settings();
        }

        #[unsafe(method(showAbout:))]
        fn show_about_action(&self, _sender: &AnyObject) {
            self.show_about();
        }

        #[unsafe(method(quit:))]
        fn quit_action(&self, _sender: &AnyObject) {
            let iv = self.ivars();
            NSApplication::sharedApplication(iv.mtm).terminate(None);
        }

        #[unsafe(method(metricSwitchChanged:))]
        fn metric_switch_changed(&self, sender: &NSSwitch) {
            let index = sender.tag();
            if let Some(metric) = usize::try_from(index).ok().and_then(|i| Metric::ALL.get(i)).copied() {
                let on = sender.state() == NSControlStateValueOn;
                metric.set_enabled(&mut self.ivars().settings.borrow_mut(), on);
                self.persist_and_apply();
            }
        }

        #[unsafe(method(styleChanged:))]
        fn style_changed(&self, sender: &NSPopUpButton) {
            let style = if sender.indexOfSelectedItem() == 1 { DisplayStyle::Compact } else { DisplayStyle::Full };
            self.ivars().settings.borrow_mut().style = style;
            self.persist_and_apply();
        }

        #[unsafe(method(intervalChanged:))]
        fn interval_changed(&self, sender: &NSPopUpButton) {
            if let Some(&ms) = usize::try_from(sender.indexOfSelectedItem())
                .ok()
                .and_then(|i| REFRESH_CHOICES_MS.get(i))
            {
                self.ivars().settings.borrow_mut().refresh_ms = ms;
                self.persist_and_apply();
            }
        }

        #[unsafe(method(colorizeSwitchChanged:))]
        fn colorize_switch_changed(&self, sender: &NSSwitch) {
            let on = sender.state() == NSControlStateValueOn;
            self.ivars().settings.borrow_mut().colorize = on;
            self.persist_and_apply();
        }

        #[unsafe(method(loginSwitchChanged:))]
        fn login_switch_changed(&self, sender: &NSSwitch) {
            let wanted = sender.state() == NSControlStateValueOn;
            self.apply_login_setting(wanted);
        }

        #[unsafe(method(closeSettings:))]
        fn close_settings_action(&self, _sender: &AnyObject) {
            self.close_settings_window();
        }
    }

    unsafe impl NSObjectProtocol for AppDelegate {}
    unsafe impl NSApplicationDelegate for AppDelegate {}
    unsafe impl NSPopoverDelegate for AppDelegate {}
);

impl AppDelegate {
    /// Creates the delegate and starts the sampler thread (UI is built in
    /// `applicationDidFinishLaunching:` once the run loop is active).
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let settings = Settings::load();
        let icons = Icons::load();

        let latest = Arc::new(SharedLatest::default());
        let shared = Arc::clone(&latest);
        let options = Self::sample_options(&settings, false);
        let sampler = SamplerHandle::spawn(
            options,
            Box::new(move |snapshot| {
                if let Ok(mut slot) = shared.snapshot.lock() {
                    *slot = Some(snapshot);
                }
                shared.serial.fetch_add(1, Ordering::Release);
            }),
        );

        let this = Self::alloc(mtm).set_ivars(AppDelegateIvars {
            mtm,
            icons,
            settings: RefCell::new(settings),
            sampler,
            latest,
            status_item: RefCell::new(None),
            popover: RefCell::new(None),
            popover_ui: RefCell::new(None),
            settings_ui: RefCell::new(None),
            timer: RefCell::new(None),
            last_serial: Cell::new(0),
            last_title_key: RefCell::new(String::new()),
            last_dark: Cell::new(false),
            popover_open: Cell::new(false),
        });
        // SAFETY: NSObject init on a freshly allocated subclass instance.
        unsafe { msg_send![super(this), init] }
    }

    fn sample_options(settings: &Settings, full_temps: bool) -> SampleOptions {
        SampleOptions {
            interval_ms: settings.refresh_ms,
            temp_interval_ms: settings.temp_interval_ms,
            full_temps,
        }
    }

    /// Builds all AppKit objects. Called when the app finished launching.
    fn setup(&self) {
        let iv = self.ivars();
        let mtm = iv.mtm;

        // Status item with left/right click actions.
        let status_item = NSStatusBar::systemStatusBar()
            .statusItemWithLength(objc2_app_kit::NSVariableStatusItemLength);
        if let Some(button) = status_item.button(mtm) {
            // SAFETY: `self` is a valid Objective-C object and the selector is
            // implemented in the define_class! block above.
            unsafe {
                button.setTarget(Some(obj_ref(self)));
                button.setAction(Some(sel!(statusItemClicked:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
        }

        // Popover dashboard.
        let popover_ui = PopoverUi::new(mtm, &iv.icons, obj_ref(self));
        let popover = NSPopover::new(mtm);
        popover.setBehavior(NSPopoverBehavior::Transient);
        popover.setAnimates(false);
        popover.setContentViewController(Some(&popover_ui.view_controller));
        popover.setContentSize(objc2_foundation::NSSize::new(POPOVER_WIDTH, POPOVER_HEIGHT));
        popover.setDelegate(Some(ProtocolObject::from_ref(self)));

        // Settings window (created once, shown on demand).
        let settings_ui = SettingsUi::new(mtm, &iv.icons, obj_ref(self), &iv.settings.borrow());

        *iv.status_item.borrow_mut() = Some(status_item);
        *iv.popover.borrow_mut() = Some(popover);
        *iv.popover_ui.borrow_mut() = Some(popover_ui);
        *iv.settings_ui.borrow_mut() = Some(settings_ui);

        self.register_workspace_notifications();
        self.reschedule_timer();
        self.refresh(true);
    }

    fn register_workspace_notifications(&self) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: observer is self, selectors are implemented on the class and
        // the notification names are the NSWorkspace constants.
        unsafe {
            center.addObserver_selector_name_object(
                obj_ref(self),
                sel!(workspaceWillSleep:),
                Some(NSWorkspaceWillSleepNotification),
                None,
            );
            center.addObserver_selector_name_object(
                obj_ref(self),
                sel!(workspaceDidWake:),
                Some(NSWorkspaceDidWakeNotification),
                None,
            );
            center.addObserver_selector_name_object(
                obj_ref(self),
                sel!(screensDidSleep:),
                Some(NSWorkspaceScreensDidSleepNotification),
                None,
            );
            center.addObserver_selector_name_object(
                obj_ref(self),
                sel!(screensDidWake:),
                Some(NSWorkspaceScreensDidWakeNotification),
                None,
            );
        }
    }

    /// Re-creates the main loop timer from the current refresh interval.
    fn reschedule_timer(&self) {
        let iv = self.ivars();
        if let Some(old) = iv.timer.borrow_mut().take() {
            old.invalidate();
        }
        let seconds = (iv.settings.borrow().refresh_ms as f64) / 1000.0;
        // SAFETY: target is self, selector implemented, timer repeats on the
        // main run loop because scheduledTimer... schedules it on the current one.
        let timer = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                seconds,
                obj_ref(self),
                sel!(onTimer:),
                None,
                true,
            )
        };
        *iv.timer.borrow_mut() = Some(timer);
    }

    /// Pulls the newest snapshot and updates the title / popover when needed.
    /// `force` bypasses the serial check (used on setting changes and wake).
    fn refresh(&self, force: bool) {
        let iv = self.ivars();
        let dark = self.status_bar_is_dark();
        let appearance_changed = dark != iv.last_dark.get();
        if appearance_changed {
            iv.last_dark.set(dark);
            iv.last_title_key.borrow_mut().clear();
        }

        let serial = iv.latest.serial.load(Ordering::Acquire);
        if !force && !appearance_changed && serial == iv.last_serial.get() {
            return;
        }
        iv.last_serial.set(serial);

        let snapshot = iv
            .latest
            .snapshot
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
            .unwrap_or_default();

        self.update_status_title(&snapshot);
        if iv.popover_open.get() {
            if let Some(ui) = iv.popover_ui.borrow().as_ref() {
                ui.update(&snapshot, &iv.settings.borrow());
            }
        }
    }

    /// True when the menu bar currently uses a dark appearance.
    fn status_bar_is_dark(&self) -> bool {
        let iv = self.ivars();
        let Some(item) = iv.status_item.borrow().as_ref().cloned() else {
            return false;
        };
        let Some(button) = item.button(iv.mtm) else {
            return false;
        };
        button
            .effectiveAppearance()
            .name()
            .to_string()
            .contains("Dark")
    }

    /// Rebuilds the attributed status bar title only when its key changed.
    fn update_status_title(&self, snapshot: &Snapshot) {
        let iv = self.ivars();
        let model = render::build_status(snapshot, &iv.settings.borrow());
        let dark = iv.last_dark.get();
        let key = format!("{}{}", model.key, if dark { 'd' } else { 'l' });
        if *iv.last_title_key.borrow() == key {
            return;
        }
        *iv.last_title_key.borrow_mut() = key;

        let title = title::build_status_title(iv.mtm, iv.icons.tinted_for(dark), &model);
        if let Some(item) = iv.status_item.borrow().as_ref() {
            if let Some(button) = item.button(iv.mtm) {
                button.setAttributedTitle(&title);
            }
        }
    }

    /// Pushes sampler options derived from settings + popover visibility.
    fn apply_sample_options(&self) {
        let iv = self.ivars();
        let options = Self::sample_options(&iv.settings.borrow(), iv.popover_open.get());
        iv.sampler.set_options(options);
    }

    /// Sanitises, saves, applies settings and resyncs every UI surface.
    fn persist_and_apply(&self) {
        let iv = self.ivars();
        {
            let mut settings = iv.settings.borrow_mut();
            settings.sanitize();
        }
        let snapshot_of_settings = iv.settings.borrow().clone();
        if let Err(error) = snapshot_of_settings.save() {
            eprintln!("TaskView: could not save settings: {error}");
        }

        self.apply_sample_options();
        self.reschedule_timer();
        *iv.last_title_key.borrow_mut() = String::new();
        self.reschedule_refresh_now();
        if let Some(ui) = iv.settings_ui.borrow().as_ref() {
            ui.sync(&snapshot_of_settings);
        }
    }

    /// Forces a refresh with the latest snapshot.
    fn reschedule_refresh_now(&self) {
        self.refresh(true);
    }

    fn handle_status_click(&self) {
        let iv = self.ivars();
        let Some(event) = NSApplication::sharedApplication(iv.mtm).currentEvent() else {
            return;
        };
        if event.r#type() == NSEventType::RightMouseUp {
            self.show_context_menu(&event);
        } else {
            self.toggle_popover();
        }
    }

    fn toggle_popover(&self) {
        let iv = self.ivars();
        let Some(popover) = iv.popover.borrow().as_ref().cloned() else {
            return;
        };
        if iv.popover_open.get() {
            popover.close();
            return;
        }
        let Some(item) = iv.status_item.borrow().as_ref().cloned() else {
            return;
        };
        let Some(button) = item.button(iv.mtm) else {
            return;
        };

        iv.popover_open.set(true);
        popover.showRelativeToRect_ofView_preferredEdge(button.bounds(), &button, NSRectEdge::MinY);
        self.apply_sample_options();
        self.refresh(true);
    }

    fn handle_popover_closed(&self) {
        let iv = self.ivars();
        iv.popover_open.set(false);
        self.apply_sample_options();
    }

    fn handle_wake(&self) {
        let iv = self.ivars();
        iv.sampler.resume();
        iv.last_title_key.borrow_mut().clear();
        self.refresh(true);
    }

    /// Builds and shows the right-click context menu from current settings.
    fn show_context_menu(&self, event: &NSEvent) {
        let iv = self.ivars();
        let mtm = iv.mtm;
        let settings = iv.settings.borrow().clone();
        let target = obj_ref(self);

        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);

        for (index, metric) in Metric::ALL.iter().enumerate() {
            let item = make_menu_item(
                mtm,
                metric.title(),
                Some(sel!(toggleMetric:)),
                "",
                index as isize,
                metric.enabled(&settings),
                target,
            );
            menu.addItem(&item);
        }
        menu.addItem(&NSMenuItem::separatorItem(mtm));

        // Display style submenu.
        let style_parent = make_menu_item(mtm, "Kiểu hiển thị", None, "", 0, false, target);
        style_parent.setEnabled(true);
        let style_menu = NSMenu::new(mtm);
        style_menu.setAutoenablesItems(false);
        style_menu.addItem(&make_menu_item(
            mtm,
            "Đầy đủ",
            Some(sel!(setStyle:)),
            "",
            0,
            settings.style == DisplayStyle::Full,
            target,
        ));
        style_menu.addItem(&make_menu_item(
            mtm,
            "Gọn",
            Some(sel!(setStyle:)),
            "",
            1,
            settings.style == DisplayStyle::Compact,
            target,
        ));
        style_parent.setSubmenu(Some(&style_menu));
        menu.addItem(&style_parent);

        // Refresh interval submenu.
        let interval_parent = make_menu_item(mtm, "Làm mới mỗi", None, "", 0, false, target);
        interval_parent.setEnabled(true);
        let interval_menu = NSMenu::new(mtm);
        interval_menu.setAutoenablesItems(false);
        let interval_labels = ["0.5 giây", "1 giây", "2 giây", "5 giây"];
        for (index, (ms, label)) in REFRESH_CHOICES_MS
            .iter()
            .zip(interval_labels.iter())
            .enumerate()
        {
            interval_menu.addItem(&make_menu_item(
                mtm,
                label,
                Some(sel!(setIntervalMs:)),
                "",
                index as isize,
                *ms == settings.refresh_ms,
                target,
            ));
        }
        interval_parent.setSubmenu(Some(&interval_menu));
        menu.addItem(&interval_parent);

        menu.addItem(&make_menu_item(
            mtm,
            "Tô màu theo ngưỡng",
            Some(sel!(toggleColorize:)),
            "",
            0,
            settings.colorize,
            target,
        ));

        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&make_menu_item(
            mtm,
            "Cài đặt…",
            Some(sel!(openSettings:)),
            ",",
            0,
            false,
            target,
        ));
        menu.addItem(&make_menu_item(
            mtm,
            "Giới thiệu TaskView",
            Some(sel!(showAbout:)),
            "",
            0,
            false,
            target,
        ));
        menu.addItem(&make_menu_item(
            mtm,
            "Thoát TaskView",
            Some(sel!(quit:)),
            "q",
            0,
            false,
            target,
        ));

        let Some(item) = iv.status_item.borrow().as_ref().cloned() else {
            return;
        };
        let Some(button) = item.button(mtm) else {
            return;
        };
        NSMenu::popUpContextMenu_withEvent_forView(&menu, event, &button);
    }

    #[allow(deprecated)]
    fn open_settings(&self) {
        let iv = self.ivars();
        // Close the popover first so the settings window gets focus cleanly.
        if iv.popover_open.get() {
            if let Some(popover) = iv.popover.borrow().as_ref() {
                popover.close();
            }
        }
        let settings = iv.settings.borrow().clone();
        if let Some(ui) = iv.settings_ui.borrow().as_ref() {
            ui.sync(&settings);
            ui.window.makeKeyAndOrderFront(None);
        }
        let app = NSApplication::sharedApplication(iv.mtm);
        app.activateIgnoringOtherApps(true);
    }

    fn close_settings_window(&self) {
        if let Some(ui) = self.ivars().settings_ui.borrow().as_ref() {
            ui.window.orderOut(None);
        }
    }

    /// Toggles the login item and reflects the real result in the UI.
    fn apply_login_setting(&self, wanted: bool) {
        let iv = self.ivars();
        let result = launch::set_enabled(wanted);
        let actual = launch::is_enabled();
        {
            let mut settings = iv.settings.borrow_mut();
            settings.launch_at_login = actual;
            let _ = settings.save();
        }
        if let Some(ui) = iv.settings_ui.borrow().as_ref() {
            if let Err(error) = &result {
                let text = format!("Không thể thay đổi: {}", truncate_label(error, 120));
                ui.set_login_status(&text);
            } else {
                ui.set_login_status(launch::status_text());
            }
            ui.set_login_switch(actual);
        }
    }

    fn show_about(&self) {
        let iv = self.ivars();
        let alert = NSAlert::new(iv.mtm);
        alert.setMessageText(&NSString::from_str("TaskView"));
        alert.setInformativeText(&NSString::from_str(&format!(
            "Phiên bản {VERSION}\nTác giả: {AUTHOR}\n\nTrình theo dõi CPU, RAM, GPU và nhiệt độ trên thanh trạng thái macOS.\nViết bằng Rust + AppKit native, tối ưu RAM/CPU."
        )));
        alert.addButtonWithTitle(&NSString::from_str("Đóng"));
        alert.runModal();
    }
}

/// Creates a context-menu item with target, action, tag and checkmark state.
fn make_menu_item(
    mtm: MainThreadMarker,
    title: &str,
    action: Option<Sel>,
    key_equivalent: &str,
    tag: isize,
    checked: bool,
    target: &AnyObject,
) -> Retained<NSMenuItem> {
    // SAFETY: NSMenuItem allocation, valid title/key strings and a selector
    // that exists on the delegate class.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            action,
            &NSString::from_str(key_equivalent),
        )
    };
    item.setTag(tag);
    let state = if checked {
        objc2_app_kit::NSControlStateValueOn
    } else {
        objc2_app_kit::NSControlStateValueOff
    };
    item.setState(state);
    // SAFETY: target lives for the duration of the menu tracking call.
    unsafe { item.setTarget(Some(target)) };
    item
}

/// Keeps labels readable when an NSError message is very long.
fn truncate_label(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
