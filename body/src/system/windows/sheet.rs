//! What his bubble looks like inside: where everything goes, its colours and fonts, and the drawing of all that is no text or
//! field of Windows' own. The numbers are those of the Mac's (`macos/bubble.rs`), in his own points.

use windows::Win32::Foundation::{HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use super::pixels::{Picture, Rounded, gdi, mix};
use crate::composer::Sign;
use crate::icons::{Icon, SIDE};

/// How far the inside stays off the bubble's edge: there it fits between the round corners.
pub const RIM: f32 = 5.0;
/// From the bubble's edge to what stands in it, and between two things in it.
const PADDING: f32 = 14.0;
const GAP: f32 = 10.0;
const TEXT: f32 = 14.0;
/// His words are no wider, and what the person said no wider than that.
const WIDE: f32 = 280.0;
const MINE: f32 = 240.0;
/// From a grey box's edge to what stands in it, and above and below what the person said.
const INNER: f32 = 10.0;
const ABOVE: f32 = 7.0;
/// The field grows to so many lines.
const LINES: i32 = 5;
/// A question's button: its height, and the room beside its words.
const BUTTON: f32 = 27.0;
const BESIDE: f32 = 13.0;
/// Between two of them, its words, and the words of a tip.
const APART: f32 = 8.0;
const BUTTON_TEXT: f32 = 13.0;
const TIP: f32 = 12.0;
/// Windows' own text breaks its lines a hair earlier than it measures them.
const SPARE: f32 = 4.0;
/// A button of the composer, and how far they stay from its edge.
const ROUND: f32 = 30.0;
const NEAR: f32 = 4.0;
/// A line of what he does on the side, as high as its button is wide, and its words.
const ASIDE: f32 = 22.0;
const ASIDE_TEXT: f32 = 13.0;

/// What is drawn, and what it takes to draw it between two calls of Windows'.
pub struct Sheet {
    pub look: Look,
    pub unit: f32,
    pub layout: Layout,
    /// What the person said, and his words.
    pub mine: Vec<u16>,
    pub text: Vec<u16>,
    /// His words are none yet: he thinks.
    pub waits: bool,
    pub hint: Vec<u16>,
    /// What he does on the side, a line each; `stops` of them have a button.
    pub asides: Vec<Vec<u16>>,
    pub stops: usize,
    /// The composer's buttons.
    pub signs: Vec<Sign>,
    /// Since the program began, in seconds: the composer's light moves with it.
    pub time: f32,
    /// The height of a line, how many his words have, and which is the first to be seen.
    pub line: i32,
    lines: i32,
    first: i32,
}

impl Sheet {
    pub fn new(unit: f32) -> Sheet {
        let look = Look::new(unit);
        Sheet {
            line: measure(look.font, &[b'X'.into()], 1000).cy.max(1),
            look,
            unit,
            layout: Layout::default(),
            mine: Vec::new(),
            text: Vec::new(),
            waits: false,
            hint: Vec::new(),
            asides: Vec::new(),
            stops: 0,
            signs: Vec::new(),
            time: 0.0,
            lines: 0,
            first: 0,
        }
    }

    /// How wide the person's words are, his, and the field's: how many lines each has depends on that. `buttons`: a question's.
    pub fn wide(&self, has_field: bool, buttons: &[Vec<u16>]) -> (i32, i32, i32) {
        let px = |points: f32| (points * self.unit).round() as i32;
        let words = |text: &[u16], most: i32| measure(self.look.font, text, most - px(SPARE)).cx + px(SPARE);
        let text = if has_field || !self.asides.is_empty() { px(WIDE) } else { words(&self.text, px(WIDE)).max(row(self.unit, &self.words(buttons))).min(px(WIDE)) };
        (words(&self.mine, px(MINE - 2.0 * INNER)), text, px(WIDE) - 2 * px(INNER))
    }

    /// How wide the words of a question's buttons are.
    fn words(&self, buttons: &[Vec<u16>]) -> Vec<i32> {
        buttons.iter().map(|words| measure(self.look.button_font, words, 10_000).cx).collect()
    }

    /// Finds a place for everything: what the person said and his words in so many lines, a field of `writes` lines if there is one, a
    /// question's buttons with these words. His words are at most `most` pixels high, what the person said half of that.
    pub fn arrange(&mut self, mine: i32, lines: i32, writes: Option<i32>, buttons: &[Vec<u16>], most: i32) {
        let (mine_wide, wide, _) = self.wide(writes.is_some(), buttons);
        let size = |text: &[u16], wide: i32, lines: i32, most: i32| {
            if text.is_empty() { SIZE::default() } else { SIZE { cx: wide, cy: lines.min((most / self.line).max(1)) * self.line } }
        };
        let (mine, text) = (size(&self.mine, mine_wide, mine, most / 2), size(&self.text, wide, lines, most));
        self.layout = layout(self.unit, mine, text, &self.words(buttons), self.asides.len(), writes.map(|lines| self.line * lines.clamp(1, LINES)), self.signs.len());
        self.lines = lines;
    }

    /// His words begin with line `first`.
    pub fn scrolled_to(&mut self, first: i32) {
        self.first = first;
    }

    /// Draws everything but the texts, the field and the buttons.
    pub fn draw(&self, dc: HDC) {
        let Sheet { look, unit, layout, .. } = self;
        let mut picture = Picture::new(layout.width as usize, layout.height as usize);
        picture.pixels().fill(look.ground);
        if let Some(r) = &layout.field {
            outlined(&mut picture, r, 4.0 * unit, unit.max(1.0), look.line, look.box_);
        }
        if let Some(r) = &layout.mine {
            whole(r, 4.0 * unit).fill(&mut picture, look.box_);
        }
        for (at, (line, r)) in self.asides.iter().zip(&layout.asides).enumerate() {
            let inner = RECT { right: if at < self.stops { r.right - (r.bottom - r.top) } else { r.right }, ..*r };
            write(picture.dc, look.aside_font, look.pale, &shortened(look.aside_font, line, inner.right - inner.left), &inner, DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
        let t = &layout.text;
        let (high, seen) = ((t.bottom - t.top) as f32, (t.bottom - t.top) / self.line);
        if seen > 0 && self.lines > seen {
            let bar = |line: i32| t.top as f32 + high * line.min(self.lines) as f32 / self.lines as f32;
            let left = layout.width as f32 - 6.0 * unit;
            Rounded { sides: [left, bar(self.first), left + 3.0 * unit, bar(self.first + seen)], radius: 1.5 * unit }.fill(&mut picture, mix(look.ground, look.ink, 0.3));
        }
        let _ = unsafe { BitBlt(dc, 0, 0, layout.width, layout.height, Some(picture.dc), 0, 0, SRCCOPY) };
    }

    /// Draws a question's button; the first is the one Return presses.
    pub fn draw_answer(&self, dc: HDC, r: &RECT, words: &[u16], is_first: bool, state: State) {
        let Sheet { look, unit, .. } = self;
        let mut picture = Picture::new(r.right as usize, r.bottom as usize);
        picture.pixels().fill(look.ground);
        let colour = state.on(if is_first { look.accent } else { look.button }, look);
        whole(r, 8.0 * unit).fill(&mut picture, colour);
        if state.has_keyboard {
            outlined(&mut picture, r, 8.0 * unit, 2.0 * unit, look.ink, look.ground);
            let inner = 3.0 * unit;
            Rounded { sides: [inner, inner, r.right as f32 - inner, r.bottom as f32 - inner], radius: 6.0 * unit }.fill(&mut picture, colour);
        }
        let bright = [16, 8, 0].iter().zip([0.30, 0.59, 0.11]).map(|(shift, part)| (colour >> shift & 0xff) as f32 * part).sum::<f32>() > 150.0;
        write(picture.dc, look.button_font, if bright { 0x111111 } else { 0xffffff }, words, r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        let _ = unsafe { BitBlt(dc, 0, 0, r.right, r.bottom, Some(picture.dc), 0, 0, SRCCOPY) };
    }

    /// Draws button `at` of the composer.
    pub fn draw_sign(&self, dc: HDC, r: &RECT, at: usize, state: State) {
        let Sheet { look, unit, .. } = self;
        let Some((_, icon, tone, _)) = self.signs.get(at) else { return };
        let mut picture = Picture::new(r.right as usize, r.bottom as usize);
        picture.pixels().fill(look.box_);
        let ground = state.on(look.box_, look);
        whole(r, 6.0 * unit).fill(&mut picture, ground);
        if state.has_keyboard {
            outlined(&mut picture, r, 6.0 * unit, (1.5 * unit).max(1.0), look.ink, ground);
        }
        put_icon(&mut picture, *icon, tone.colour(look.is_dark), *unit, self.time);
        let _ = unsafe { BitBlt(dc, 0, 0, r.right, r.bottom, Some(picture.dc), 0, 0, SRCCOPY) };
    }

    /// Draws the button that stops something he does on the side.
    pub fn draw_stop(&self, dc: HDC, r: &RECT, state: State) {
        let Sheet { look, unit, .. } = self;
        let mut picture = Picture::new(r.right as usize, r.bottom as usize);
        picture.pixels().fill(look.ground);
        let ground = state.on(look.ground, look);
        whole(r, 5.0 * unit).fill(&mut picture, ground);
        if state.has_keyboard {
            outlined(&mut picture, r, 5.0 * unit, (1.5 * unit).max(1.0), look.ink, ground);
        }
        put_icon(&mut picture, Icon::Stop, if look.is_dark { 0xa0a0a0 } else { 0x707070 }, *unit, 0.0);
        let _ = unsafe { BitBlt(dc, 0, 0, r.right, r.bottom, Some(picture.dc), 0, 0, SRCCOPY) };
    }

    /// Writes the hint into the empty field.
    pub fn draw_hint(&self, field: HWND) {
        let mut at = RECT::default();
        unsafe {
            let _ = GetClientRect(field, &mut at);
            let _ = HideCaret(Some(field));
            let dc = GetDC(Some(field));
            write(dc, self.look.font, self.look.pale, &self.hint, &at, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            ReleaseDC(Some(field), dc);
            let _ = ShowCaret(Some(field));
        }
    }
}

/// How it is with a button.
#[derive(Clone, Copy)]
pub struct State {
    pub is_hot: bool,
    pub is_pressed: bool,
    pub has_keyboard: bool,
}

impl State {
    fn on(self, colour: u32, look: &Look) -> u32 {
        mix(
            colour,
            look.ink,
            if self.is_pressed {
                0.2
            } else if self.is_hot {
                0.08
            } else {
                0.0
            },
        )
    }
}

// ---- where everything goes

/// In the inside's pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The grey box with what the person said.
    mine: Option<RECT>,
    /// Where it stands in there, and his words.
    pub said: RECT,
    pub text: RECT,
    pub buttons: Vec<RECT>,
    /// The lines of what he does on the side, and the buttons at their right ends.
    pub asides: Vec<RECT>,
    /// The composer's grey box, where one writes in it, and its buttons.
    field: Option<RECT>,
    pub writes: RECT,
    pub signs: Vec<RECT>,
}

/// Arranges an inside `unit` pixels to a point: what the person said and his words, both so large, a question's buttons with words
/// so wide, so many lines of what he does on the side, and a composer with so many buttons whose text is so high.
fn layout(unit: f32, mine: SIZE, text: SIZE, buttons: &[i32], asides: usize, field: Option<i32>, signs: usize) -> Layout {
    let px = |points: f32| (points * unit).round() as i32;
    let (edge, gap, inner) = (px(PADDING - RIM), px(GAP), px(INNER));
    let wide: Vec<i32> = buttons.iter().map(|words| words + 2 * px(BESIDE)).collect();
    let (beside, row) = (px(APART), row(unit, buttons));
    let full = if field.is_some() || asides > 0 { px(WIDE) } else { text.cx.max(row).min(px(WIDE)) };
    let right = edge + full;
    let mut at = Layout { width: right + edge, ..Default::default() };
    let mut y = edge;
    if mine.cy > 0 {
        let bottom = y + mine.cy + 2 * px(ABOVE);
        let left = right - mine.cx - 2 * inner;
        at.mine = Some(RECT { left, top: y, right, bottom });
        at.said = RECT { left: left + inner, top: y + px(ABOVE), right: right - inner, bottom: bottom - px(ABOVE) };
        y = bottom + gap;
    }
    if text.cy > 0 {
        at.text = RECT { left: edge, top: y, right, bottom: y + text.cy };
        y += text.cy + gap;
    }
    let stacked = row > full;
    let mut x = edge;
    for wide in &wide {
        let wide = if stacked { full } else { *wide };
        at.buttons.push(RECT { left: x, top: y, right: x + wide, bottom: y + px(BUTTON) });
        if stacked {
            y += px(BUTTON) + px(6.0);
        } else {
            x += wide + beside;
        }
    }
    if !wide.is_empty() {
        y += if stacked { gap - px(6.0) } else { px(BUTTON) + gap };
    }
    for _ in 0..asides {
        at.asides.push(RECT { left: edge, top: y, right, bottom: y + px(ASIDE) });
        y += px(ASIDE);
    }
    if asides > 0 {
        y += gap - px(4.0);
    }
    if let Some(height) = field {
        let (near, round) = (px(NEAR), px(ROUND));
        at.writes = RECT { left: edge + inner, top: y + inner, right: right - inner, bottom: y + inner + height };
        let top = at.writes.bottom + near;
        let first = right - near - round * signs as i32;
        at.signs = (0..signs as i32).map(|i| RECT { left: first + i * round, top, right: first + (i + 1) * round, bottom: top + round }).collect();
        at.field = Some(RECT { left: edge, top: y, right, bottom: top + round + near });
        y = top + round + near + gap;
    }
    at.height = y - gap + edge;
    at
}

/// How wide a question's buttons are side by side, with words so wide.
fn row(unit: f32, words: &[i32]) -> i32 {
    let px = |points: f32| (points * unit).round() as i32;
    words.iter().map(|words| words + 2 * px(BESIDE)).sum::<i32>() + px(APART) * (words.len() as i32 - 1).max(0)
}

// ---- colours, fonts, text

pub struct Look {
    pub is_dark: bool,
    pub ground: u32,
    pub ink: u32,
    pub pale: u32,
    /// The bubble's own edge, and how dark its shadow is.
    pub edge: u32,
    pub shadow: f32,
    /// A grey box, and the line around the field's.
    pub box_: u32,
    line: u32,
    button: u32,
    accent: u32,
    /// Both colours for Windows' own texts and field.
    pub ground_brush: HBRUSH,
    pub box_brush: HBRUSH,
    pub font: HFONT,
    button_font: HFONT,
    aside_font: HFONT,
    pub tip_font: HFONT,
}

impl Look {
    fn new(unit: f32) -> Look {
        let is_dark = setting(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme")) == Some(0);
        // 0xAABBGGRR there.
        let accent = setting(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).map_or(0x00_67_c0, |colour| colour.swap_bytes() >> 8);
        let mut about = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        // At a scale of 1, but as large as somebody set all text to be.
        let _ = unsafe { SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, about.cbSize, Some((&raw mut about).cast()), 0, 96) };
        let normal = if about.lfMessageFont.lfHeight == 0 { 12.0 } else { about.lfMessageFont.lfHeight.abs() as f32 };
        let font = |size: f32| {
            let about = LOGFONTW { lfHeight: -(size * unit * normal / 12.0).round() as i32, ..about.lfMessageFont };
            unsafe { CreateFontIndirectW(&about) }
        };
        let [ground, ink, pale, edge, box_, line, button] =
            if is_dark { [0x1e1e1e, 0xececec, 0xa6a6a6, 0x484848, 0x3d3d3d, 0x484848, 0x3d3d3d] } else { [0xffffff, 0x111111, 0x5f5f5f, 0xd4d4d4, 0xeeeeee, 0xe0e0e0, 0xe6e6e6] };
        let brush = |colour| unsafe { CreateSolidBrush(gdi(colour)) };
        Look {
            is_dark,
            ground,
            ink,
            pale,
            edge,
            shadow: if is_dark { 0.42 } else { 0.22 },
            box_,
            line,
            button,
            accent,
            ground_brush: brush(ground),
            box_brush: brush(box_),
            font: font(TEXT),
            button_font: font(BUTTON_TEXT),
            aside_font: font(ASIDE_TEXT),
            tip_font: font(TIP),
        }
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        for thing in [self.ground_brush.into(), self.box_brush.into(), self.font.into(), self.button_font.into(), self.aside_font.into(), self.tip_font.into()] {
            let _ = unsafe { DeleteObject(thing) };
        }
    }
}

/// A number among the person's settings.
fn setting(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some((&raw mut value).cast()), Some(&mut size)) }.is_ok().then_some(value)
}

/// How words are broken into lines.
const WORDS: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_EDITCONTROL.0 | DT_NOPREFIX.0 | DT_EXPANDTABS.0);

fn measure(font: HFONT, text: &[u16], wide: i32) -> SIZE {
    if text.is_empty() {
        return SIZE::default();
    }
    let mut at = RECT { right: wide, ..Default::default() };
    unsafe {
        let dc = GetDC(None);
        let before = SelectObject(dc, font.into());
        DrawTextW(dc, &mut text.to_vec(), &mut at, WORDS | DT_CALCRECT);
        SelectObject(dc, before);
        ReleaseDC(None, dc);
    }
    SIZE { cx: at.right, cy: at.bottom }
}

fn write(dc: HDC, font: HFONT, colour: u32, text: &[u16], at: &RECT, how: DRAW_TEXT_FORMAT) {
    // Windows reads the first letter also when it is told that there is none, and dies of it.
    if text.is_empty() {
        return;
    }
    unsafe {
        let before = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, gdi(colour));
        DrawTextW(dc, &mut text.to_vec(), &mut at.clone(), how);
        SelectObject(dc, before);
    }
}

