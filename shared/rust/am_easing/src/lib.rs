//! Port of shared/cpp/easing.cpp (AbsentMotion, Apache-2.0).
use std::f64::consts::PI;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Kind {
    #[default]
    Linear,
    CubicBezier,
    Bounce,
    Elastic,
    Cyclic,
    Random,
    Step,
    ElasticStep,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Easing {
    pub kind: Kind,
    pub p: [f32; 8],
    pub count: usize,
    pub reversals: i32,
}

// Same cubic for value and slope of a Bezier from 0 to 1.
fn coefficients(a: f64, b: f64) -> (f64, f64, f64) {
    let c1 = 3.0 * a;
    let c2 = 3.0 * (b - a) - c1;
    (c1, c2, 1.0 - c1 - c2)
}

fn bezier_at(a: f64, b: f64, s: f64) -> f64 {
    let (c1, c2, c3) = coefficients(a, b);
    ((c3 * s + c2) * s + c1) * s
}

fn bezier_slope(a: f64, b: f64, s: f64) -> f64 {
    let (c1, c2, c3) = coefficients(a, b);
    (3.0 * c3 * s + 2.0 * c2) * s + c1
}

fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, u: f64) -> f64 {
    let x1 = x1.max(0.0).min(1.0);
    let x2 = x2.max(0.0).min(1.0);
    if u <= 0.0 {
        let slope = if x1 > 0.0 {
            y1 / x1
        } else if y1 == 0.0 && x2 > 0.0 {
            y2 / x2
        } else {
            0.0
        };
        return u * slope;
    }
    if u >= 1.0 {
        let slope = if x2 < 1.0 {
            (y2 - 1.0) / (x2 - 1.0)
        } else if y2 == 1.0 && x1 < 1.0 {
            (y1 - 1.0) / (x1 - 1.0)
        } else {
            0.0
        };
        return 1.0 + (u - 1.0) * slope;
    }
    let mut s = u;
    let mut found = false;
    for _ in 0..8 {
        let miss = bezier_at(x1, x2, s) - u;
        if miss.abs() < 1e-5 {
            found = (0.0..=1.0).contains(&s);
            break;
        }
        let slope = bezier_slope(x1, x2, s);
        if slope.abs() < 1e-6 {
            break;
        }
        s -= miss / slope;
    }
    if !found {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..60 {
            s = (lo + hi) / 2.0;
            if bezier_at(x1, x2, s) < u {
                lo = s;
            } else {
                hi = s;
            }
        }
    }
    bezier_at(y1, y2, s)
}

const MIN_BOUNCE: f64 = 0.0055;
const BOUNCE_SLACK: f64 = 1e-6;

fn bounce(l: f64, b: f64, u: f64) -> f64 {
    if !(l > 0.0) {
        return u;
    }
    let drop = l / 2.0;
    if u < drop {
        return (u / drop) * (u / drop);
    }
    let (mut start, mut length, mut height) = (drop, l * b, b);
    for _ in 0..10000 {
        let fits = start + length <= 1.0 + BOUNCE_SLACK
            || (u < 1.0 && length >= 0.1 && 3.0 * (1.0 - start) >= length);
        if !(height >= MIN_BOUNCE && fits) {
            break;
        }
        if u < start + length {
            return 1.0 - 4.0 * height * (u - start) * (start + length - u) / (length * length);
        }
        start += length;
        length *= b;
        height *= b;
    }
    1.0
}

fn elastic(a: f64, c: f64, d: f64, u: f64) -> f64 {
    if !(a > 0.0) {
        return u;
    }
    let power = 1.0 + 15.0 * c * c;
    let ring = |t: f64| 1.0 - d * (1.0 - t).abs().powf(power) * (PI * t / a).cos();
    let x = u / a;
    if x >= 1.0 {
        return ring(u);
    }
    let fade = x * x * x;
    fade * ring(u) + (1.0 - fade) * ring(a) * (1.0 - (PI * x).cos()) / 2.0
}

fn cyclic(a: f64, b: f64, c: f64, d: f64, pause: f64, alt: f64, u: f64) -> f64 {
    if !(a > 0.0) {
        return u;
    }
    let scaled = u / a;
    let cycle = scaled.floor() as i64;
    let phase = scaled - cycle as f64;
    let active = 1.0 - pause.max(0.0).min(0.9);
    let lp = if active > 1e-6 { phase / active } else { 0.0 };
    let blend = |s: f64| (1.0 - b) * (1.0 - (PI * s).cos()) / 2.0 + b * s;
    let wave = if alt >= 0.5 {
        if phase >= active {
            0.5
        } else if cycle & 1 == 0 {
            0.5 * (1.0 - blend(lp))
        } else {
            0.5 * (1.0 + blend(lp))
        }
    } else if phase >= active {
        0.0
    } else if c >= 1.0 - 1e-6 {
        blend(lp)
    } else if lp < c {
        blend(lp / c)
    } else {
        blend((1.0 - lp) / (1.0 - c))
    };
    d * u + (1.0 - d * u) * wave
}

