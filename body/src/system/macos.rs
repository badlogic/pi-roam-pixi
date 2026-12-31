//! macOS: a panel for his body, whose layer shows the painter's picture, and one for his bubble, made of AppKit's own text,
//! field and buttons. Neither ever makes this program the one in front. Everything runs on the main thread.

use std::cell::RefCell;
use std::process::exit;
use std::time::{Duration, Instant};

use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSButton, NSColor, NSControlTextEditingDelegate, NSEvent, NSFont, NSLayoutAttribute, NSPanel, NSScreen, NSStackView,
    NSTextField, NSTextFieldDelegate, NSTrackingArea, NSTrackingAreaOptions, NSUserInterfaceLayoutOrientation, NSView, NSWindowCollectionBehavior, NSWindowDelegate, NSWindowOcclusionState,
    NSWindowStyleMask,
};
use objc2_core_foundation::{CFArray, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGFloat, CGRect};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo, CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo,
    CGWindowListOption, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName, kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};
use objc2_foundation::{NSEdgeInsets, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::{CALayer, CATransaction};

use crate::app::{App, Bubble};
use crate::paint::Painter;
use crate::pose::{CANVAS, meshes};
use crate::wire::{self, Heard, REQUEST};
use crate::world::{Point, Rect, Screen, Window, World, point, rect};

/// Over the windows of programs, under menus (`NSFloatingWindowLevel`); his bubble is over him.
const LEVEL: isize = 3;
/// How wide the text in his bubble gets, and how many lines: Pi has the rest.
const TEXT: CGFloat = 290.0;
const LINES: isize = 16;
/// How long the list of screens is believed.
const SCREENS: Duration = Duration::from_secs(1);

thread_local! {
    static HERE: RefCell<Option<Here>> = const { RefCell::new(None) };
}

struct Here {
    app: App,
    world: World,
    painter: Painter,
    /// Pixels to a point where he is.
    scale: f32,
    body: Retained<Panel>,
    layer: Retained<CALayer>,
    hands: Retained<Hands>,
    bubble: Option<Shown>,
    before: Instant,
    screens_at: Option<Instant>,
    /// The main screen's height: AppKit counts up from its bottom, everything else down from its top.
    height: f32,
    /// Counts the frames, so only the last timer set makes one.
    round: u64,
}

/// The bubble on the screen.
struct Shown {
    id: u32,
    panel: Retained<Panel>,
    field: Option<Retained<NSTextField>>,
    size: NSSize,
    hovered: bool,
}

pub fn run(app: App) -> ! {
    let mtm = MainThreadMarker::new().expect("called by main");
    let program = NSApplication::sharedApplication(mtm);
    program.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let hands = Hands::new(mtm);
    let side = CGFloat::from(CANVAS);
    let body = Panel::new(mtm, NSSize::new(side, side), LEVEL);
    body.setDelegate(Some(ProtocolObject::from_ref(&*hands)));
    let view: Retained<BodyView> = unsafe { msg_send![BodyView::alloc(mtm), initWithFrame: NSRect::new(NSPoint::ZERO, NSSize::new(side, side))] };
    let layer = CALayer::new();
    view.setLayer(Some(&layer));
    view.setWantsLayer(true);
    body.setContentView(Some(&view));
    // Shown from the start, still empty: whether it can be seen is how he knows that he can (`seen`).
    body.orderFrontRegardless();
    HERE.with_borrow_mut(|here| {
        *here = Some(Here {
            app,
            world: World::default(),
            painter: Painter::new(meshes(), 2.0),
            scale: 2.0,
            body,
            layer,
            hands,
            bubble: None,
            before: Instant::now(),
            screens_at: None,
            height: 0.0,
            round: 0,
        });
    });
    wire::listen(|heard| {
        DispatchQueue::main().exec_async(move || match heard {
            Heard::Message(REQUEST, id, body) => act(|here| here.app.asked(id, &body, &here.world)),
            Heard::Message(..) => {}
            Heard::End => exit(0),
        });
    });
    DispatchQueue::main().exec_async(live);
    program.run();
    exit(0);
}

/// Does something to him, then shows what came of it.
fn act(what: impl FnOnce(&mut Here)) {
    // AppKit may call from inside a call of ours: then the frame under way shows it, or the next.
    let done = HERE.with(|here| here.try_borrow_mut().is_ok_and(|mut here| here.as_mut().map(what).is_some()));
    if done {
        live();
    }
}

/// One frame, and the timer for the next.
fn live() {
    let next = HERE.with(|here| {
        let mut here = here.try_borrow_mut().ok()?;
        let here = here.as_mut()?;
        let seconds = here.frame();
        here.round += 1;
        Some((here.round, seconds))
    });
    let Some((round, seconds)) = next else { return };
    let when = DispatchTime::try_from(Duration::from_secs_f32(seconds)).unwrap_or(DispatchTime::NOW);
    let _ = DispatchQueue::main().after(when, move || {
        let last = HERE.with(|here| here.try_borrow().is_ok_and(|here| here.as_ref().is_some_and(|here| here.round == round)));
        if last {
            live();
        }
    });
}

impl Here {
    fn frame(&mut self) -> f32 {
        let mtm = MainThreadMarker::from(&*self.body);
        self.look(mtm);
        let now = Instant::now();
        let seconds = (now - self.before).as_secs_f32();
        self.before = now;
        let frame = self.app.frame(seconds, &self.world);
        let next = frame.next;
        if let Some(at) = frame.at {
            let snapped = |v: f32| CGFloat::from((v * self.scale).round() / self.scale);
            self.body.setFrameTopLeftPoint(NSPoint::new(snapped(at.x), snapped(self.height - at.y)));
        }
        if let Some(parts) = frame.parts {
            self.painter.paint(parts);
            show(&self.layer, &self.painter, self.scale);
        } else if frame.at.is_none() {
            // Out of sight he keeps no picture, and is drawn anew once he is seen.
            unsafe { self.layer.setContents(None) };
        }
        let bubble = frame.bubble.cloned();
        self.speak(mtm, bubble.as_ref());
        for said in self.app.said() {
            if wire::tell(&mut std::io::stdout().lock(), &said).is_err() {
                exit(0);
            }
        }
        next
    }

    /// Makes the world as it is now.
    fn look(&mut self, mtm: MainThreadMarker) {
        if self.screens_at.is_none_or(|at| at.elapsed() > SCREENS) {
            self.screens_at = Some(Instant::now());
            let screens = NSScreen::screens(mtm);
            self.height = screens.firstObject().map_or(0.0, |main| main.frame().size.height as f32);
            self.world.screens = screens.iter().map(|s| Screen { frame: self.down(s.frame()), work: self.down(s.visibleFrame()), unit: 1.0 }).collect();
            let scale = self.body.screen().map_or(2.0, |s| s.backingScaleFactor() as f32);
            if scale != self.scale {
                self.scale = scale;
                self.painter = Painter::new(meshes(), scale);
            }
        }
        self.world.pointer = self.pointer();
        self.world.hidden = !self.seen();
        self.world.windows = if self.world.hidden { Vec::new() } else { windows() };
    }

    /// Whether any of him can be seen: not with the screen locked or off, nor where an app fills it.
    fn seen(&self) -> bool {
        // For working on him while nobody is at the Mac.
        if cfg!(debug_assertions) && std::env::var_os("CREATURE_ALWAYS_SEEN").is_some() {
            return true;
        }
        self.body.occlusionState().contains(NSWindowOcclusionState::Visible)
    }

    fn pointer(&self) -> Point {
        let at = NSEvent::mouseLocation();
        point(at.x as f32, self.height - at.y as f32)
    }

    /// AppKit's place as the world's.
    fn down(&self, r: NSRect) -> Rect {
        rect(r.origin.x as f32, self.height - (r.origin.y + r.size.height) as f32, r.size.width as f32, r.size.height as f32)
    }

    fn speak(&mut self, mtm: MainThreadMarker, bubble: Option<&Bubble>) {
        if self.bubble.as_ref().map(|b| b.id) != bubble.map(|b| b.id) {
            let old = self.bubble.take();
            // What somebody is writing goes on in the next bubble.
            let draft = old.as_ref().and_then(|b| b.field.as_ref()).map(|f| f.stringValue().to_string()).unwrap_or_default();
            let had_keys = old.as_ref().is_some_and(|b| b.panel.isKeyWindow());
            if let Some(bubble) = bubble {
                let shown = Shown::new(mtm, bubble, &self.hands, &draft);
                if bubble.wanted || (had_keys && !draft.is_empty()) {
                    shown.panel.makeKeyAndOrderFront(None);
                    if let Some(field) = &shown.field {
                        shown.panel.makeFirstResponder(Some(field));
                    }
                }
                self.bubble = Some(shown);
            }
            if let Some(old) = old {
                old.panel.orderOut(None);
            }
        }
        if let Some(shown) = &self.bubble {
            let at = self.app.bubble_at(shown.size.width as f32, shown.size.height as f32, &self.world).at;
            shown.panel.setFrameTopLeftPoint(NSPoint::new(CGFloat::from(at.x.round()), CGFloat::from((self.height - at.y).round())));
            if !shown.panel.isVisible() {
                shown.panel.orderFrontRegardless();
            }
        }
    }

    /// Whether his bubble is looked at or written in may have changed.
    fn keep(&mut self) {
        let kept = self.bubble.as_ref().is_some_and(|b| b.hovered || b.field.as_ref().is_some_and(|f| f.stringValue().length() > 0));
        self.app.keep(kept);
    }
}

/// Gives the painter's picture to the layer.
fn show(layer: &CALayer, painter: &Painter, scale: f32) {
    let bytes: Vec<u8> = painter.pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
    let data = CFData::from_bytes(&bytes);
    let (Some(provider), Some(space)) = (CGDataProvider::with_cf_data(Some(&data)), CGColorSpace::new_device_rgb()) else { return };
    let info = CGBitmapInfo(CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0);
    let size = painter.size;
    let image = unsafe { CGImage::new(size, size, 8, 32, size * 4, Some(&space), info, Some(&provider), std::ptr::null(), false, CGColorRenderingIntent::RenderingIntentDefault) };
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    layer.setContentsScale(CGFloat::from(scale));
    unsafe { layer.setContents(image.as_deref().map(|i| i.as_ref())) };
    CATransaction::commit();
}

/// The windows of other programs that are on the screen now, the front one first. Their titles need a permission he doesn't
/// ask for (Screen Recording); without it they are empty.
fn windows() -> Vec<Window> {
    let options = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(options, 0) else { return Vec::new() };
    let list: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(list) };
    let me = i64::from(std::process::id());
    let read = |about: CFRetained<CFDictionary<CFString, CFType>>| {
        let number = |key: &CFString| about.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_f64));
        let text = |key: &CFString| about.get(key).and_then(|v| v.downcast_ref::<CFString>().map(ToString::to_string)).unwrap_or_default();
        let (id, layer, pid, alpha) = unsafe { (number(kCGWindowNumber)?, number(kCGWindowLayer)?, number(kCGWindowOwnerPID)?, number(kCGWindowAlpha)?) };
        if layer != 0.0 || pid as i64 == me || alpha < 0.2 {
            return None;
        }
        let bounds = about.get(unsafe { kCGWindowBounds })?;
        let mut frame = CGRect::default();
        if !unsafe { CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref::<CFDictionary>(), &mut frame) } {
            return None;
        }
        let frame = rect(frame.origin.x as f32, frame.origin.y as f32, frame.size.width as f32, frame.size.height as f32);
        if frame.width < 100.0 || frame.height < 60.0 {
            return None;
        }
        Some(Window { id: id as u64, app: text(unsafe { kCGWindowOwnerName }), title: text(unsafe { kCGWindowName }), frame })
    };
    list.iter().filter_map(read).collect()
}