/// As much of a line as fits, the middle left out: how long he has been at it stands at the end.
fn shortened(font: HFONT, line: &[u16], wide: i32) -> Vec<u16> {
    let width = |line: &[u16]| measure(font, line, 10_000).cx;
    if width(line) <= wide {
        return line.to_vec();
    }
    let with = |left: usize| {
        let (head, tail) = (left.div_ceil(2), left / 2);
        [&line[..head], &[0x2026], &line[line.len() - tail..]].concat()
    };
    (0..line.len()).rev().map(with).find(|line| width(line) <= wide).unwrap_or_default()
}

/// Lays a sign in the middle of a picture.
fn put_icon(picture: &mut Picture, icon: Icon, colour: u32, unit: f32, time: f32) {
    let (width, height) = (picture.width, picture.height);
    let side = ((SIDE * unit).round() as usize).min(width).min(height);
    let (left, top) = ((width - side) / 2, (height - side) / 2);
    let pixels = picture.pixels();
    for (i, over) in icon.draw(side, colour, time).into_iter().enumerate().filter(|(_, over)| over >> 24 > 0) {
        let pixel = &mut pixels[(top + i / side) * width + left + i % side];
        let part = |shift: u32| ((over >> shift & 0xff) + (*pixel >> shift & 0xff) * (255 - (over >> 24)) / 255).min(255) << shift;
        *pixel = part(16) | part(8) | part(0);
    }
}

