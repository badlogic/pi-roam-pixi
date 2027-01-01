//! The light at him on a Mac (`crate::light`): a small panel that only shows it, clicks go through.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::NSView;
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::{LEVEL, Panel, image};
use crate::light::Light;
use crate::world::Rect;

pub struct Lamp {
    panel: Retained<Panel>,
    view: Retained<NSView>,
    /// What the picture shows, and at how many pixels to a point.
    shown: Option<(Light, f32)>,
}

impl Lamp {
    pub fn new(mtm: MainThreadMarker) -> Lamp {
        let panel = Panel::new(mtm, NSSize::new(20.0, 20.0), LEVEL + 1);
        panel.setIgnoresMouseEvents(true);
        let view = NSView::initWithFrame(NSView::alloc(mtm), NSRect::new(NSPoint::ZERO, NSSize::new(20.0, 20.0)));
        view.setWantsLayer(true);
        panel.setContentView(Some(&view));
        Lamp { panel, view, shown: None }
    }

    /// Shows it at `at`, `time` seconds after the program began; `height`: the main screen's.
    pub fn show(&mut self, light: Option<Light>, at: Rect, scale: f32, height: f32, time: f32) {
        let Some(light) = light else {
            if self.shown.take().is_some() {
                self.panel.orderOut(None);
            }
            return;
        };
        let was_shown = self.shown.is_some();
        if self.shown != Some((light, scale)) || light.moves() {
            let (wide, high) = light.size();
            self.panel.setContentSize(NSSize::new(wide.into(), high.into()));
            let (width, height, pixels) = light.draw(scale, time);
            if let (Some(layer), Some(image)) = (self.view.layer(), image(width, height, pixels)) {
                layer.setContentsScale(scale.into());
                unsafe { layer.setContents(Some(AsRef::<AnyObject>::as_ref(&*image))) };
            }
            self.shown = Some((light, scale));
        }
        self.panel.setFrameTopLeftPoint(NSPoint::new(at.x.round().into(), (height - at.y).round().into()));
        if !was_shown {
            self.panel.orderFrontRegardless();
        }
    }
}