impl Shown {
    fn new(mtm: MainThreadMarker, bubble: &Bubble, hands: &Hands, draft: &str) -> Shown {
        let target: &AnyObject = hands.as_ref();
        let stack = |orientation, spacing: CGFloat| {
            let stack = NSStackView::new(mtm);
            stack.setOrientation(orientation);
            stack.setSpacing(spacing);
            stack
        };
        let rows = stack(NSUserInterfaceLayoutOrientation::Vertical, 10.0);
        rows.setAlignment(NSLayoutAttribute::Leading);
        rows.setEdgeInsets(NSEdgeInsets { top: 12.0, left: 14.0, bottom: 12.0, right: 10.0 });

        let close = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str("✕"), Some(target), Some(sel!(closed:)), mtm) };
        close.setBordered(false);
        close.setContentTintColor(Some(&NSColor::tertiaryLabelColor()));
        close.setToolTip(Some(&NSString::from_str("Close")));

        let field = bubble.hint.as_ref().map(|hint| {
            let field = NSTextField::textFieldWithString(&NSString::from_str(draft), mtm);
            field.setPlaceholderString(Some(&NSString::from_str(hint)));
            unsafe {
                field.setTarget(Some(target));
                field.setAction(Some(sel!(typed:)));
                field.setDelegate(Some(ProtocolObject::from_ref(hands)));
            }
            if let Some(cell) = field.cell() {
                cell.setSendsActionOnEndEditing(false);
            }
            field.widthAnchor().constraintEqualToConstant(if bubble.text.is_empty() { TEXT - 24.0 } else { TEXT }).setActive(true);
            field
        });

        // The first row ends with the cross: the text, or the field when there is nothing to say.
        let first = stack(NSUserInterfaceLayoutOrientation::Horizontal, 8.0);
        first.setAlignment(NSLayoutAttribute::Top);
        if bubble.text.is_empty() {
            first.setAlignment(NSLayoutAttribute::CenterY);
            if let Some(field) = &field {
                first.addArrangedSubview(field);
            }
        } else {
            let label = NSTextField::wrappingLabelWithString(&NSString::from_str(&bubble.text), mtm);
            label.setFont(Some(&NSFont::systemFontOfSize(13.0)));
            label.setPreferredMaxLayoutWidth(TEXT - 24.0);
            label.setMaximumNumberOfLines(LINES);
            first.addArrangedSubview(&label);
        }
        first.addArrangedSubview(&close);
        rows.addArrangedSubview(&first);
        if !bubble.text.is_empty()
            && let Some(field) = &field
        {
            rows.addArrangedSubview(field);
        }
        if !bubble.buttons.is_empty() {
            let row = stack(NSUserInterfaceLayoutOrientation::Horizontal, 8.0);
            for (at, title) in bubble.buttons.iter().enumerate() {
                let button = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(title), Some(target), Some(sel!(chosen:)), mtm) };
                button.setTag(at as isize);
                if at == 0 {
                    button.setKeyEquivalent(&NSString::from_str("\r"));
                }
                row.addArrangedSubview(&button);
            }
            rows.addArrangedSubview(&row);
        }

        let size = rows.fittingSize();
        let panel = Panel::new(mtm, size, LEVEL + 1);
        panel.setHasShadow(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        rows.setWantsLayer(true);
        if let Some(layer) = rows.layer() {
            layer.setCornerRadius(14.0);
            layer.setBackgroundColor(Some(&NSColor::windowBackgroundColor().CGColor()));
            layer.setBorderWidth(0.5);
            layer.setBorderColor(Some(&NSColor::separatorColor().CGColor()));
        }
        let options = NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect;
        let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, options, Some(target), None) };
        rows.addTrackingArea(&area);
        panel.setContentView(Some(&rows));
        Shown { id: bubble.id, panel, field, size, hovered: false }
    }
}

