//! His bubble on the Mac: a panel with AppKit's own text, field and buttons on a shape drawn here, which has a tail to him.

use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBezierPath, NSButton, NSColor, NSEvent, NSFont, NSFontWeightMedium, NSLineBreakMode, NSTextAlignment, NSTextField, NSTrackingArea, NSTrackingAreaOptions, NSView,
};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::{Hands, LEVEL, Panel};
use crate::app::{Bubble, CORNER, Spot, TAIL, Tail};

/// How wide his text gets, and the room around it.
const WIDE: CGFloat = 280.0;
const PAD: CGFloat = 14.0;
const GAP: CGFloat = 10.0;
/// The cross's square, and a button's height and the room beside its words.
const CROSS: CGFloat = 18.0;
const BUTTON: CGFloat = 27.0;
const BESIDE: CGFloat = 13.0;
/// The longest text shown, and the field's most lines: Pi has the rest.
const TEXT_LINES: CGFloat = 18.0;
const FIELD_LINES: CGFloat = 5.0;
const LINE: CGFloat = 17.0;

/// The bubble on the screen.
pub struct Shown {
    pub id: u32,
    pub panel: Retained<Panel>,
    pub field: Option<Retained<NSTextField>>,
    pub hovered: bool,
    /// Without the tail.
    pub size: NSSize,
    back: Retained<Back>,
    label: Option<Retained<NSTextField>>,
    cross: Retained<NSButton>,
    buttons: Vec<Retained<NSButton>>,
}

impl Shown {
    pub fn new(mtm: MainThreadMarker, bubble: &Bubble, hands: &Hands, draft: &str) -> Shown {
        let target: &AnyObject = hands.as_ref();
        let back = Back::new(mtm);
        let label = (!bubble.text.is_empty()).then(|| {
            let label = NSTextField::wrappingLabelWithString(&NSString::from_str(&bubble.text), mtm);
            label.setFont(Some(&NSFont::systemFontOfSize(14.0)));
            label.setSelectable(true);
            back.addSubview(&label);
            label
        });
        let field = bubble.hint.as_ref().map(|hint| {
            let field = NSTextField::textFieldWithString(&NSString::from_str(draft), mtm);
            field.setPlaceholderString(Some(&NSString::from_str(hint)));
            field.setFont(Some(&NSFont::systemFontOfSize(14.0)));
            field.setBordered(false);
            field.setDrawsBackground(false);
            field.setFocusRingType(objc2_app_kit::NSFocusRingType::None);
            field.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
            field.setMaximumNumberOfLines(FIELD_LINES as isize);
            if let Some(cell) = field.cell() {
                cell.setWraps(true);
                cell.setScrollable(false);
                cell.setSendsActionOnEndEditing(false);
            }
            unsafe { field.setDelegate(Some(ProtocolObject::from_ref(hands))) };
            back.addSubview(&field);
            field
        });
        let button = |title: &str, action| {
            let button = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(title), Some(target), Some(action), mtm) };
            button.setBordered(false);
            button.setFont(Some(&NSFont::systemFontOfSize_weight(13.0, unsafe { NSFontWeightMedium })));
            button.setAlignment(NSTextAlignment::Center);
            back.addSubview(&button);
            button
        };
        let buttons: Vec<_> = bubble
            .buttons
            .iter()
            .enumerate()
            .map(|(at, title)| {
                let button = button(title, sel!(chosen:));
                button.setTag(at as isize);
                let colour = if at == 0 { NSColor::whiteColor() } else { NSColor::labelColor() };
                button.setContentTintColor(Some(&colour));
                if at == 0 {
                    button.setKeyEquivalent(&NSString::from_str("\r"));
                }
                button
            })
            .collect();
        let cross = button("✕", sel!(closed:));
        cross.setFont(Some(&NSFont::systemFontOfSize(11.0)));
        cross.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        cross.setToolTip(Some(&NSString::from_str("Close")));

        let panel = Panel::new(mtm, NSSize::new(WIDE, WIDE), LEVEL + 1);
        panel.setHasShadow(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setContentView(Some(&back));
        let options = NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect;
        let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, options, Some(target), None) };
        back.addTrackingArea(&area);
        let mut shown = Shown { id: bubble.id, panel, field, hovered: false, size: NSSize::ZERO, back, label, cross, buttons };
        shown.lay_out();
        shown
    }

    /// Gives everything its place: the text and the cross, the field, the buttons.
    pub fn lay_out(&mut self) {
        let edge = CGFloat::from(TAIL);
        let (left, mut top) = (edge + PAD, edge + PAD);
        let tall = |field: &NSTextField, wide: CGFloat, lines: CGFloat| {
            let size = field.cell().map_or(NSSize::ZERO, |cell| cell.cellSizeForBounds(NSRect::new(NSPoint::ZERO, NSSize::new(wide, 10_000.0))));
            NSSize::new(size.width.ceil(), size.height.ceil().clamp(LINE, LINE * lines))
        };
        let words: Vec<CGFloat> = self.buttons.iter().map(|b| (b.intrinsicContentSize().width + BESIDE * 2.0).ceil()).collect();
        let row = words.iter().sum::<CGFloat>() + 8.0 * (words.len().max(1) - 1) as CGFloat;
        let text = self.label.as_ref().map(|label| tall(label, WIDE - CROSS - 4.0, TEXT_LINES));
        let wide = if self.field.is_some() { WIDE } else { (text.map_or(0.0, |t| t.width) + CROSS + 4.0).max(row).min(WIDE) };
        let mut boxes = Vec::new();

        self.cross.setFrame(place(left + wide - CROSS + 5.0, top - 5.0, CROSS, CROSS));
        if let (Some(label), Some(text)) = (&self.label, text) {
            label.setFrame(place(left - 2.0, top, text.width + 4.0, text.height));
            top += text.height + GAP;
        }
        if let Some(field) = &self.field {
            // Alone it shares its row with the cross.
            let wide = if self.label.is_some() { wide } else { wide - CROSS - 4.0 };
            let height = tall(field, wide - 16.0, FIELD_LINES).height;
            field.setFrame(place(left + 8.0, top + 5.0, wide - 16.0, height));
            boxes.push(Box { frame: place(left, top, wide, height + 10.0), kind: Kind::Field });
            top += height + 10.0 + GAP;
        }
        let stacked = row > wide;
        let mut x = left;
        for (at, (button, own)) in self.buttons.iter().zip(&words).enumerate() {
            let frame = place(x, top, if stacked { wide } else { *own }, BUTTON);
            button.setFrame(frame);
            boxes.push(Box { frame, kind: if at == 0 { Kind::First } else { Kind::Other } });
            if stacked || at + 1 == self.buttons.len() {
                top += BUTTON + if at + 1 == self.buttons.len() { GAP } else { 6.0 };
            } else {
                x += own + 8.0;
            }
        }
        self.size = NSSize::new(wide + PAD * 2.0, top - GAP + PAD - edge);
        self.back.ivars().boxes.replace(boxes);
        self.panel.setContentSize(NSSize::new(self.size.width + edge * 2.0, self.size.height + edge * 2.0));
        self.back.setNeedsDisplay(true);
        self.panel.invalidateShadow();
    }

    /// Puts it where the shared part says; `height` is the main screen's.
    pub fn put(&self, spot: Spot, height: f32) {
        let at = |v: f32| CGFloat::from(v.round());
        self.panel.setFrameTopLeftPoint(NSPoint::new(at(spot.at.x) - CGFloat::from(TAIL), at(height - spot.at.y) + CGFloat::from(TAIL)));
        let tail = match spot.tail {
            Tail::Top(v) => Tail::Top(v.round()),
            Tail::Bottom(v) => Tail::Bottom(v.round()),
            Tail::Left(v) => Tail::Left(v.round()),
            Tail::Right(v) => Tail::Right(v.round()),
        };
        if self.back.ivars().tail.replace(Some(tail)) != Some(tail) {
            self.back.setNeedsDisplay(true);
            self.panel.invalidateShadow();
        }
    }
}

