//! Popover dashboard and settings window built with fixed-frame AppKit
//! controls (no WebView, no Auto Layout overhead).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::sel;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSBezelStyle, NSButton, NSColor, NSControlSize, NSControlStateValueOff,
    NSControlStateValueOn, NSFont, NSImage, NSPanel, NSPopUpButton, NSProgressIndicator, NSSwitch,
    NSTextAlignment, NSTextField, NSView, NSWindowStyleMask,
};
use objc2_foundation::NSString;

use crate::app::icons::Icons;
use crate::app::render::{
    self, Metric, cpu_subline, gpu_detail_line, gpu_device_line, ram_breakdown_line, ram_swap_line,
    ram_usage_line, sensor_report, temp_subline, tier_memory, tier_percent, tier_temperature,
};
use crate::app::ui::{
    frame_top, make_bar, make_icon_view, make_label, medium_font, mono_semibold, rect,
    regular_font, semibold_font, set_label_text, tier_color,
};
use crate::sampler::snapshot::Snapshot;
use crate::settings::{DisplayStyle, REFRESH_CHOICES_MS, Settings};

/// Popover dimensions (points).
pub const POPOVER_WIDTH: f64 = 364.0;
pub const POPOVER_HEIGHT: f64 = 500.0;

const MARGIN: f64 = 16.0;
const CONTENT_WIDTH: f64 = POPOVER_WIDTH - 2.0 * MARGIN;
const LABEL_X: f64 = 38.0;
const LABEL_WIDTH: f64 = POPOVER_WIDTH - MARGIN - LABEL_X;

/// All AppKit subviews of the popover dashboard.
pub struct PopoverUi {
    pub view_controller: Retained<objc2_app_kit::NSViewController>,
    pub root: Retained<NSView>,
    cpu_value: Retained<NSTextField>,
    cpu_sub: Retained<NSTextField>,
    core_rows: Vec<(Retained<NSTextField>, Retained<NSProgressIndicator>)>,
    ram_value: Retained<NSTextField>,
    ram_bar: Retained<NSProgressIndicator>,
    ram_line1: Retained<NSTextField>,
    ram_line2: Retained<NSTextField>,
    ram_line3: Retained<NSTextField>,
    gpu_value: Retained<NSTextField>,
    gpu_line1: Retained<NSTextField>,
    gpu_line2: Retained<NSTextField>,
    temp_value: Retained<NSTextField>,
    temp_sub: Retained<NSTextField>,
    sensors: Retained<NSTextField>,
}

