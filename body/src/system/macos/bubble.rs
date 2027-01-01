//! His bubble on the Mac: a panel with AppKit's own text, field and buttons on a shape drawn here, which has a tail to him.

use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSAppearanceCustomization, NSBezierPath, NSButton, NSColor, NSEvent, NSFont, NSFontWeightMedium, NSImage, NSScrollView, NSLineBreakMode, NSTextAlignment, NSTextField, NSTrackingArea, NSTrackingAreaOptions, NSView,
};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::{Hands, LEVEL, Panel};
use crate::app::{Bubble, CORNER, Spot, TAIL, Tail};
use crate::composer::{Button, Sign};
use crate::icons::{Icon, Phase, SIDE};

/// How wide his text gets, and the room around it.
const WIDE: CGFloat = 280.0;
const PAD: CGFloat = 14.0;
const GAP: CGFloat = 10.0;
/// A button's height and the room beside its words.
const BUTTON: CGFloat = 27.0;
const BESIDE: CGFloat = 13.0;
/// So many lines of his words are in view, more are scrolled to; and so many lines the field has at most.
const TEXT_LINES: CGFloat = 18.0;
const MANY: CGFloat = 1000.0;
const FIELD_LINES: CGFloat = 5.0;
const LINE: CGFloat = 17.0;

/// A round button of the composer, and how far it stays from the composer's edge.
const ROUND: CGFloat = 30.0;
const INNER: CGFloat = 10.0;
/// What the person said is no wider than that.
const MINE: CGFloat = 240.0;

/// The most buttons a composer has, and the most lines of what he does on the side.
const MOST: usize = 4;
const ASIDES: usize = 4;
/// The height of such a line, and its button's square.
const ASIDE: CGFloat = 22.0;

/// The bubble on the screen.
pub struct Shown {
    pub id: u32,
    pub panel: Retained<Panel>,
    pub field: Option<Retained<NSTextField>>,
    pub hovered: bool,
    /// Without the tail.
    pub size: NSSize,
    back: Retained<Back>,
    mine: Retained<NSTextField>,
    label: Retained<NSTextField>,
    /// His words scroll in it when there are many.
    scroll: Retained<NSScrollView>,
    buttons: Vec<Retained<NSButton>>,
    /// The composer's: always the same few, hidden where there are fewer.
    composer: Vec<Retained<NSButton>>,
    signs: Vec<Sign>,
    /// What he does on the side: always the same few lines with their buttons, hidden where there are fewer.
    asides: Vec<(Retained<NSTextField>, Retained<NSButton>)>,
    dark: bool,
    now: Bubble,
}

