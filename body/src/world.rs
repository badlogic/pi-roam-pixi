//! What he lives on: places, screens and windows, as a system gives them at every frame.
//!
//! All places are global, from the top left, y down, in the system's own units: points on macOS, pixels on Windows.
//! `Screen::unit` says how many of them one of his own points takes.

/// A place, or a way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub const fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

/// An upright box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect { x, y, width, height }
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn holds(&self, at: Point) -> bool {
        at.x >= self.x && at.x < self.right() && at.y >= self.y && at.y < self.bottom()
    }
}

/// A display: all of it, and what menu bar, dock and taskbar leave of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub frame: Rect,
    pub work: Rect,
    pub unit: f32,
}

/// A window of another program that a person sees now.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: u64,
    pub app: String,
    /// Empty where the system doesn't tell.
    pub title: String,
    pub frame: Rect,
    /// The process it belongs to.
    pub pid: u32,
}

/// The desktop at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct World {
    /// The main one first; none while the computer has no display.
    pub screens: Vec<Screen>,
    /// The front one first; his own are not among them.
    pub windows: Vec<Window>,
    pub pointer: Point,
    /// Nobody could see him: the screen is locked or off, an app fills it, or he is on the way to another desktop.
    pub hidden: bool,
    /// Nobody is there: the screen is locked, another person has it, or the computer slept until just now.
    pub away: bool,
    /// The system is set to less motion.
    pub still: bool,
}

impl World {
    /// The screen `at` is on, else the nearest.
    pub fn screen(&self, at: Point) -> Option<&Screen> {
        let far = |s: &Screen| {
            let (f, x, y) = (s.frame, at.x, at.y);
            (f.x - x).max(x - f.right()).max(0.0) + (f.y - y).max(y - f.bottom()).max(0.0)
        };
        self.screens.iter().find(|s| s.frame.holds(at)).or_else(|| self.screens.iter().min_by(|a, b| far(a).total_cmp(&far(b))))
    }

    pub fn window(&self, id: u64) -> Option<&Window> {
        self.windows.iter().find(|w| w.id == id)
    }

    /// The front window at `at`.
    pub fn under(&self, at: Point) -> Option<&Window> {
        self.windows.iter().find(|w| w.frame.holds(at))
    }

    /// The parts of the window's top edge a person sees, from left to right: what no window before it covers.
    pub fn edge(&self, id: u64) -> Vec<(f32, f32)> {
        let Some(at) = self.windows.iter().position(|w| w.id == id) else { return Vec::new() };
        let top = self.windows[at].frame;
        let mut free = vec![(top.x, top.right())];
        for front in &self.windows[..at] {
            let f = front.frame;
            if f.y > top.y || f.bottom() <= top.y {
                continue;
            }
            free = free.into_iter().flat_map(|(from, to)| [(from, to.min(f.x)), (from.max(f.right()), to)]).filter(|(from, to)| to > from).collect();
        }
        free
    }

    /// Finds a window by its number, else by its app's name or its title, else by a part of either; the front one of several.
    pub fn find(&self, said: &str) -> Option<&Window> {
        let want = said.trim().to_lowercase();
        if want.is_empty() {
            return None;
        }
        let by = |fits: &dyn Fn(&Window) -> bool| self.windows.iter().find(|w| fits(w));
        want.parse().ok().and_then(|id| self.window(id)).or_else(|| by(&|w| w.app.to_lowercase() == want)).or_else(|| by(&|w| w.title.to_lowercase() == want)).or_else(|| by(&|w| w.app.to_lowercase().contains(&want))).or_else(|| by(&|w| w.title.to_lowercase().contains(&want)))
    }
}

/// Tells from the wall clock whether the computer slept since the last look: nothing runs meanwhile.
pub struct Sleeps(std::time::SystemTime);

/// No frame takes so long, in seconds.
const SLEPT: u64 = 15;

impl Default for Sleeps {
    fn default() -> Sleeps {
        Sleeps(std::time::SystemTime::now())
    }
}

impl Sleeps {
    pub fn slept(&mut self) -> bool {
        let now = std::time::SystemTime::now();
        let before = std::mem::replace(&mut self.0, now);
        now.duration_since(before).is_ok_and(|gap| gap.as_secs() >= SLEPT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(id: u64, app: &str, title: &str, frame: Rect) -> Window {
        Window { id, app: app.into(), title: title.into(), frame, pid: 0 }
    }

    #[test]
    fn a_covered_edge_is_no_place_to_stand() {
        let world = World {
            windows: vec![
                window(1, "Front", "", rect(200.0, 0.0, 100.0, 500.0)),
                window(2, "Below the edge", "", rect(0.0, 150.0, 900.0, 100.0)),
                window(3, "Back", "", rect(100.0, 100.0, 400.0, 300.0)),
            ],
            ..World::default()
        };
        assert_eq!(world.edge(3), [(100.0, 200.0), (300.0, 500.0)]);
        assert_eq!(world.edge(1), [(200.0, 300.0)]);
        assert_eq!(world.edge(9), []);
    }

    #[test]
    fn finds_a_window_by_number_name_or_title() {
        let world = World {
            windows: vec![
                window(7, "Notes", "Terminal tricks", rect(0.0, 0.0, 9.0, 9.0)),
                window(12, "Terminal", "zsh", rect(0.0, 0.0, 9.0, 9.0)),
            ],
            ..World::default()
        };
        let found = |said: &str| world.find(said).map(|w| w.id);
        assert_eq!(found("terminal"), Some(12));
        assert_eq!(found("Term"), Some(12));
        assert_eq!(found("tricks"), Some(7));
        assert_eq!(found("7"), Some(7));
        assert_eq!(found("Photoshop"), None);
        assert_eq!(found(" "), None);
    }

    #[test]
    fn off_every_screen_the_nearest_counts() {
        let screen = |x: f32| Screen { frame: rect(x, 0.0, 100.0, 100.0), work: rect(x, 10.0, 100.0, 80.0), unit: 1.0 };
        let world = World { screens: vec![screen(0.0), screen(100.0)], ..World::default() };
        assert_eq!(world.screen(point(150.0, 50.0)), Some(&screen(100.0)));
        assert_eq!(world.screen(point(500.0, 50.0)), Some(&screen(100.0)));
        assert_eq!(world.screen(point(10.0, -40.0)), Some(&screen(0.0)));
    }
}
