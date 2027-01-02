//! Port of shared/cpp/warp.h and shared/cpp/warp.cpp (AbsentMotion, Apache-2.0).
use std::f64::consts::PI;

pub const MAX_PINS: usize = 32;
pub const MERGE_DISTANCE: f64 = 0.5;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub x: f32,
    pub y: f32,
    pub rest_x: f32,
    pub rest_y: f32,
    pub mode: i32,
    pub rotation: f32,
    pub scale: f32,
}

impl Default for Pin {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            rest_x: 0.0,
            rest_y: 0.0,
            mode: 0,
            rotation: 0.0,
            scale: 1.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub at: f32,
    pub beyond: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Start {
    pub at: f32,
    pub flip: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub cx: Vec<f64>,
    pub cy: Vec<f64>,
    pub center_x: f64,
    pub center_y: f64,
    pub ar: f64,
    pub ai: f64,
    pub tx: f64,
    pub ty: f64,
    pub power: f64,
}

impl Default for Bend {
    fn default() -> Self {
        Self {
            x: Vec::new(),
            y: Vec::new(),
            cx: Vec::new(),
            cy: Vec::new(),
            center_x: 0.0,
            center_y: 0.0,
            ar: 1.0,
            ai: 0.0,
            tx: 0.0,
            ty: 0.0,
            power: 0.75,
        }
    }
}

pub fn along(distance: f32, length: f32, closed: bool) -> Spot {
    if !(length > 0.0) || !distance.is_finite() {
        return Spot::default();
    }
    if closed {
        let mut d = distance % length;
        if d < 0.0 {
            d += length;
        }
        return Spot {
            at: d.min(length),
            beyond: 0.0,
        };
    }
    if distance < 0.0 {
        return Spot {
            at: 0.0,
            beyond: distance,
        };
    }
    if distance > length {
        return Spot {
            at: length,
            beyond: distance - length,
        };
    }
    Spot {
        at: distance,
        beyond: 0.0,
    }
}

pub fn anchor(align: i32, left: f32, right: f32) -> f32 {
    if align <= 0 {
        left
    } else if align >= 2 {
        right
    } else {
        (left + right) / 2.0
    }
}

pub fn top_start(x: &[f32], y: &[f32], length: f32) -> Start {
    let n = x.len().min(y.len());
    if n < 3 || !(length > 0.0) {
        return Start::default();
    }
    let mut area = 0.0_f64;
    let mut lowest = 0usize;
    for i in 0..n {
        let j = (i + 1) % n;
        area += f64::from(x[i]) * f64::from(y[j]) - f64::from(x[j]) * f64::from(y[i]);
        if y[i] < y[lowest] {
            lowest = i;
        }
    }
    let near = length * 1e-6 + 1e-4;
    let (mut c, mut s, mut ties) = (0.0_f64, 0.0_f64, 0i32);
    for (i, &yi) in y.iter().enumerate().take(n) {
        if !(yi <= y[lowest] + near) {
            continue;
        }
        let angle = 2.0 * PI * (i as f64) / (n as f64);
        c += angle.cos();
        s += angle.sin();
        ties += 1;
    }
    let mut step = s.atan2(c) / (2.0 * PI) * (n as f64);
    if ties == 1 {
        let before = y[(lowest + n - 1) % n];
        let at = y[lowest];
        let after = y[(lowest + 1) % n];
        let bend = before - 2.0 * at + after;
        let shift = if bend > 0.0 {
            (0.5 * (before - after) / bend).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        step = lowest as f64 + f64::from(shift);
    }
    let turn = (step / (n as f64) + 1.0) % 1.0;
    Start {
        at: (turn * f64::from(length)) as f32,
        flip: area < 0.0,
    }
}

pub fn at_rest(pins: &[Pin]) -> bool {
    pins.iter()
        .all(|p| (p.x - p.rest_x).abs() < 1e-4 && (p.y - p.rest_y).abs() < 1e-4)
}

pub fn power(falloff: f32) -> f64 {
    let a = (if falloff.is_finite() {
        f64::from(falloff)
    } else {
        1.0
    })
    .clamp(0.1, 4.0);
    0.5 + 0.5 / (1.0 + a)
}

fn solve_linear(a: &mut [f64], b: &mut [f64], n: usize) -> bool {
    for c in 0..n {
        let mut best = c;
        for r in (c + 1)..n {
            if a[r * n + c].abs() > a[best * n + c].abs() {
                best = r;
            }
        }
        if !(a[best * n + c].abs() > 1e-300) {
            return false;
        }
        if best != c {
            for k in 0..n {
                a.swap(c * n + k, best * n + k);
            }
            b.swap(c, best);
        }
        for r in (c + 1)..n {
            let f = a[r * n + c] / a[c * n + c];
            if f == 0.0 {
                continue;
            }
            for k in c..n {
                a[r * n + k] -= f * a[c * n + k];
            }
            b[r] -= f * b[c];
        }
    }
    for c in (0..n).rev() {
        let mut s = b[c];
        for k in (c + 1)..n {
            s -= a[c * n + k] * b[k];
        }
        b[c] = s / a[c * n + c];
        if !b[c].is_finite() {
            return false;
        }
    }
    true
}

pub fn solve(pins: &[Pin], falloff: f32) -> Bend {
    let mut bend = Bend {
        power: power(falloff),
        ..Bend::default()
    };
    struct Group {
        first_x: f64,
        first_y: f64,
        x: f64,
        y: f64,
        rest_x: f64,
        rest_y: f64,
        count: i32,
    }
    let mut groups: Vec<Group> = Vec::new();
    for p in pins.iter().take(MAX_PINS) {
        let (px, py) = (f64::from(p.x), f64::from(p.y));
        let found = groups.iter_mut().find(|g| {
            let dx = px - g.first_x;
            let dy = py - g.first_y;
            dx * dx + dy * dy < MERGE_DISTANCE * MERGE_DISTANCE
        });
        let g = match found {
            Some(g) => g,
            None => {
                groups.push(Group {
                    first_x: px,
                    first_y: py,
                    x: 0.0,
                    y: 0.0,
                    rest_x: 0.0,
                    rest_y: 0.0,
                    count: 0,
                });
                groups.last_mut().unwrap()
            }
        };
        g.x += px;
        g.y += py;
        g.rest_x += f64::from(p.rest_x);
        g.rest_y += f64::from(p.rest_y);
        g.count += 1;
    }
    let n = groups.len();
    if n == 0 {
        return bend;
    }
    let nf = n as f64;
    for g in &groups {
        let cf = f64::from(g.count);
        bend.center_x += g.x / cf / nf;
        bend.center_y += g.y / cf / nf;
    }
    let (mut qx, mut qy) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let (mut qx0, mut qy0) = (0.0_f64, 0.0_f64);
    for g in &groups {
        let cf = f64::from(g.count);
        let bx = g.x / cf - bend.center_x;
        let by = g.y / cf - bend.center_y;
        let rx = g.rest_x / cf - bend.center_x;
        let ry = g.rest_y / cf - bend.center_y;
        bend.x.push(bx);
        bend.y.push(by);
        qx.push(rx);
        qy.push(ry);
        qx0 += (rx - bx) / nf;
        qy0 += (ry - by) / nf;
    }
    bend.tx = qx0;
    bend.ty = qy0;
    if n == 1 {
        bend.x.clear();
        bend.y.clear();
        return bend;
    }
    let m = 2 * n + 4;
    let mut a = vec![0.0_f64; m * m];
    let mut b = vec![0.0_f64; m];
    for i in 0..n {
        for j in 0..n {
            let dx = bend.x[i] - bend.x[j];
            let dy = bend.y[i] - bend.y[j];
            let k = if i == j {
                0.0
            } else {
                (dx * dx + dy * dy).powf(bend.power)
            };
            a[2 * i * m + 2 * j] = k;
            a[(2 * i + 1) * m + 2 * j + 1] = k;
        }
        let row_x = [bend.x[i], -bend.y[i], 1.0, 0.0];
        let row_y = [bend.y[i], bend.x[i], 0.0, 1.0];
        for k in 0..4 {
            a[2 * i * m + 2 * n + k] = row_x[k];
            a[(2 * n + k) * m + 2 * i] = row_x[k];
            a[(2 * i + 1) * m + 2 * n + k] = row_y[k];
            a[(2 * n + k) * m + 2 * i + 1] = row_y[k];
        }
        b[2 * i] = qx[i];
        b[2 * i + 1] = qy[i];
    }
    if !solve_linear(&mut a, &mut b, m) {
        bend.x.clear();
        bend.y.clear();
        return bend;
    }
    for i in 0..n {
        bend.cx.push(b[2 * i]);
        bend.cy.push(b[2 * i + 1]);
    }
    bend.ar = b[2 * n];
    bend.ai = b[2 * n + 1];
    bend.tx = b[2 * n + 2];
    bend.ty = b[2 * n + 3];
    bend
}

pub fn source(bend: &Bend, x: f64, y: f64) -> (f64, f64) {
    let m = Motion {
        center_x: bend.center_x,
        center_y: bend.center_y,
        ar: bend.ar,
        ai: bend.ai,
        tx: bend.tx,
        ty: bend.ty,
        power: bend.power,
    };
    source_slices(&m, &bend.x, &bend.y, &bend.cx, &bend.cy, x, y)
}

/// The scalar part of a `Bend`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub center_x: f64,
    pub center_y: f64,
    pub ar: f64,
    pub ai: f64,
    pub tx: f64,
    pub ty: f64,
    pub power: f64,
}

fn source_slices(m: &Motion, px: &[f64], py: &[f64], cx: &[f64], cy: &[f64], x: f64, y: f64) -> (f64, f64) {
    let vx = x - m.center_x;
    let vy = y - m.center_y;
    let mut sx = m.ar * vx - m.ai * vy + m.tx;
    let mut sy = m.ai * vx + m.ar * vy + m.ty;
    for (((&px, &py), &cx), &cy) in px.iter().zip(py).zip(cx).zip(cy) {
        let dx = px - vx;
        let dy = py - vy;
        let r = (dx * dx + dy * dy).powf(m.power);
        sx += cx * r;
        sy += cy * r;
    }
    (sx + m.center_x, sy + m.center_y)
}

pub fn mesh_angles(pins: &[Pin]) -> Vec<f32> {
    let mut angles = vec![0.0_f32; pins.len() * 2];
    for (i, p) in pins.iter().enumerate() {
        if p.mode == 1 {
            angles[2 * i] = -p.rotation * 0.017_453_292_52;
            continue;
        }
        if p.mode == 2 || (p.x - p.rest_x).hypot(p.y - p.rest_y) < 1e-4 {
            continue;
        }
        let mut best = 1e100_f64;
        for (j, q) in pins.iter().enumerate() {
            if i == j {
                continue;
            }
            let rx = f64::from(q.rest_x - p.rest_x);
            let ry = f64::from(q.rest_y - p.rest_y);
            let dx = f64::from(q.x - p.x);
            let dy = f64::from(q.y - p.y);
            let r = rx * rx + ry * ry;
            if r < best && r > 1e-4 && dx * dx + dy * dy > 1e-4 {
                best = r;
                angles[2 * i] = (ry.atan2(rx) - dy.atan2(dx)) as f32;
            }
        }
    }
    for i in 0..pins.len() {
        let a = angles[2 * i];
        angles[2 * i] = a.cos();
        angles[2 * i + 1] = a.sin();
    }
    angles
}

pub fn mesh_source(pins: &[Pin], angles: &[f32], falloff: f32, x: f64, y: f64) -> (f64, f64) {
    if pins.is_empty() {
        return (x, y);
    }
    let (mut sum, mut sx, mut sy) = (0.0_f64, 0.0_f64, 0.0_f64);
    let power = (if falloff.is_finite() {
        f64::from(falloff)
    } else {
        1.0
    })
    .clamp(0.1, 4.0)
        * 0.5
        + 0.75;
    for (i, p) in pins.iter().enumerate() {
        let dx = x - f64::from(p.x);
        let dy = y - f64::from(p.y);
        let r = dx * dx + dy * dy;
        if r < 1e-12 {
            return (f64::from(p.rest_x), f64::from(p.rest_y));
        }
        let weight = if power == 1.25 {
            1.0 / (r * r.sqrt().sqrt())
        } else {
            1.0 / r.powf(power)
        };
        let c = f64::from(angles[2 * i]);
        let s = f64::from(angles[2 * i + 1]);
        let scale = if p.mode == 1 {
            1.0 / f64::from(p.scale)
        } else {
            1.0
        };
        sx += weight * (f64::from(p.rest_x) + scale * (c * dx - s * dy));
        sy += weight * (f64::from(p.rest_y) + scale * (s * dx + c * dy));
        sum += weight;
    }
    (sx / sum, sy / sum)
}

/// C ABI used by shared/cpp/warp_rust.cpp. Pointers must be valid for the given lengths.
pub mod ffi {
    use super::*;