impl Shown {
    pub fn new(mtm: MainThreadMarker, bubble: &Bubble, hands: &Hands, dark: bool) -> Shown {
        let target: &AnyObject = hands.as_ref();
        let back = Back::new(mtm);
        let label = || {
            let label = NSTextField::wrappingLabelWithString(&NSString::new(), mtm);
            label.setFont(Some(&NSFont::systemFontOfSize(14.0)));
            label.setSelectable(true);
            back.addSubview(&label);
            label
        };
        let (mine, words) = (label(), label());
        let scroll = NSScrollView::new(mtm);
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDocumentView(Some(&words));
        back.addSubview(&scroll);
        let field = bubble.hint.as_ref().map(|_| {
            let field = NSTextField::textFieldWithString(&NSString::from_str(&bubble.draft), mtm);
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
        let composer = (0..if field.is_some() { MOST } else { 0 })
            .map(|at| {
                let round = button("", sel!(composes:));
                round.setTag(at as isize);
                round.setHidden(true);
                round
            })
            .collect();

        let asides = (0..ASIDES)
            .map(|at| {
                let line = NSTextField::labelWithString(&NSString::new(), mtm);
                line.setFont(Some(&NSFont::systemFontOfSize(13.0)));
                line.setTextColor(Some(&NSColor::secondaryLabelColor()));
                line.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
                back.addSubview(&line);
                let stop = button("", sel!(stops:));
                stop.setTag(at as isize);
                stop.setImage(picture(Icon::Stop, if dark { 0xa0a0a0 } else { 0x707070 }, 0.0).as_deref());
                let title = NSString::from_str("Stop this");
                stop.setToolTip(Some(&title));
                stop.setAccessibilityLabel(Some(&title));
                (line, stop)
            })
            .collect();

        let panel = Panel::new(mtm, NSSize::new(WIDE, WIDE), LEVEL + 1);
        panel.setHasShadow(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setAllowsToolTipsWhenApplicationIsInactive(true);
        panel.setContentView(Some(&back));
        let options = NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect;
        let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, options, Some(target), None) };
        back.addTrackingArea(&area);
        let mut shown = Shown { id: bubble.id, panel, field, hovered: false, size: NSSize::ZERO, back, mine, label: words, scroll, buttons, composer, signs: Vec::new(), asides, dark, now: bubble.clone() };
        shown.fill();
        shown
    }

    /// What stands in it is another now; what somebody writes, and where he is in it, stays.
    pub fn update(&mut self, bubble: &Bubble) {
        if self.now == *bubble {
            return;
        }
        if let Some(field) = self.field.as_ref().filter(|_| self.now.drafted != bubble.drafted) {
            let text = NSString::from_str(&bubble.draft);
            // While somebody writes, the text is the editor's.
            match field.currentEditor() {
                Some(editor) => editor.setString(&text),
                None => field.setStringValue(&text),
            }
        }
        // New words stay in view while he writes, unless somebody reads further up; another text begins at its top.
        let grows = !self.now.text.is_empty() && bubble.text.starts_with(&self.now.text);
        let seen = self.scroll.documentVisibleRect();
        let is_last = seen.origin.y + seen.size.height >= self.label.frame().size.height - LINE;
        self.now = bubble.clone();
        self.fill();
        let high = (self.label.frame().size.height - self.scroll.frame().size.height).max(0.0);
        let to = if !grows { 0.0 } else if is_last { high } else { seen.origin.y.min(high) };
        self.scroll.contentView().scrollToPoint(NSPoint::new(0.0, to));
        self.scroll.reflectScrolledClipView(&self.scroll.contentView());
    }

    /// The button at `tag` of the composer.
    pub fn button(&self, tag: isize) -> Option<Button> {
        self.signs.get(usize::try_from(tag).ok()?).map(|sign| sign.0)
    }

    /// What stands in the field.
    pub fn written(&self) -> String {
        self.field.as_ref().map(|field| field.stringValue().to_string()).unwrap_or_default()
    }

    /// Puts everything in that `now` says.
    fn fill(&mut self) {
        let Bubble { mine, text, thinks, hint, .. } = &self.now;
        let waits = *thinks && text.is_empty();
        for (label, text) in [(&self.mine, mine.as_str()), (&self.label, if waits { "Thinking…" } else { text })] {
            if label.stringValue().to_string() != text {
                label.setStringValue(&NSString::from_str(text));
            }
            label.setHidden(text.is_empty());
        }
        let colour = if waits { NSColor::secondaryLabelColor() } else { NSColor::labelColor() };
        self.label.setTextColor(Some(&colour));
        if let (Some(field), Some(hint)) = (&self.field, hint) {
            field.setPlaceholderString(Some(&NSString::from_str(hint)));
        }
        let all = &self.now.asides;
        for (at, (line, stop)) in self.asides.iter().enumerate() {
            let text = match all.get(at) {
                // The last line counts what has no line of its own.
                Some(_) if at + 1 == ASIDES && all.len() > ASIDES => format!("and {} more", all.len() - at),
                Some((_, text)) => text.clone(),
                None => String::new(),
            };
            line.setHidden(text.is_empty());
            stop.setHidden(text.is_empty() || at + 1 == ASIDES && all.len() > ASIDES);
            line.setStringValue(&NSString::from_str(&text));
        }
        self.sign();
        self.lay_out();
    }

    /// What the button at `tag` beside a line stops.
    pub fn aside(&self, tag: isize) -> Option<String> {
        self.now.asides.get(usize::try_from(tag).ok()?).map(|(id, _)| id.clone())
    }

    /// Gives the composer's buttons their signs; `Send` waits for something to send.
    pub fn sign(&mut self) {
        let signs = if self.field.is_some() { self.now.composer.signs(!self.written().trim().is_empty()) } else { Vec::new() };
        if signs == self.signs {
            return;
        }
        for (at, button) in self.composer.iter().enumerate() {
            button.setHidden(at >= signs.len());
            if let Some((_, icon, tone, title)) = signs.get(at) {
                button.setImage(picture(*icon, tone.colour(self.dark), 0.0).as_deref());
                let title = NSString::from_str(title);
                button.setToolTip(Some(&title));
                button.setAccessibilityLabel(Some(&title));
            }
        }
        self.signs = signs;
    }

    /// The composer's light as it is `time` seconds after the program began.
    pub fn shine(&self, time: f32) {
        for ((_, icon, ..), button) in self.signs.iter().zip(&self.composer) {
            if matches!(icon, Icon::Orb(phase) if *phase != Phase::Listening) {
                button.setImage(picture(*icon, 0, time).as_deref());
            }
        }
    }

    /// Gives everything its place: what the person said, his words, the buttons of a question, the composer.
    pub fn lay_out(&mut self) {
        let edge = CGFloat::from(TAIL);
        let (left, mut top) = (edge + PAD, edge + PAD);
        let tall = |field: &NSTextField, wide: CGFloat, lines: CGFloat| {
            let size = field.cell().map_or(NSSize::ZERO, |cell| cell.cellSizeForBounds(NSRect::new(NSPoint::ZERO, NSSize::new(wide, 10_000.0))));
            NSSize::new(size.width.ceil(), size.height.ceil().clamp(LINE, LINE * lines))
        };
        let words: Vec<CGFloat> = self.buttons.iter().map(|b| (b.intrinsicContentSize().width + BESIDE * 2.0).ceil()).collect();
        let row = words.iter().sum::<CGFloat>() + 8.0 * (words.len().max(1) - 1) as CGFloat;
        let text = (!self.label.isHidden()).then(|| tall(&self.label, WIDE, MANY));
        let wide = if self.field.is_some() || !self.now.asides.is_empty() { WIDE } else { text.map_or(0.0, |t| t.width).max(row).min(WIDE) };
        let mut boxes = Vec::new();

        if let Some(mine) = Some(&self.mine).filter(|mine| !mine.isHidden()) {
            let size = tall(mine, MINE - INNER * 2.0, TEXT_LINES);
            let frame = place(left + wide - size.width - INNER * 2.0 - 4.0, top, size.width + INNER * 2.0 + 4.0, size.height + 14.0);
            mine.setFrame(place(frame.origin.x + INNER, top + 7.0, size.width + 4.0, size.height));
            boxes.push(Box { frame, kind: Kind::Mine });
            top += frame.size.height + GAP;
        }
        self.scroll.setHidden(text.is_none());
        if let Some(text) = text {
            let high = text.height.min(LINE * TEXT_LINES);
            self.scroll.setFrame(place(left - 2.0, top, wide + 4.0, high));
            self.label.setFrame(place(0.0, 0.0, text.width.max(1.0) + 4.0, text.height));
            top += high + GAP;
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
        for (line, stop) in self.asides.iter().filter(|(line, _)| !line.isHidden()) {
            let room = if stop.isHidden() { 0.0 } else { ASIDE };
            line.setFrame(place(left - 2.0, top + 2.0, wide - room, ASIDE - 4.0));
            stop.setFrame(place(left + wide - ASIDE, top, ASIDE, ASIDE));
            top += ASIDE;
        }
        if !self.now.asides.is_empty() {
            top += GAP - 4.0;
        }
        if let Some(field) = &self.field {
            let height = tall(field, wide - INNER * 2.0, FIELD_LINES).height;
            field.setFrame(place(left + INNER - 2.0, top + INNER, wide - INNER * 2.0 + 4.0, height));
            let below = top + INNER + height + 4.0;
            let mut x = left + wide - 4.0;
            for button in self.composer[..self.signs.len()].iter().rev() {
                x -= ROUND;
                button.setFrame(place(x, below, ROUND, ROUND));
            }
            boxes.push(Box { frame: place(left, top, wide, below + ROUND + 4.0 - top), kind: Kind::Field });
            top = below + ROUND + 4.0 + GAP;
        }
        self.size = NSSize::new(wide + PAD * 2.0, top - GAP + PAD - edge);
        self.back.ivars().boxes.replace(boxes);
        self.panel.setContentSize(NSSize::new(self.size.width + edge * 2.0, self.size.height + edge * 2.0));
        self.back.setNeedsDisplay(true);
        self.panel.invalidateShadow();
    }

    /// Writes it as a picture to `file`, twice as large, without ever showing it.
    #[cfg(feature = "pictures")]
    pub fn write(&self, file: &str, tail: Tail, dark: bool) {
        use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageFileType};
        let name = unsafe { if dark { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua } };
        self.panel.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        self.back.ivars().tail.replace(Some(tail));
        let all = self.back.bounds();
        let Some(picture) = self.back.bitmapImageRepForCachingDisplayInRect(all) else { return };
        self.back.cacheDisplayInRect_toBitmapImageRep(all, &picture);
        let png = unsafe { picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &objc2_foundation::NSDictionary::new()) };
        if let Some(png) = png {
            png.writeToFile_atomically(&NSString::from_str(file), true);
        }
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

/// A sign as AppKit shows it, sharp on every screen.
fn picture(icon: Icon, colour: u32, time: f32) -> Option<Retained<NSImage>> {
    let side = (SIDE * 3.0) as usize;
    let image = super::image(side, side, icon.draw(side, colour, time))?;
    Some(NSImage::initWithCGImage_size(NSImage::alloc(), &image, NSSize::new(SIDE.into(), SIDE.into())))
}

/// Something drawn below a control.
struct Box {
    frame: NSRect,
    kind: Kind,
}

enum Kind {
    Mine,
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
                    Kind::Mine | Kind::Field => grey(self),
                    Kind::First => NSColor::controlAccentColor(),
                    Kind::Other => NSColor::quaternaryLabelColor(),
                }
                .setFill();
                let inner = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(*frame, if matches!(kind, Kind::Mine | Kind::Field) { 4.0 } else { 8.0 }, if matches!(kind, Kind::Mine | Kind::Field) { 4.0 } else { 8.0 });
                inner.fill();
                if let Kind::Field = kind {
                    inner.setLineWidth(0.5);
                    inner.stroke();
                }
            }
        }
    }
);

/// The grey of Pi's composer and of what a person wrote.
fn grey(view: &Back) -> Retained<NSColor> {
    let white = if is_dark(view) { 0.24 } else { 0.933 };
    NSColor::colorWithSRGBRed_green_blue_alpha(white, white, white, 1.0)
}

/// Whether the system is set to dark.
pub fn is_dark(view: &NSView) -> bool {
    view.effectiveAppearance().name().to_string().contains("Dark")
}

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