fn place(x: CGFloat, y: CGFloat, width: CGFloat, height: CGFloat) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

/// Something drawn below a control.
struct Box {
    frame: NSRect,
    kind: Kind,
}

enum Kind {
    Field,
    First,
    Other,
}

#[derive(Default)]
struct Drawn {
    tail: Cell<Option<Tail>>,
    boxes: RefCell<Vec<Box>>,
}

define_class!(
    /// The bubble's shape; its places count down from the top.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "CreatureBubble"]
    #[ivars = Drawn]
    struct Back;

    impl Back {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _dirty: NSRect) {
            let shape = self.shape();
            NSColor::windowBackgroundColor().setFill();
            shape.fill();
            NSColor::separatorColor().setStroke();
            shape.setLineWidth(0.5);
            shape.stroke();
            for Box { frame, kind } in self.ivars().boxes.borrow().iter() {
                match kind {
                    Kind::Field => NSColor::textBackgroundColor(),
                    Kind::First => NSColor::controlAccentColor(),
                    Kind::Other => NSColor::quaternaryLabelColor(),
                }
                .setFill();
                let inner = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(*frame, 8.0, 8.0);
                inner.fill();
                if let Kind::Field = kind {
                    inner.setLineWidth(0.5);
                    inner.stroke();
                }
            }
        }
    }
);

impl Back {
    fn new(mtm: MainThreadMarker) -> Retained<Back> {
        let this = Back::alloc(mtm).set_ivars(Drawn::default());
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }

    fn shape(&self) -> Retained<NSBezierPath> {
        let edge = CGFloat::from(TAIL);
        let all = self.bounds().size;
        let (left, top, right, bottom) = (edge, edge, all.width - edge, all.height - edge);
        let round = CGFloat::from(CORNER);
        let path = NSBezierPath::bezierPath();
        let line = |x: CGFloat, y: CGFloat| path.lineToPoint(NSPoint::new(x, y));
        let corner = |x: CGFloat, y: CGFloat, to_x: CGFloat, to_y: CGFloat| path.appendBezierPathWithArcFromPoint_toPoint_radius(NSPoint::new(x, y), NSPoint::new(to_x, to_y), round);
        let half = edge * 0.9;
        path.moveToPoint(NSPoint::new(left + round, top));
        let tail = self.ivars().tail.get();
        if let Some(Tail::Top(at)) = tail {
            let x = left + CGFloat::from(at);
            line(x - half, top);
            line(x, top - edge + 1.0);
            line(x + half, top);
        }
        corner(right, top, right, bottom);
        if let Some(Tail::Right(at)) = tail {
            let y = top + CGFloat::from(at);
            line(right, y - half);
            line(right + edge - 1.0, y);
            line(right, y + half);
        }
        corner(right, bottom, left, bottom);
        if let Some(Tail::Bottom(at)) = tail {
            let x = left + CGFloat::from(at);
            line(x + half, bottom);
            line(x, bottom + edge - 1.0);
            line(x - half, bottom);
        }
        corner(left, bottom, left, top);
        if let Some(Tail::Left(at)) = tail {
            let y = top + CGFloat::from(at);
            line(left, y + half);
            line(left - edge + 1.0, y);
            line(left, y - half);
        }
        corner(left, top, right, top);
        path.closePath();
        path
    }
}
