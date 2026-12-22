//! Builds the attributed menu bar title: one template icon + value per metric.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, msg_send};
use objc2_app_kit::{
    NSAttachmentAttributeName, NSColor, NSFont, NSFontAttributeName, NSFontWeightMedium,
    NSForegroundColorAttributeName, NSTextAttachment,
};
use objc2_foundation::{NSAttributedString, NSMutableAttributedString, NSRange, NSString};

use crate::app::icons::{ICON_POINT_SIZE, TintedIcons};
use crate::app::render::StatusModel;
use crate::app::ui::{mono_font, nsstring, obj_ref, rect, tier_color};

/// Font size used on the menu bar.
const STATUS_FONT_SIZE: f64 = 12.5;
/// Baseline offset so a 16 pt icon is optically centred against the text.
const ICON_BASELINE_Y: f64 = -3.5;

/// Renders the status bar title for `model`. Icons are template images so the
/// system tints them for light/dark menu bars.
pub fn build_status_title(
    _mtm: MainThreadMarker,
    icons: &TintedIcons,
    model: &StatusModel,
) -> Retained<NSAttributedString> {
    let result = NSMutableAttributedString::new();
    // SAFETY: NSFontWeightMedium is an AppKit constant.
    let font = mono_font(STATUS_FONT_SIZE, unsafe { NSFontWeightMedium });

    for (index, segment) in model.segments.iter().enumerate() {
        if index > 0 {
            append_text(&result, "  ", &font, &NSColor::labelColor());
        }
        let color = tier_color(segment.tier);

        let icon_piece = new_mutable("\u{FFFC}");
        let attachment = NSTextAttachment::new();
        attachment.setImage(Some(icons.for_metric(segment.metric)));
        attachment.setBounds(rect(0.0, ICON_BASELINE_Y, ICON_POINT_SIZE, ICON_POINT_SIZE));
        // SAFETY: NSAttachmentAttributeName is the AppKit attachment key.
        unsafe {
            add_attribute(
                &icon_piece,
                NSAttachmentAttributeName,
                obj_ref(&*attachment),
                NSRange::new(0, 1),
            );
        }
        result.appendAttributedString(&icon_piece);

        let text = format!(" {}", segment.text);
        append_text(&result, &text, &font, &color);
    }

    result.into_super()
}

fn new_mutable(text: &str) -> Retained<NSMutableAttributedString> {
    // SAFETY: alloc/initWithString: with a valid NSString.
    NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &nsstring(text))
}

fn append_text(target: &NSMutableAttributedString, text: &str, font: &NSFont, color: &NSColor) {
    let piece = new_mutable(text);
    let length = text.encode_utf16().count();
    let range = NSRange::new(0, length);
    // SAFETY: both keys are AppKit's standard attributed string keys.
    unsafe {
        add_attribute(&piece, NSFontAttributeName, obj_ref(&*font), range);
        add_attribute(
            &piece,
            NSForegroundColorAttributeName,
            obj_ref(&*color),
            range,
        );
    }
    target.appendAttributedString(&piece);
}

fn add_attribute(
    target: &NSMutableAttributedString,
    key: &NSString,
    value: &AnyObject,
    range: NSRange,
) {
    // SAFETY: NSAttributedString accepts any attribute value object; keys are
    // the AppKit attribute name constants used by the system.
    let _: () = unsafe { msg_send![target, addAttribute: key, value: value, range: range] };
}
