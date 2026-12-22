//! Small AppKit construction helpers shared by the popover and settings window.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSColor, NSFont, NSFontWeight, NSFontWeightMedium, NSFontWeightRegular, NSFontWeightSemibold,
    NSImageView, NSLayoutAttribute, NSProgressIndicator, NSProgressIndicatorStyle, NSStackView,
    NSTextAlignment, NSTextField, NSUserInterfaceLayoutOrientation,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use crate::app::render::Tier;

/// Reinterprets any Objective-C object reference as `&AnyObject` (same layout).
pub fn obj_ref<T>(object: &T) -> &AnyObject {
    // SAFETY: all Objective-C class instances share the `AnyObject` layout.
    unsafe { &*(object as *const T as *const AnyObject) }
}

pub fn nsstring(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

pub fn system_font(size: f64, weight: NSFontWeight) -> Retained<NSFont> {
    NSFont::systemFontOfSize_weight(size, weight)
}

pub fn mono_font(size: f64, weight: NSFontWeight) -> Retained<NSFont> {
    NSFont::monospacedDigitSystemFontOfSize_weight(size, weight)
}

pub fn regular_font(size: f64) -> Retained<NSFont> {
    // SAFETY: NSFontWeightRegular is an AppKit constant.
    system_font(size, unsafe { NSFontWeightRegular })
}

pub fn medium_font(size: f64) -> Retained<NSFont> {
    // SAFETY: NSFontWeightMedium is an AppKit constant.
    system_font(size, unsafe { NSFontWeightMedium })
}

pub fn semibold_font(size: f64) -> Retained<NSFont> {
    // SAFETY: NSFontWeightSemibold is an AppKit constant.
    system_font(size, unsafe { NSFontWeightSemibold })
}

pub fn mono_regular(size: f64) -> Retained<NSFont> {
    // SAFETY: NSFontWeightRegular is an AppKit constant.
    mono_font(size, unsafe { NSFontWeightRegular })
}

pub fn mono_semibold(size: f64) -> Retained<NSFont> {
    // SAFETY: NSFontWeightSemibold is an AppKit constant.
    mono_font(size, unsafe { NSFontWeightSemibold })
}

/// Creates a non-editable, non-selectable label with a fixed frame.
pub fn make_label(
    mtm: MainThreadMarker,
    text: &str,
    frame: NSRect,
    font: &NSFont,
    color: &NSColor,
    alignment: NSTextAlignment,
) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&nsstring(text), mtm);
    label.setFrame(frame);
    label.setFont(Some(font));
    label.setTextColor(Some(color));
    label.setAlignment(alignment);
    label.setSelectable(false);
    label.setMaximumNumberOfLines(0);
    label
}

/// Updates a label only when the text actually changed.
pub fn set_label_text(label: &NSTextField, text: &str) {
    if label.stringValue().to_string() != text {
        label.setStringValue(&nsstring(text));
    }
}

/// Creates a template image view tinted with the label colour.
pub fn make_icon_view(
    mtm: MainThreadMarker,
    image: &objc2_app_kit::NSImage,
    frame: NSRect,
) -> Retained<NSImageView> {
    let view = NSImageView::new(mtm);
    view.setFrame(frame);
    view.setImage(Some(image));
    view.setContentTintColor(Some(&NSColor::labelColor()));
    view
}

/// Creates a horizontal bar style progress indicator in the given frame.
pub fn make_bar(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSProgressIndicator> {
    let bar = NSProgressIndicator::new(mtm);
    bar.setStyle(NSProgressIndicatorStyle::Bar);
    bar.setIndeterminate(false);
    bar.setMinValue(0.0);
    bar.setMaxValue(100.0);
    bar.setDoubleValue(0.0);
    bar.setDisplayedWhenStopped(true);
    bar.setFrame(frame);
    bar
}

/// Tier colour: label colour for normal, orange for warning, red for critical.
pub fn tier_color(tier: Tier) -> Retained<NSColor> {
    match tier {
        Tier::Normal => NSColor::labelColor(),
        Tier::Warn => NSColor::systemOrangeColor(),
        Tier::Crit => NSColor::systemRedColor(),
    }
}

/// Vertical stack view with leading alignment and the given spacing.
pub fn make_vstack(mtm: MainThreadMarker, spacing: f64) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack.setSpacing(spacing);
    stack.setDetachesHiddenViews(true);
    stack
}

/// Builds a rect from origin/size components.
pub fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

/// Frame helper for top-down layout inside a non-flipped container.
pub fn frame_top(x: f64, top: f64, width: f64, height: f64, container_height: f64) -> NSRect {
    rect(x, container_height - top - height, width, height)
}

pub fn size(width: f64, height: f64) -> NSSize {
    NSSize::new(width, height)
}
