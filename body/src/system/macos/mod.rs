//! macOS: a panel for his body, which Metal draws into (`metal.rs`), and one for his bubble
//! (`bubble.rs`). Neither ever makes this program the one in front. Everything runs on the main thread.

mod bubble;
mod ears;
mod key;
mod light;
mod metal;
mod sound;

use std::cell::RefCell;
use std::process::exit;
use std::time::{Duration, Instant};

use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSButton, NSColor, NSControl, NSControlTextEditingDelegate, NSEvent, NSEventModifierFlags, NSPanel, NSScreen, NSStandardKeyBindingResponding, NSTextFieldDelegate,
    NSTextView, NSView, NSWindowCollectionBehavior, NSWindowDelegate, NSWindowOcclusionState, NSWindowStyleMask, NSWorkspace,
};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGFloat, CGRect};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo,
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName, kCGWindowNumber, kCGWindowOwnerName,
    kCGWindowOwnerPID,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize};

use crate::app::{App, Bubble};
use crate::form::CANVAS;
use crate::wire::{self, Heard, REQUEST};
use crate::world::{Point, Rect, Screen, Sleeps, Window, World, point, rect};
use bubble::Shown;
use key::Key;
use light::Lamp;
use metal::Metal;

/// Over the windows of programs, under menus (`NSFloatingWindowLevel`); his bubble is over him.
const LEVEL: isize = 3;
/// How long the list of screens is believed.
const SCREENS: Duration = Duration::from_secs(1);

thread_local! {
    static HERE: RefCell<Option<Here>> = const { RefCell::new(None) };
}

struct Here {
    app: App,
    world: World,
    metal: Metal,
    /// Pixels to a point where he is.
    scale: f32,
    /// Points to one of his own.
    unit: f32,
    body: Retained<Panel>,
    hands: Retained<Hands>,
    bubble: Option<Shown>,
    lamp: Lamp,
    since: Instant,
    key: Key,
    before: Instant,
    screens_at: Option<Instant>,
    sleeps: Sleeps,
    /// The main screen's height: AppKit counts up from its bottom, everything else down from its top.
    height: f32,
    /// Counts the frames, so only the last timer set makes one.
    round: u64,
}

/// His voice here.
pub fn sound() -> Box<dyn crate::sound::Sound> {
    Box::<sound::Speaker>::default()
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
    let metal = Metal::new(2.0).unwrap_or_else(|why| {
        eprintln!("he can't be drawn: {why}");
        exit(1);
    });
    view.setLayer(Some(&metal.layer));
    view.setWantsLayer(true);
    body.setContentView(Some(&view));
    // Shown from the start, still empty: whether it can be seen is how he knows that he can (`seen`).
    body.orderFrontRegardless();
    HERE.with_borrow_mut(|here| {
        *here = Some(Here {
            app,
            world: World::default(),
            metal,
            scale: 2.0,
            unit: 1.0,
            body,
            hands,
            bubble: None,
            lamp: Lamp::new(mtm),
            since: Instant::now(),
            key: Key::default(),
            before: Instant::now(),
            screens_at: None,
            sleeps: Sleeps::default(),
            height: 0.0,
            round: 0,
        });
    });
    wire::listen(|heard| {
        DispatchQueue::main().exec_async(move || match heard {
            Heard::Message(REQUEST, id, body) => act(|here| here.app.asked(id, &body, &here.world)),
            Heard::Message(wire::VOICE, rate, samples) => act(|here| here.app.speaks(rate, &samples)),
            #[cfg(feature = "hands")]
            Heard::Message(wire::HAND, _, body) if body.starts_with(b"{\"keys\"") => keys(&body),
            // His window leaves the screen and comes back, as macOS has it on the way to another desktop.
            #[cfg(feature = "hands")]
            Heard::Message(wire::HAND, _, body) if body.starts_with(b"{\"gone\"") => act(|here| if body.ends_with(b"true}") { here.body.orderOut(None) } else { here.body.orderFrontRegardless() }),
            #[cfg(feature = "hands")]
            Heard::Message(wire::HAND, _, body) => act(|here| here.app.by_hand(&body, &here.world)),
            Heard::Message(..) => {}
            Heard::End => exit(0),
        });
    });
    DispatchQueue::main().exec_async(live);
    program.run();
    exit(0);
}

