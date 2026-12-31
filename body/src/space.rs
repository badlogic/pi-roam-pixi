//! Places and turnings in the space he is modelled in: x right, y up, z towards the viewer, the ground at y = 0, in the
//! units of the Pi logo, which is 560 wide and high.

pub type V3 = [f32; 3];
/// A turning: where x, y and z go.
pub type Turn = [V3; 3];

pub const DEGREE: f32 = std::f32::consts::PI / 180.0;
pub const UPRIGHT: Turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn times(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn long(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// `a` made 1 long.
pub fn unit(a: V3) -> V3 {
    times(a, 1.0 / long(a).max(1e-9))
}

pub fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

pub fn between(a: V3, b: V3, part: f32) -> V3 {
    [0, 1, 2].map(|i| mix(a[i], b[i], part))
}

pub fn turned(t: &Turn, v: V3) -> V3 {
    [0, 1, 2].map(|i| t[0][i] * v[0] + t[1][i] * v[1] + t[2][i] * v[2])
}

/// First `b`, then `a`.
pub fn both(a: &Turn, b: &Turn) -> Turn {
    b.map(|column| turned(a, column))
}

/// Nods: forward when above 0.
pub fn pitch(a: f32) -> Turn {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]
}

/// Turns to the viewer's right when above 0.
pub fn yaw(a: f32) -> Turn {
    let (s, c) = a.sin_cos();
    [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]]
}

/// Leans to the viewer's left when above 0.
pub fn roll(a: f32) -> Turn {
    let (s, c) = a.sin_cos();
    [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// Smooth hills and hollows between -1 and 1, about one to a unit. With `every` they repeat after so many in x and y.
pub fn hills(at: V3, every: i32) -> f32 {
    let cell = at.map(|v| v.floor() as i32);
    let part = [0, 1, 2].map(|i| {
        let k = at[i] - cell[i] as f32;
        k * k * k * (k * (k * 6.0 - 15.0) + 10.0)
    });
    let round = |v: i32| if every > 0 { v.rem_euclid(every) } else { v };
    let height = |x: i32, y: i32, z: i32| {
        let n = round(cell[0] + x).wrapping_mul(374_761_393) ^ round(cell[1] + y).wrapping_mul(668_265_263) ^ (cell[2] + z).wrapping_mul(1_274_126_177);
        let n = (n ^ (n as u32 >> 13) as i32).wrapping_mul(1_103_515_245) as u32;
        (n ^ n >> 16) as f32 / 2_147_483_648.0 - 1.0
    };
    let row = |y: i32, z: i32| mix(height(0, y, z), height(1, y, z), part[0]);
    let flat = |z: i32| mix(row(0, z), row(1, z), part[1]);
    mix(flat(0), flat(1), part[2])
}

/// Goes up to 1, stays, and comes back within `long` seconds, once in every `every`; `off` moves when.
pub fn now_and_then(t: f32, every: f32, long: f32, off: f32) -> f32 {
    let x = (t + off).rem_euclid(every);
    if x > long { 0.0 } else { (x.min(long - x) / 0.28).min(1.0) }
}

/// 0 to 1 with a soft start and end.
pub fn soft(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