fn random(e: &Easing, u: f64) -> f64 {
    let u = u.max(0.0).min(1.0);
    let param = |i: usize, default: f64| if e.count > i { f64::from(e.p[i]) } else { default };
    let (frequency, magnitude, seed) = (f64::from(e.p[0]), f64::from(e.p[1]), f64::from(e.p[2]));
    let attenuation = param(3, 0.5);
    let warp = param(4, 0.5);
    let tilt = param(5, 0.0);
    let k = 1.0 + 10.0 * (warp - 0.5).abs();
    let line = if warp < 0.5 { u.powf(k) } else { 1.0 - (1.0 - u).powf(k) };
    let trend = line + tilt * (1.0 - 2.0 * line);
    let ends = 1.0 - (1.0 - 2.0 * u).abs().powf(3.0);
    let envelope = (2.0 - 2.0 * attenuation).min(1.0) * u + (2.0 * attenuation).min(1.0) * (1.0 - u);
    let noise = simplex_noise2(frequency * 30.0 * u, seed * 10.0, false)
        + 0.5 * simplex_noise2(frequency * 60.0 * u, seed * 10.0 + 23453.234534, false);
    trend + magnitude * ends * envelope * envelope * noise
}

fn step(l: f64, smoothing: f64, u: f64) -> f64 {
    if !(l > 0.0) {
        return u;
    }
    let stair = (u / l).floor();
    let rise = smoothing * l;
    let into = u - stair * l - (l - rise);
    let mut up = 0.0;
    if rise > 0.0 && into > 0.0 {
        let x = into / rise;
        up = x * x * (3.0 - 2.0 * x);
    }
    l * (stair + up)
}

fn elastic_step(l: f64, magnitude: f64, u: f64) -> f64 {
    if !(l > 0.0) {
        return u;
    }
    let stair = (u / l).floor();
    if stair < 1.0 {
        return 0.0;
    }
    let spring = 1.0 - magnitude / 2.0;
    l * (stair - 1.0 + elastic(0.5 - 0.45 * magnitude, spring, spring, u / l - stair))
}

fn curve(e: &Easing, u: f64) -> f64 {
    let p = e.p.map(f64::from);
    let optional = |i: usize| if e.count > i { p[i] } else { 0.0 };
    match e.kind {
        Kind::Linear => u,
        Kind::CubicBezier => cubic_bezier(p[0], p[1], p[2], p[3], u),
        Kind::Bounce => bounce(p[0], p[1], u),
        Kind::Elastic => elastic(p[0], p[2], p[3], u),
        Kind::Cyclic => cyclic(p[0], p[1], p[2], p[3], optional(5), optional(6), u),
        Kind::Random => random(e, u),
        Kind::Step => step(p[0], p[1], u),
        Kind::ElasticStep => elastic_step(p[0], p[1], u),
    }
}

pub fn parse_easing(text: &str) -> Easing {
    let mut e = Easing::default();
    let mut words = text.split_ascii_whitespace();
    let mut name = "";
    for word in words.by_ref() {
        name = word;
        match word {
            "reverse" => e.reversals = e.reversals.saturating_add(1),
            "local" => {}
            _ => break,
        }
    }
    e.kind = match name {
        "cubicBezier" => Kind::CubicBezier,
        "bounce" => Kind::Bounce,
        "elastic" => Kind::Elastic,
        "cyclic" => Kind::Cyclic,
        "random" => Kind::Random,
        "step" => Kind::Step,
        "elasticStep" => Kind::ElasticStep,
        _ => return e,
    };
    // shortcut: numbers must be space separated ("1,2" stops here, C++ would still read the 1).
    for (slot, word) in e.p.iter_mut().zip(words) {
        match word.parse::<f32>() {
            Ok(v) if v.is_finite() => *slot = v,
            _ => break,
        }
        e.count += 1;
    }
    e
}

pub fn ease(easing: &Easing, time: f32) -> f32 {
    let mut u = if time.is_finite() {
        f64::from(time)
    } else if time > 0.0 {
        1.0
    } else {
        0.0
    };
    let reversed = easing.reversals & 1 == 1;
    if reversed {
        u = 1.0 - u;
    }
    let mut v = curve(easing, u);
    if !v.is_finite() {
        v = u;
    }
    if reversed {
        v = 1.0 - v;
    }
    v.max(f64::from(-f32::MAX)).min(f64::from(f32::MAX)) as f32
}