impl PopoverUi {
    /// Builds the popover content. `target` receives `openSettings:`.
    pub fn new(mtm: MainThreadMarker, icons: &Icons, target: &AnyObject) -> Self {
        let height = POPOVER_HEIGHT;
        // SAFETY: alloc/initWithFrame with a valid rect.
        let root = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, POPOVER_WIDTH, height));

        let label_color = NSColor::labelColor();
        let secondary = NSColor::secondaryLabelColor();
        let tertiary = NSColor::tertiaryLabelColor();
        let header_font = semibold_font(13.0);
        let value_font = mono_semibold(13.5);
        let sub_font = regular_font(11.0);
        let small_font = regular_font(10.5);
        let tiny_font = regular_font(10.0);

        let add_icon = |image: &NSImage, top: f64| {
            let view = make_icon_view(mtm, image, frame_top(MARGIN, top, 16.0, 16.0, height));
            root.addSubview(&view);
        };
        let add_label = |text: &str,
                         font: &NSFont,
                         color: &NSColor,
                         alignment: NSTextAlignment,
                         x: f64,
                         top: f64,
                         w: f64,
                         h: f64| {
            let label = make_label(
                mtm,
                text,
                frame_top(x, top, w, h, height),
                font,
                color,
                alignment,
            );
            root.addSubview(&label);
            label
        };

        // CPU section.
        add_icon(&icons.cpu, 14.0);
        add_label(
            "CPU",
            &header_font,
            &label_color,
            NSTextAlignment::Left,
            LABEL_X,
            13.0,
            150.0,
            20.0,
        );
        let cpu_value = add_label(
            "--",
            &value_font,
            &label_color,
            NSTextAlignment::Right,
            POPOVER_WIDTH - MARGIN - 150.0,
            12.5,
            150.0,
            20.0,
        );
        let cpu_sub = add_label(
            "",
            &sub_font,
            &secondary,
            NSTextAlignment::Left,
            LABEL_X,
            35.0,
            LABEL_WIDTH,
            15.0,
        );

        let mut core_rows: Vec<(Retained<NSTextField>, Retained<NSProgressIndicator>)> =
            Vec::with_capacity(6);
        let core_font = regular_font(10.0);
        for index in 0..6 {
            let column = index / 3;
            let row = index % 3;
            let col_x = if column == 0 { MARGIN } else { 190.0 };
            let bar_x = col_x + 28.0;
            let row_top = 56.0 + row as f64 * 15.0;
            let core_label = add_label(
                "",
                &core_font,
                &secondary,
                NSTextAlignment::Left,
                col_x,
                row_top,
                26.0,
                13.0,
            );
            let bar = make_bar(mtm, frame_top(bar_x, row_top + 2.0, 120.0, 6.0, height));
            root.addSubview(&bar);
            core_rows.push((core_label, bar));
        }

        // RAM section.
        add_icon(&icons.ram, 110.0);
        add_label(
            "RAM",
            &header_font,
            &label_color,
            NSTextAlignment::Left,
            LABEL_X,
            109.0,
            150.0,
            20.0,
        );
        let ram_value = add_label(
            "--",
            &value_font,
            &label_color,
            NSTextAlignment::Right,
            POPOVER_WIDTH - MARGIN - 150.0,
            108.5,
            150.0,
            20.0,
        );
        let ram_bar = make_bar(mtm, frame_top(MARGIN, 133.0, CONTENT_WIDTH, 8.0, height));
        root.addSubview(&ram_bar);
        let ram_line1 = add_label(
            "",
            &sub_font,
            &secondary,
            NSTextAlignment::Left,
            LABEL_X,
            149.0,
            LABEL_WIDTH,
            14.0,
        );
        let ram_line2 = add_label(
            "",
            &small_font,
            &secondary,
            NSTextAlignment::Left,
            LABEL_X,
            165.0,
            LABEL_WIDTH,
            14.0,
        );
        let ram_line3 = add_label(
            "",
            &small_font,
            &secondary,
            NSTextAlignment::Left,
            LABEL_X,
            181.0,
            LABEL_WIDTH,
            14.0,
        );

        // GPU section.
        add_icon(&icons.gpu, 204.0);
        add_label(
            "GPU",
            &header_font,
            &label_color,
            NSTextAlignment::Left,
            LABEL_X,
            203.0,
            150.0,
            20.0,
        );
        let gpu_value = add_label(
            "--",
            &value_font,
            &label_color,
            NSTextAlignment::Right,
            POPOVER_WIDTH - MARGIN - 150.0,
            202.5,
            150.0,
            20.0,
        );
        let gpu_line1 = add_label(
            "",
            &small_font,
            &secondary,
            NSTextAlignment::Left,
            LABEL_X,
            227.0,
            LABEL_WIDTH,
            14.0,
        );
        let gpu_line2 = add_label(
            "",
            &small_font,
            &secondary,
            NSTextAlignment::Left,
            LABEL_X,
            242.0,
            LABEL_WIDTH,
            14.0,
        );

        // Temperature section.
        add_icon(&icons.temp, 264.0);
        add_label(
            "Nhiệt độ",
            &header_font,
            &label_color,
            NSTextAlignment::Left,
            LABEL_X,
            263.0,
            150.0,
            20.0,
        );
        let temp_value = add_label(
            "--",
            &value_font,
            &label_color,
            NSTextAlignment::Right,
            POPOVER_WIDTH - MARGIN - 150.0,
            262.5,
            150.0,
            20.0,
        );
        let temp_sub = add_label(
            "",
            &small_font,
            &secondary,
            NSTextAlignment::Left,
            LABEL_X,
            286.0,
            LABEL_WIDTH,
            14.0,
        );
        let sensors = add_label(
            "",
            &tiny_font,
            &secondary,
            NSTextAlignment::Left,
            MARGIN,
            302.0,
            CONTENT_WIDTH,
            166.0,
        );

        // Footer: author credit + settings button.
        add_label(
            &format!("TaskView {} · {}", crate::app::VERSION, crate::app::AUTHOR),
            &tiny_font,
            &tertiary,
            NSTextAlignment::Left,
            MARGIN,
            474.0,
            200.0,
            14.0,
        );
        let settings_button = NSButton::new(mtm);
        settings_button.setTitle(&NSString::from_str("Cài đặt…"));
        settings_button.setBezelStyle(NSBezelStyle::Push);
        settings_button.setControlSize(NSControlSize::Small);
        // SAFETY: target implements openSettings:, selector is valid.
        unsafe {
            settings_button.setTarget(Some(target));
            settings_button.setAction(Some(sel!(openSettings:)));
        }
        settings_button.setFrame(frame_top(
            POPOVER_WIDTH - MARGIN - 86.0,
            469.0,
            86.0,
            24.0,
            height,
        ));
        root.addSubview(&settings_button);

        // Wrap in a view controller for NSPopover.
        // alloc/initWithNibName:bundle: with no nib loads an empty controller.
        let view_controller = objc2_app_kit::NSViewController::initWithNibName_bundle(
            objc2_app_kit::NSViewController::alloc(mtm),
            None,
            None,
        );
        view_controller.setView(&root);

        Self {
            view_controller,
            root,
            cpu_value,
            cpu_sub,
            core_rows,
            ram_value,
            ram_bar,
            ram_line1,
            ram_line2,
            ram_line3,
            gpu_value,
            gpu_line1,
            gpu_line2,
            temp_value,
            temp_sub,
            sensors,
        }
    }

    /// Refreshes every label and bar from the latest snapshot.
    pub fn update(&self, snapshot: &Snapshot, settings: &Settings) {
        // CPU
        if let Some(cpu) = &snapshot.cpu {
            set_label_text(&self.cpu_value, &render::cpu_value(snapshot));
            self.cpu_value
                .setTextColor(Some(&tier_color(tier_percent(cpu.total_pct, settings))));
            for (index, (label, bar)) in self.core_rows.iter().enumerate() {
                if index < cpu.per_core_pct.len() {
                    label.setHidden(false);
                    bar.setHidden(false);
                    set_label_text(label, &format!("C{}", index + 1));
                    bar.setDoubleValue(cpu.per_core_pct[index] as f64);
                } else {
                    label.setHidden(true);
                    bar.setHidden(true);
                }
            }
        } else {
            set_label_text(&self.cpu_value, "--");
            self.cpu_value
                .setTextColor(Some(&NSColor::secondaryLabelColor()));
            for (label, bar) in &self.core_rows {
                label.setHidden(true);
                bar.setHidden(true);
            }
        }
        set_label_text(&self.cpu_sub, &cpu_subline(snapshot));

        // RAM
        if let Some(mem) = &snapshot.memory {
            set_label_text(&self.ram_value, &format!("{:.0}%", mem.used_pct()));
            self.ram_value
                .setTextColor(Some(&tier_color(tier_memory(mem, settings))));
            self.ram_bar
                .setDoubleValue(mem.used_pct().clamp(0.0, 100.0) as f64);
            set_label_text(&self.ram_line1, &ram_usage_line(mem));
            set_label_text(&self.ram_line2, &ram_breakdown_line(mem));
            set_label_text(&self.ram_line3, &ram_swap_line(mem));
        } else {
            set_label_text(&self.ram_value, "--");
            self.ram_value
                .setTextColor(Some(&NSColor::secondaryLabelColor()));
            self.ram_bar.setDoubleValue(0.0);
            set_label_text(&self.ram_line1, "RAM không khả dụng");
            set_label_text(&self.ram_line2, "");
            set_label_text(&self.ram_line3, "");
        }

        // GPU
        if let Some(gpu) = &snapshot.gpu {
            set_label_text(&self.gpu_value, &format!("{:.0}%", gpu.utilization_pct));
            self.gpu_value.setTextColor(Some(&tier_color(tier_percent(
                gpu.utilization_pct,
                settings,
            ))));
            set_label_text(&self.gpu_line1, &gpu_detail_line(gpu));
            set_label_text(&self.gpu_line2, &gpu_device_line(gpu));
        } else {
            set_label_text(&self.gpu_value, "--");
            self.gpu_value
                .setTextColor(Some(&NSColor::secondaryLabelColor()));
            set_label_text(&self.gpu_line1, "GPU không khả dụng");
            set_label_text(&self.gpu_line2, "");
        }

        // Temperature
        if let Some(temps) = &snapshot.temps {
            set_label_text(&self.temp_value, &render::temp_value(snapshot));
            let tier = temps
                .cpu_avg_c
                .map_or(render::Tier::Normal, |avg| tier_temperature(avg, settings));
            self.temp_value.setTextColor(Some(&tier_color(tier)));
            set_label_text(&self.temp_sub, &temp_subline(temps));
            set_label_text(&self.sensors, &sensor_report(temps, 56));
        } else {
            set_label_text(&self.temp_value, "--");
            self.temp_value
                .setTextColor(Some(&NSColor::secondaryLabelColor()));
            set_label_text(&self.temp_sub, "Không đọc được cảm biến nhiệt độ");
            set_label_text(&self.sensors, "");
        }
    }
}