    /// # Safety
    /// `data` is valid for `n` values, or `n` is 0.
    unsafe fn slice<'a, T>(data: *const T, n: usize) -> &'a [T] {
        if n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, n) } }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn am_warp_along(distance: f32, length: f32, closed: bool) -> Spot {
        along(distance, length, closed)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn am_warp_anchor(align: i32, left: f32, right: f32) -> f32 {
        anchor(align, left, right)
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_warp_top_start(x: *const f32, nx: usize, y: *const f32, ny: usize, length: f32) -> Start {
        top_start(unsafe { slice(x, nx) }, unsafe { slice(y, ny) }, length)
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_warp_at_rest(pins: *const Pin, n: usize) -> bool {
        at_rest(unsafe { slice(pins, n) })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn am_warp_power(falloff: f32) -> f64 {
        power(falloff)
    }

    /// `points` receives x, y, cx, cy: four rows of `MAX_PINS` values. Returns the length of `cx`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_warp_solve(pins: *const Pin, n: usize, falloff: f32, motion: *mut Motion, points: *mut f64) -> usize {
        let b = solve(unsafe { slice(pins, n) }, falloff);
        unsafe {
            motion.write(Motion { center_x: b.center_x, center_y: b.center_y, ar: b.ar, ai: b.ai, tx: b.tx, ty: b.ty, power: b.power });
            for (row, values) in [&b.x, &b.y, &b.cx, &b.cy].into_iter().enumerate() {
                std::ptr::copy_nonoverlapping(values.as_ptr(), points.add(row * MAX_PINS), values.len());
            }
        }
        b.cx.len()
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_warp_source(motion: *const Motion, px: *const f64, py: *const f64, cx: *const f64, cy: *const f64, n: usize, x: f64, y: f64, out: *mut f64) {
        unsafe {
            let (sx, sy) = source_slices(&*motion, slice(px, n), slice(py, n), slice(cx, n), slice(cy, n), x, y);
            out.write(sx);
            out.add(1).write(sy);
        }
    }

    /// `out` receives `2 * n` values.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_warp_mesh_angles(pins: *const Pin, n: usize, out: *mut f32) {
        let angles = mesh_angles(unsafe { slice(pins, n) });
        unsafe { std::ptr::copy_nonoverlapping(angles.as_ptr(), out, angles.len()) };
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_warp_mesh_source(pins: *const Pin, n: usize, angles: *const f32, falloff: f32, x: f64, y: f64, out: *mut f64) {
        let (sx, sy) = unsafe { mesh_source(slice(pins, n), slice(angles, 2 * n), falloff, x, y) };
        unsafe {
            out.write(sx);
            out.add(1).write(sy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tps_roundtrip_hits_pins() {
        let pins = [
            Pin { x: 10.0, y: 12.0, rest_x: 0.0, rest_y: 0.0, ..Pin::default() },
            Pin { x: 105.0, y: 5.0, rest_x: 100.0, rest_y: 0.0, ..Pin::default() },
            Pin { x: 95.0, y: 110.0, rest_x: 100.0, rest_y: 100.0, ..Pin::default() },
            Pin { x: 2.0, y: 95.0, rest_x: 0.0, rest_y: 100.0, ..Pin::default() },
        ];
        let bend = solve(&pins, 1.0);
        for p in &pins {
            let (sx, sy) = source(&bend, f64::from(p.x), f64::from(p.y));
            assert!((sx - f64::from(p.rest_x)).abs() < 1e-6);
            assert!((sy - f64::from(p.rest_y)).abs() < 1e-6);
        }
        let (sx, sy) = source(&bend, 50.0, 50.0);
        assert!((sx - 46.245010381).abs() < 1e-6, "sx={sx}");
        assert!((sy - 43.642788650).abs() < 1e-6, "sy={sy}");
        let angles = mesh_angles(&pins);
        let (mx, my) = mesh_source(&pins, &angles, 1.0, 50.0, 50.0);
        assert!((mx - 41.789322707).abs() < 1e-6, "mx={mx}");
        assert!((my - 43.870025182).abs() < 1e-6, "my={my}");
    }
}