/// Writes his bubble in each of its states to `folder`, light and dark, as AppKit draws it; nothing is shown.
#[cfg(feature = "pictures")]
pub fn pictures(folder: &str) {
    use crate::app::Tail;
    use crate::composer::{Composer, Mode};
    use crate::icons::Phase;
    let mtm = MainThreadMarker::new().expect("called by main");
    NSApplication::sharedApplication(mtm).setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    let hands = Hands::new(mtm);
    let write = Composer { can: true, ..Composer::default() };
    let talk = |phase| Composer { can: true, mode: Mode::Talk, phase, mic: true, voice: true };
    let (asked, answer) = ("What is on my calendar today?", "Two things: the dentist at three, and dinner with Steffi at seven.");
    let long = &(1..40).map(|n| format!("{n}. A sentence of an answer that is longer than one wants to read.")).collect::<Vec<_>>().join("\n");
    let states: [(&str, &str, &str, bool, &str, Composer); 13] = [
        ("open", "", "", false, "", write),
        ("writing", "", "", false, "What is on my calendar today?", write),
        ("answered", asked, answer, false, "", write),
        ("dictating", "", "", false, "What is on my calendar", Composer { mode: Mode::Dictate, phase: Phase::Hearing, mic: true, ..write }),
        ("listens", "", "", false, "", talk(Phase::Listening)),
        ("hears", "What is on my", "", false, "", talk(Phase::Hearing)),
        ("thinks", asked, "", true, "", talk(Phase::Thinking)),
        ("speaks", asked, answer, false, "", talk(Phase::Speaking)),
        ("mic-off", asked, answer, false, "", Composer { mic: false, ..talk(Phase::Listening) }),
        ("long", asked, long, false, "", write),
        ("aside", "How big are my Downloads?", "I'm looking through your Downloads.", false, "", write),
        ("asides", "", "", false, "", talk(Phase::Listening)),
        ("voice-off", asked, answer, false, "", Composer { voice: false, ..talk(Phase::Listening) }),
    ];
    let asides = |name: &str| -> Vec<(String, String)> {
        let lines: &[&str] = match name {
            "aside" => &["Looking through your Downloads, 2 min"],
            "asides" => &["Looking through your Downloads, 2 min", "Updating the accounting of the shop for last year", "Building the page, 1 h 4 min", "Waiting for the tests", "Comparing prices"],
            _ => &[],
        };
        lines.iter().map(|line| (String::new(), (*line).into())).collect()
    };
    for dark in [false, true] {
        for (name, mine, text, thinks, draft, composer) in states {
            let bubble = Bubble { id: 1, mine: mine.into(), text: text.into(), thinks, composer, draft: draft.into(), hint: Some("Message Pixi…".into()), asides: asides(name), ..Bubble::default() };
            let shown = Shown::new(mtm, &bubble, &hands, dark);
            shown.write(&format!("{folder}/{name}{}.png", if dark { "-dark" } else { "" }), Tail::Bottom(shown.size.width as f32 / 2.0), dark);
        }
    }
}

/// Pixels, BGRA from the top left with colours times alpha, as the system takes them.
fn image(width: usize, height: usize, mut pixels: Vec<u32>) -> Option<CFRetained<CGImage>> {
    let how = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    let space = CGColorSpace::new_device_rgb();
    let drawn = unsafe { CGBitmapContextCreate(pixels.as_mut_ptr().cast(), width, height, 8, width * 4, space.as_deref(), how) };
    CGBitmapContextCreateImage(drawn.as_deref())
}