/// Settings window dimensions (points).
pub const SETTINGS_WIDTH: f64 = 400.0;
pub const SETTINGS_HEIGHT: f64 = 470.0;

/// Handles to every control in the settings window.
pub struct SettingsUi {
    pub window: Retained<NSPanel>,
    metric_switches: Vec<Retained<NSSwitch>>,
    style_popup: Retained<NSPopUpButton>,
    interval_popup: Retained<NSPopUpButton>,
    colorize_switch: Retained<NSSwitch>,
    login_switch: Retained<NSSwitch>,
    login_status: Retained<NSTextField>,
}

impl SettingsUi {
    /// Builds the settings window. `target` must implement the switch/popup
    /// actions and `closeSettings:`.
    pub fn new(
        mtm: MainThreadMarker,
        icons: &Icons,
        target: &AnyObject,
        settings: &Settings,
    ) -> Self {
        let width = SETTINGS_WIDTH;
        let height = SETTINGS_HEIGHT;
        let label_color = NSColor::labelColor();
        let secondary = NSColor::secondaryLabelColor();
        let tertiary = NSColor::tertiaryLabelColor();
        let title_font = semibold_font(15.0);
        let section_font = semibold_font(10.5);
        let row_font = medium_font(12.5);
        let sub_font = regular_font(10.5);
        let body_font = regular_font(12.5);

        // SAFETY: alloc/initWithFrame with a valid rect.
        let root = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, width, height));

        let add_label = |text: &str,
                         font: &NSFont,
                         color: &NSColor,
                         alignment: NSTextAlignment,
                         x: f64,
                         top: f64,
                         w: f64,
                         h: f64| {
            let label = make_label(
                mtm,
                text,
                frame_top(x, top, w, h, height),
                font,
                color,
                alignment,
            );
            root.addSubview(&label);
            label
        };
        let make_switch = |tag: isize,
                           on: bool,
                           action: objc2::runtime::Sel,
                           top: f64,
                           switch_h: f64|
         -> Retained<NSSwitch> {
            let switch = NSSwitch::new(mtm);
            switch.setFrame(frame_top(width - 20.0 - 38.0, top, 38.0, switch_h, height));
            switch.setTag(tag);
            switch.setState(if on {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            // SAFETY: target implements the passed selector.
            unsafe {
                switch.setTarget(Some(target));
                switch.setAction(Some(action));
            }
            root.addSubview(&switch);
            switch
        };

        add_label(
            "Cài đặt TaskView",
            &title_font,
            &label_color,
            NSTextAlignment::Left,
            20.0,
            18.0,
            width - 40.0,
            22.0,
        );
        add_label(
            format!(
                "Phiên bản {} · Tác giả {}",
                crate::app::VERSION,
                crate::app::AUTHOR
            )
            .as_str(),
            &sub_font,
            &secondary,
            NSTextAlignment::Left,
            20.0,
            42.0,
            width - 40.0,
            14.0,
        );

        // Section 1: metric visibility with per-metric icons.
        add_label(
            "HIỂN THỊ TRÊN THANH TRẠNG THÁI",
            &section_font,
            &secondary,
            NSTextAlignment::Left,
            20.0,
            66.0,
            width - 40.0,
            13.0,
        );
        let mut metric_switches = Vec::with_capacity(4);
        for (index, metric) in Metric::ALL.iter().enumerate() {
            let top = 86.0 + index as f64 * 36.0;
            let icon_view = make_icon_view(
                mtm,
                icons.for_metric(*metric),
                frame_top(20.0, top + 7.0, 16.0, 16.0, height),
            );
            root.addSubview(&icon_view);
            let _ = add_label(
                metric.title(),
                &row_font,
                &label_color,
                NSTextAlignment::Left,
                44.0,
                top + 1.0,
                270.0,
                16.0,
            );
            let _ = add_label(
                metric.subtitle(),
                &sub_font,
                &secondary,
                NSTextAlignment::Left,
                44.0,
                top + 17.0,
                270.0,
                13.0,
            );
            let switch = make_switch(
                index as isize,
                metric.enabled(settings),
                sel!(metricSwitchChanged:),
                top + 6.0,
                20.0,
            );
            metric_switches.push(switch);
        }

        // Section 2: display style, refresh interval, threshold colours.
        add_label(
            "KIỂU HIỂN THỊ & LÀM MỚI",
            &section_font,
            &secondary,
            NSTextAlignment::Left,
            20.0,
            238.0,
            width - 40.0,
            13.0,
        );

        let _ = add_label(
            "Kiểu hiển thị",
            &body_font,
            &label_color,
            NSTextAlignment::Left,
            20.0,
            261.0,
            190.0,
            18.0,
        );
        let style_popup = NSPopUpButton::new(mtm);
        style_popup.setFrame(frame_top(width - 20.0 - 160.0, 257.0, 160.0, 26.0, height));
        style_popup.addItemWithTitle(&NSString::from_str("Đầy đủ (CPU 12%)"));
        style_popup.addItemWithTitle(&NSString::from_str("Gọn (icon + số)"));
        style_popup.selectItemAtIndex(if settings.style == DisplayStyle::Compact {
            1
        } else {
            0
        });
        // SAFETY: target implements styleChanged:, selector is valid.
        unsafe {
            style_popup.setTarget(Some(target));
            style_popup.setAction(Some(sel!(styleChanged:)));
        }
        root.addSubview(&style_popup);

        let _ = add_label(
            "Làm mới mỗi",
            &body_font,
            &label_color,
            NSTextAlignment::Left,
            20.0,
            293.0,
            190.0,
            18.0,
        );
        let interval_popup = NSPopUpButton::new(mtm);
        interval_popup.setFrame(frame_top(width - 20.0 - 160.0, 289.0, 160.0, 26.0, height));
        for label in ["0.5 giây", "1 giây", "2 giây", "5 giây"] {
            interval_popup.addItemWithTitle(&NSString::from_str(label));
        }
        let selected_interval = REFRESH_CHOICES_MS
            .iter()
            .position(|&ms| ms == settings.refresh_ms)
            .unwrap_or(1);
        interval_popup.selectItemAtIndex(selected_interval as isize);
        // SAFETY: target implements intervalChanged:, selector is valid.
        unsafe {
            interval_popup.setTarget(Some(target));
            interval_popup.setAction(Some(sel!(intervalChanged:)));
        }
        root.addSubview(&interval_popup);

        let _ = add_label(
            "Tô màu theo ngưỡng",
            &body_font,
            &label_color,
            NSTextAlignment::Left,
            20.0,
            325.0,
            270.0,
            18.0,
        );
        let colorize_switch = make_switch(
            4,
            settings.colorize,
            sel!(colorizeSwitchChanged:),
            323.0,
            20.0,
        );

        // Section 3: launch at login.
        add_label(
            "HỆ THỐNG",
            &section_font,
            &secondary,
            NSTextAlignment::Left,
            20.0,
            356.0,
            width - 40.0,
            13.0,
        );
        let _ = add_label(
            "Khởi động cùng hệ thống",
            &body_font,
            &label_color,
            NSTextAlignment::Left,
            20.0,
            379.0,
            280.0,
            18.0,
        );
        let login_on = crate::app::launch::is_enabled();
        let login_switch = make_switch(5, login_on, sel!(loginSwitchChanged:), 376.0, 20.0);
        let login_status = add_label(
            crate::app::launch::status_text(),
            &sub_font,
            &secondary,
            NSTextAlignment::Left,
            20.0,
            402.0,
            width - 40.0,
            30.0,
        );

        // Footer.
        add_label(
            &format!("TaskView {} · {}", crate::app::VERSION, crate::app::AUTHOR),
            &sub_font,
            &tertiary,
            NSTextAlignment::Left,
            20.0,
            438.0,
            220.0,
            14.0,
        );
        let close_button = NSButton::new(mtm);
        close_button.setTitle(&NSString::from_str("Đóng"));
        close_button.setBezelStyle(NSBezelStyle::Push);
        // SAFETY: target implements closeSettings:, selector is valid.
        unsafe {
            close_button.setTarget(Some(target));
            close_button.setAction(Some(sel!(closeSettings:)));
        }
        close_button.setFrame(frame_top(width - 20.0 - 76.0, 432.0, 76.0, 26.0, height));
        root.addSubview(&close_button);

        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            rect(0.0, 0.0, width, height),
            style,
            NSBackingStoreType::Buffered,
            false,
        );
        panel.setTitle(&NSString::from_str("Cài đặt TaskView"));
        // SAFETY: keeping the panel alive while our ivars retain it; closing
        // only hides it so it can be reopened from the menu.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setContentView(Some(&root));
        panel.center();

        Self {
            window: panel,
            metric_switches,
            style_popup,
            interval_popup,
            colorize_switch,
            login_switch,
            login_status,
        }
    }

    /// Pushes the current settings + login-item state into the controls.
    pub fn sync(&self, settings: &Settings) {
        for (index, switch) in self.metric_switches.iter().enumerate() {
            let on = Metric::ALL[index].enabled(settings);
            switch.setState(if on {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
        }
        self.style_popup
            .selectItemAtIndex(if settings.style == DisplayStyle::Compact {
                1
            } else {
                0
            });
        let selected_interval = REFRESH_CHOICES_MS
            .iter()
            .position(|&ms| ms == settings.refresh_ms)
            .unwrap_or(1);
        self.interval_popup
            .selectItemAtIndex(selected_interval as isize);
        let colorize_on = settings.colorize;
        self.colorize_switch.setState(if colorize_on {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        let login_on = crate::app::launch::is_enabled();
        self.login_switch.setState(if login_on {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        set_label_text(&self.login_status, crate::app::launch::status_text());
    }

    /// Replaces the login item status line (used to show errors).
    pub fn set_login_status(&self, text: &str) {
        set_label_text(&self.login_status, text);
    }

    /// Updates only the login switch state (e.g. after an error).
    pub fn set_login_switch(&self, on: bool) {
        self.login_switch.setState(if on {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
    }
}