define_class!(
    /// A window without a frame that never makes this program the one in front, but may have the keyboard.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "CreaturePanel"]
    struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        /// Escape.
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _sender: Option<&AnyObject>) {
            act(|here| here.app.closed());
        }
    }
);

impl Panel {
    fn new(mtm: MainThreadMarker, size: NSSize, level: isize) -> Retained<Panel> {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let frame = NSRect::new(NSPoint::ZERO, size);
        let panel: Retained<Panel> = unsafe { msg_send![Panel::alloc(mtm), initWithContentRect: frame, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false] };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setHidesOnDeactivate(false);
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setLevel(level);
        // On every space, but not on one that an app fills.
        panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle);
        panel
    }
}

define_class!(
    /// His body: where he is drawn it takes the pointer; where it is clear, macOS gives the pointer to what lies below.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "CreatureBody"]
    struct BodyView;

    impl BodyView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {
            act(|here| here.app.press(here.pointer()));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _event: &NSEvent) {
            act(|here| here.app.drag(here.pointer()));
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            act(|here| here.app.release(&here.world));
        }
    }
);

define_class!(
    /// What AppKit tells: his bubble's field and buttons, the pointer over it, and whether he can be seen.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "CreatureHands"]
    struct Hands;

    unsafe impl NSObjectProtocol for Hands {}

    impl Hands {
        #[unsafe(method(typed:))]
        fn typed(&self, field: &NSTextField) {
            let text = field.stringValue().to_string();
            act(|here| here.app.typed(&text));
        }

        #[unsafe(method(chosen:))]
        fn chosen(&self, button: &NSButton) {
            let at = button.tag();
            act(|here| here.app.chosen(usize::try_from(at).unwrap_or(0)));
        }

        #[unsafe(method(closed:))]
        fn closed(&self, _sender: Option<&AnyObject>) {
            act(|here| here.app.closed());
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            hover(true);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            hover(false);
        }
    }

    unsafe impl NSControlTextEditingDelegate for Hands {
        #[unsafe(method(controlTextDidChange:))]
        fn text_changed(&self, _notification: &NSNotification) {
            act(Here::keep);
        }
    }

    unsafe impl NSTextFieldDelegate for Hands {}

    unsafe impl NSWindowDelegate for Hands {
        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn occlusion_changed(&self, _notification: &NSNotification) {
            act(|_| {});
        }
    }
);

impl Hands {
    fn new(mtm: MainThreadMarker) -> Retained<Hands> {
        let this = Hands::alloc(mtm).set_ivars(());
        let _ = this.ivars();
        unsafe { msg_send![super(this), init] }
    }
}

fn hover(on: bool) {
    act(|here| {
        if let Some(bubble) = &mut here.bubble {
            bubble.hovered = on;
        }
        here.keep();
    });
}