#[rustfmt::skip]
const TABLE: [u8; 256] = [
    151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225,
    140, 36, 103, 30, 69, 142, 8, 99, 37, 240, 21, 10, 23, 190, 6, 148,
    247, 120, 234, 75, 0, 26, 197, 62, 94, 252, 219, 203, 117, 35, 11, 32,
    57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125, 136, 171, 168, 68, 175,
    74, 165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83, 111, 229, 122,
    60, 211, 133, 230, 220, 105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54,
    65, 25, 63, 161, 1, 216, 80, 73, 209, 76, 132, 187, 208, 89, 18, 169,
    200, 196, 135, 130, 116, 188, 159, 86, 164, 100, 109, 198, 173, 186, 3, 64,
    52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118, 126, 255, 82, 85, 212,
    207, 206, 59, 227, 47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170, 213,
    119, 248, 152, 2, 44, 154, 163, 70, 221, 153, 101, 155, 167, 43, 172, 9,
    129, 22, 39, 253, 19, 98, 108, 110, 79, 113, 224, 232, 178, 185, 112, 104,
    218, 246, 97, 228, 251, 34, 242, 193, 238, 210, 144, 12, 191, 179, 162, 241,
    81, 51, 145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157,
    184, 84, 204, 176, 115, 121, 50, 45, 127, 4, 150, 254, 138, 236, 205, 93,
    222, 114, 67, 29, 24, 72, 243, 141, 128, 195, 78, 66, 215, 61, 156, 180,
];

const GRAD: [[f64; 2]; 12] = [
    [1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0], [1.0, 0.0], [-1.0, 0.0],
    [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [0.0, 1.0], [0.0, -1.0],
];

pub fn simplex_noise2(x: f64, y: f64, standard: bool) -> f64 {
    if !(x.abs() < 1e9 && y.abs() < 1e9) {
        return 0.0;
    }
    let perm = |i: usize| usize::from(TABLE[if standard { i & 255 } else { i % 255 }]);
    const F2: f64 = 0.36602540378443864676;
    const G2: f64 = 0.21132486540518711775;
    let skew = (x + y) * F2;
    let (i, j) = ((x + skew).floor(), (y + skew).floor());
    let unskew = (i + j) * G2;
    let (x0, y0) = (x - (i - unskew), y - (j - unskew));
    let i1 = usize::from(x0 > y0);
    let j1 = 1 - i1;
    let dx = [x0, x0 - i1 as f64 + G2, x0 - 1.0 + 2.0 * G2];
    let dy = [y0, y0 - j1 as f64 + G2, y0 - 1.0 + 2.0 * G2];
    let (ii, jj) = ((i as i32 & 255) as usize, (j as i32 & 255) as usize);
    let grad = [
        perm(ii + perm(jj)) % 12,
        perm(ii + i1 + perm(jj + j1)) % 12,
        perm(ii + 1 + perm(jj + 1)) % 12,
    ];
    let mut sum = 0.0;
    for c in 0..3 {
        let mut w = 0.5 - dx[c] * dx[c] - dy[c] * dy[c];
        if w > 0.0 {
            w *= w;
            sum += w * w * (GRAD[grad[c]][0] * dx[c] + GRAD[grad[c]][1] * dy[c]);
        }
    }
    70.0 * sum
}

/// C ABI used by shared/cpp/easing_rust.cpp. The layout of `CEasing` matches `am::Easing`.
pub mod ffi {
    use super::*;
    use std::ffi::{CStr, c_char};

    #[repr(C)]
    pub struct CEasing {
        pub kind: i32,
        pub p: [f32; 8],
        pub count: i32,
        pub reversals: i32,
    }

    const KINDS: [Kind; 8] = [
        Kind::Linear, Kind::CubicBezier, Kind::Bounce, Kind::Elastic,
        Kind::Cyclic, Kind::Random, Kind::Step, Kind::ElasticStep,
    ];

    /// # Safety
    /// `text` is null or a NUL-terminated string; `out` points to a writable `CEasing`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_parse_easing(text: *const c_char, out: *mut CEasing) {
        let e = if text.is_null() {
            Easing::default()
        } else {
            parse_easing(&unsafe { CStr::from_ptr(text) }.to_string_lossy())
        };
        let c = CEasing { kind: e.kind as i32, p: e.p, count: e.count as i32, reversals: e.reversals };
        unsafe { out.write(c) };
    }

    /// # Safety
    /// `easing` points to a valid `CEasing`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_ease(easing: *const CEasing, time: f32) -> f32 {
        let c = unsafe { &*easing };
        let e = Easing {
            kind: KINDS.get(c.kind as usize).copied().unwrap_or_default(),
            p: c.p,
            count: c.count.clamp(0, 8) as usize,
            reversals: c.reversals,
        };
        ease(&e, time)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn am_simplex_noise2(x: f64, y: f64, standard: bool) -> f64 {
        simplex_noise2(x, y, standard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values come from the C++ version.
    #[test]
    fn matches_cpp() {
        let cases: [(&str, f32, f32); 7] = [
            ("cubicBezier 0.42 0 0.58 1", 0.25, 0.129161909),
            ("bounce 0.5 0.5", 0.7, 0.939999998),
            ("elastic 0.3 0 0.5 0.5", 0.4, 1.02208805),
            ("cyclic 0.3 0.5 0.5 0", 0.4, 0.708333254),
            ("random 0.5 0.5 0.3", 0.6, 0.435365468),
            ("reverse step 0.25 0.5", 0.3, 0.338000029),
            ("elasticStep 0.25 0.5", 0.6, 0.500215054),
        ];
        for (text, time, want) in cases {
            let got = ease(&parse_easing(text), time);
            assert!((got - want).abs() < 1e-5, "{text}: {got} != {want}");
        }
    }
}