/// Keys as a person would press them in his bubble, `{ "keys": ["cmd+a", …] }`, and what stands in the field after each; for tests, and
/// without the clipboard: `text …` comes as pasted text does, from a pasteboard of its own.
#[cfg(feature = "hands")]
fn keys(body: &[u8]) {
    use objc2_app_kit::{NSEventType, NSPasteboard, NSPasteboardTypeString};
    let body: serde_json::Value = serde_json::from_slice(body).expect("a test writes JSON");
    let shown = HERE.with(|here| here.borrow().as_ref().and_then(|here| here.bubble.as_ref().map(|b| (b.panel.clone(), b.field.clone()))));
    let Some((panel, field)) = shown else { return eprintln!("no bubble") };
    for key in body["keys"].as_array().expect("a list").iter().filter_map(|key| key.as_str()) {
        let done = if let Some(text) = key.strip_prefix("text ") {
            let board = NSPasteboard::pasteboardWithUniqueName();
            board.clearContents();
            board.setString_forType(&objc2_foundation::NSString::from_str(text), unsafe { NSPasteboardTypeString });
            let editor = field.as_ref().and_then(|field| field.currentEditor()).and_then(|editor| editor.downcast::<NSTextView>().ok());
            editor.is_some_and(|editor| editor.readSelectionFromPasteboard(&board))
        } else {
            let mut with = NSEventModifierFlags::empty();
            let (mods, letter) = key.rsplit_once('+').unwrap_or(("", key));
            for part in mods.split('+') {
                with |= if part == "cmd" { NSEventModifierFlags::Command } else { NSEventModifierFlags::Shift };
            }
            let text = objc2_foundation::NSString::from_str(letter);
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                NSEventType::KeyDown, NSPoint::ZERO, with, 0.0, panel.windowNumber(), None, &text, &text, false, 0,
            );
            event.is_some_and(|event| panel.performKeyEquivalent(&event))
        };
        let editor = field.as_ref().and_then(|field| field.currentEditor());
        let chosen = editor.as_ref().map(|editor| editor.selectedRange().length);
        eprintln!("{key:?}: {done}, field {:?}, {chosen:?} letters selected", field.as_ref().map(|field| field.stringValue().to_string()));
    }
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
        if frame.unit != self.unit {
            self.unit = frame.unit;
            let side = CGFloat::from(CANVAS * self.unit);
            self.body.setContentSize(NSSize::new(side, side));
            self.metal.rescale(self.scale * self.unit, self.scale);
        }
        if let Some(clay) = frame.clay {
            self.metal.paint(clay);
        }
        let (bubble, light) = (frame.bubble.cloned(), frame.light);
        let (at, time) = (light.map(|light| self.app.light_at(light, &self.world)).unwrap_or_default(), self.since.elapsed().as_secs_f32());
        self.lamp.show(light, at, self.scale, self.height, time);
        self.key.set(self.app.key());
        self.speak(mtm, bubble.as_ref());
        if let Some(shown) = &self.bubble {
            shown.shine(time);
        }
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
                self.metal.rescale(scale * self.unit, scale);
                self.app.redraw();
            }
        }
        self.world.pointer = self.pointer();
        self.world.hidden = !self.seen();
        self.world.away = self.sleeps.slept() || self.world.hidden && !cfg!(feature = "always-seen") && is_locked();
        self.world.still = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        // Those from before stay for the moment he still doubts it: he would fall off his window whenever the screen is locked.
        if !self.world.hidden {
            self.world.windows = windows();
        }
    }

    /// Whether any of him can be seen: not with the screen locked or off, nor where an app fills it.
    fn seen(&self) -> bool {
        // For working on him while nobody is at the Mac.
        if cfg!(feature = "always-seen") {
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

    fn view(&self) -> Retained<NSView> {
        self.body.contentView().expect("his body has one")
    }

    fn speak(&mut self, mtm: MainThreadMarker, bubble: Option<&Bubble>) {
        if self.bubble.as_ref().map(|b| b.id) != bubble.map(|b| b.id) {
            let old = self.bubble.take();
            let had_keys = old.as_ref().is_some_and(|b| b.panel.isKeyWindow());
            if let Some(bubble) = bubble {
                let shown = Shown::new(mtm, bubble, &self.hands, bubble::is_dark(&self.view()));
                if bubble.wanted || (had_keys && !bubble.draft.is_empty()) {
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
        } else if let (Some(shown), Some(bubble)) = (&mut self.bubble, bubble) {
            shown.update(bubble);
        }
        if let Some(shown) = &self.bubble {
            shown.put(self.app.bubble_at(shown.size.width as f32, shown.size.height as f32, &self.world), self.height);
            if !shown.panel.isVisible() {
                shown.panel.orderFrontRegardless();
            }
        }
    }

    /// Whether his bubble is looked at may have changed.
    fn keep(&mut self) {
        let kept = self.bubble.as_ref().is_some_and(|b| b.hovered);
        self.app.keep(kept);
    }
}

/// Whether the screen is locked, or another person's session is on it.
fn is_locked() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGSessionCopyCurrentDictionary() -> *mut CFDictionary<CFString, CFType>;
    }
    let Some(about) = std::ptr::NonNull::new(unsafe { CGSessionCopyCurrentDictionary() }) else { return true };
    let about = unsafe { CFRetained::from_raw(about) };
    let says = |key: &str| about.get(&CFString::from_str(key)).and_then(|v| v.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool));
    says("CGSSessionScreenIsLocked") == Some(true) || says("kCGSSessionOnConsoleKey") == Some(false)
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
        Some(Window { id: id as u64, app: text(unsafe { kCGWindowOwnerName }), title: text(unsafe { kCGWindowName }), frame, pid: pid as u32 })
    };
    list.iter().filter_map(read).collect()
}