fn whole(r: &RECT, radius: f32) -> Rounded {
    Rounded { sides: [r.left as f32, r.top as f32, r.right as f32, r.bottom as f32], radius }
}

/// Fills `r` in `ground`, with a line in `colour` around it, `wide` pixels wide.
fn outlined(picture: &mut Picture, r: &RECT, radius: f32, wide: f32, colour: u32, ground: u32) {
    let outer = whole(r, radius);
    outer.fill(picture, colour);
    let [left, top, right, bottom] = outer.sides;
    Rounded { sides: [left + wide, top + wide, right - wide, bottom - wide], radius: (radius - wide).max(0.0) }.fill(picture, ground);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(cx: i32, cy: i32) -> SIZE {
        SIZE { cx, cy }
    }

    #[test]
    fn everything_lies_inside_and_nothing_on_anything_else() {
        let none = SIZE::default();
        for unit in [1.0, 1.25, 2.25] {
            for (mine, text, buttons, asides, field, signs) in [
                (none, size(200, 40), vec![], 0, None, 0),
                (none, none, vec![], 1, Some(19), 3),
                (size(90, 19), size(120, 19), vec![], 4, Some(57), 4),
                (size(90, 19), none, vec![], 0, Some(19), 4),
                (none, size(60, 19), vec![30, 20], 2, None, 0),
                (none, size(280, 80), vec![200, 180, 90], 0, None, 0),
            ] {
                let all = layout(unit, mine, text, &buttons, asides, field, signs);
                let mut parts: Vec<RECT> = all.buttons.iter().chain(&all.asides).chain(&all.mine).chain(&all.field).copied().collect();
                assert_eq!((all.buttons.len(), all.asides.len(), all.signs.len()), (buttons.len(), asides, signs));
                if text.cy > 0 {
                    parts.push(all.text);
                }
                let apart = |parts: &[RECT], within: RECT| {
                    for (i, a) in parts.iter().enumerate() {
                        assert!(
                            a.left >= within.left && a.top >= within.top && a.right <= within.right && a.bottom <= within.bottom && a.right > a.left && a.bottom > a.top,
                            "{unit} {all:?}"
                        );
                        for b in &parts[..i] {
                            assert!(a.left >= b.right || b.left >= a.right || a.top >= b.bottom || b.top >= a.bottom, "{unit}: {a:?} on {b:?}");
                        }
                    }
                };
                apart(&parts, RECT { right: all.width, bottom: all.height, ..Default::default() });
                if let Some(field) = all.field {
                    apart(&all.signs.iter().copied().chain([all.writes]).collect::<Vec<_>>(), field);
                }
            }
        }
    }

    #[test]
    fn buttons_that_fit_stand_in_a_row_and_others_below_each_other() {
        let tops = |buttons: &[i32]| layout(1.0, SIZE::default(), size(200, 20), buttons, 0, None, 0).buttons.iter().map(|b| b.top).collect::<Vec<_>>();
        let row = tops(&[30, 40]);
        assert_eq!(row[0], row[1]);
        let stack = tops(&[200, 200]);
        assert!(stack[1] >= stack[0] + BUTTON as i32);
    }

    #[test]
    fn a_line_too_long_loses_its_middle() {
        let font = Look::new(1.0).aside_font;
        let line: Vec<u16> = "Updating the accounting of the shop for last year, 12 min".encode_utf16().collect();
        assert_eq!(shortened(font, &line, 10_000), line);
        let short = String::from_utf16(&shortened(font, &line, 180)).unwrap();
        assert!(short.starts_with("Updating") && short.contains('…') && short.ends_with("12 min"), "{short}");
        assert!(shortened(font, &line, 1).is_empty());
    }

    #[test]
    fn nothing_to_write_is_no_reason_to_die() {
        let picture = Picture::new(50, 20);
        let font = Look::new(1.0).font;
        write(picture.dc, font, 0, &[], &RECT { right: 50, bottom: 20, ..Default::default() }, WORDS);
        assert_eq!(measure(font, &[], 100), SIZE::default());
    }

    #[test]
    fn long_words_are_shown_in_whole_lines_and_what_the_person_said_gets_half_as_many() {
        let mut sheet = Sheet::new(1.0);
        sheet.text = "word ".repeat(2000).encode_utf16().collect();
        sheet.mine = sheet.text.clone();
        sheet.arrange(40, 200, Some(1), &[], 300);
        let (text, said) = (sheet.layout.text, sheet.layout.said);
        assert!((200..=300).contains(&(text.bottom - text.top)) && (text.bottom - text.top) % sheet.line == 0);
        assert!((100..=150).contains(&(said.bottom - said.top)) && (said.bottom - said.top) % sheet.line == 0);
    }

    #[test]
    fn a_question_is_as_wide_as_its_words_or_its_buttons() {
        let mut sheet = Sheet::new(1.0);
        let units = |words: &str| words.encode_utf16().collect::<Vec<u16>>();
        sheet.text = units("Tea?");
        let (_, narrow, _) = sheet.wide(false, &[units("Yes")]);
        let (_, wide, _) = sheet.wide(false, &[units("Yes, a large one"), units("No")]);
        assert!(narrow < wide && wide < 280 && sheet.wide(true, &[]).1 == 280, "{narrow} {wide}");
    }
}