define_class!(
    /// A window without a frame that never makes this program the one in front, but may have the keyboard.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "CreaturePanel"]
    pub struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        /// AppKit keeps windows below the menu bar. His is mostly clear around him: it may reach behind it, so that he comes up to it.
        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn unconstrained(&self, frame: NSRect, _screen: Option<&NSScreen>) -> NSRect {
            frame
        }

        /// Command with C, X, V, A and Z: other programs have them from their Edit menu, and this one has no menu. What is pasted comes
        /// as plain text.
        #[unsafe(method(performKeyEquivalent:))]
        fn shortcut(&self, event: &NSEvent) -> Bool {
            let with = event.modifierFlags() & (NSEventModifierFlags::Command | NSEventModifierFlags::Shift | NSEventModifierFlags::Option | NSEventModifierFlags::Control);
            let key = event.charactersIgnoringModifiers().map(|key| key.to_string().to_lowercase()).unwrap_or_default();
            let plain = with == NSEventModifierFlags::Command;
            let action = match key.as_str() {
                "c" if plain => sel!(copy:),
                "x" if plain => sel!(cut:),
                "v" if plain => sel!(pasteAsPlainText:),
                "a" if plain => sel!(selectAll:),
                "z" if plain || with == NSEventModifierFlags::Command | NSEventModifierFlags::Shift => {
                    let Some(manager) = self.firstResponder().and_then(|first| first.undoManager()) else { return Bool::NO };
                    if plain { manager.undo() } else { manager.redo() };
                    return Bool::YES;
                }
                _ => return unsafe { msg_send![super(self), performKeyEquivalent: event] },
            };
            let Some(first) = self.firstResponder() else { return Bool::NO };
            unsafe { first.tryToPerform_with(action, Some(self)) }.into()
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
    pub struct Hands;

    unsafe impl NSObjectProtocol for Hands {}

    impl Hands {
        #[unsafe(method(chosen:))]
        fn chosen(&self, button: &NSButton) {
            let at = button.tag();
            act(|here| here.app.chosen(usize::try_from(at).unwrap_or(0)));
        }

        /// The button beside something he does on the side.
        #[unsafe(method(stops:))]
        fn stops(&self, button: &NSButton) {
            let tag = button.tag();
            act(|here| {
                if let Some(id) = here.bubble.as_ref().and_then(|bubble| bubble.aside(tag)) {
                    here.app.stopped(&id);
                }
            });
        }

        /// A button of the composer.
        #[unsafe(method(composes:))]
        fn composes(&self, button: &NSButton) {
            let tag = button.tag();
            act(|here| {
                if let Some(button) = here.bubble.as_ref().and_then(|bubble| bubble.button(tag)) {
                    here.app.pressed(button);
                }
            });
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
            act(|here| {
                if let Some(bubble) = &mut here.bubble {
                    here.app.wrote(&bubble.written());
                    bubble.sign();
                    bubble.lay_out();
                }
            });
        }

        /// Return sends what is written; with Shift it makes a line. Escape closes.
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn does(&self, field: &NSControl, editor: &NSTextView, command: Sel) -> Bool {
            if command == sel!(cancelOperation:) {
                act(|here| here.app.closed());
                return Bool::YES;
            }
            if command != sel!(insertNewline:) {
                return Bool::NO;
            }
            let shift = NSApplication::sharedApplication(self.mtm()).currentEvent().is_some_and(|e| e.modifierFlags().contains(NSEventModifierFlags::Shift));
            if shift {
                unsafe { editor.insertNewlineIgnoringFieldEditor(None) };
            } else {
                let text = field.stringValue().to_string();
                act(|here| here.app.typed(&text));
            }
            Bool::YES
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
