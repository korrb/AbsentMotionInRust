//! Port of shared/cpp/cutout.h and shared/cpp/cutout.cpp (AbsentMotion, Apache-2.0).
use std::sync::atomic::{AtomicBool, Ordering};

const BAND: usize = 256;
const FINE: usize = 8;
const PRECISION: i32 = 22;
const CHANNELS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letterbox {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

struct Taps {
    i0: Vec<usize>,
    i1: Vec<usize>,
    f: Vec<f32>,
}

impl Taps {
    fn new(n_out: usize, n_in: usize, lo: usize, hi: usize) -> Self {
        let len = hi - lo;
        let mut i0 = Vec::with_capacity(len);
        let mut i1 = Vec::with_capacity(len);
        let mut f = Vec::with_capacity(len);
        for i in lo..hi {
            let s = (((i as f32) + 0.5) * (n_in as f32) / (n_out as f32) - 0.5).max(0.0);
            let a = (s as usize).min(n_in - 1);
            i0.push(a);
            i1.push((a + 1).min(n_in - 1));
            f.push(s - a as f32);
        }
        Self { i0, i1, f }
    }
}

#[inline]
fn mix(a00: f32, a01: f32, a10: f32, a11: f32, fx: f32, fy: f32) -> f32 {
    (a00 * (1.0 - fx) + a01 * fx) * (1.0 - fy) + (a10 * (1.0 - fx) + a11 * fx) * fy
}

#[inline]
fn byte(v: f32) -> u8 {
    (v * 255.0).round_ties_even().clamp(0.0, 255.0) as u8
}

struct Weights {
    start: Vec<usize>,
    count: Vec<usize>,
    k: Vec<i32>,
    span: usize,
}

impl Weights {
    fn new(in_size: usize, out_size: usize) -> Self {
        let scale = in_size as f64 / out_size as f64;
        let filter = scale.max(1.0);
        let support = 0.5 * filter;
        let span = (0.5 * filter).ceil() as usize * 2 + 1;
        let mut start = vec![0usize; out_size];
        let mut count = vec![0usize; out_size];
        let mut k = vec![0i32; out_size * span];
        let mut w = vec![0.0_f64; span];
        for o in 0..out_size {
            let center = (o as f64 + 0.5) * scale;
            let lo = ((center - support + 0.5) as isize).max(0) as usize;
            let hi = (((center + support + 0.5) as isize).min(in_size as isize)).max(lo as isize)
                as usize;
            let n = (hi - lo).min(span);
            let mut sum = 0.0;
            for (x, slot) in w.iter_mut().enumerate().take(n) {
                let t = ((x + lo) as f64 - center + 0.5) / filter;
                *slot = if t > -0.5 && t <= 0.5 { 1.0 } else { 0.0 };
                sum += *slot;
            }
            start[o] = lo;
            count[o] = n;
            for (x, &wx) in w.iter().enumerate().take(n) {
                let norm = if sum != 0.0 { wx / sum } else { wx };
                k[o * span + x] = (0.5 + norm * ((1i64 << PRECISION) as f64)) as i32;
            }
        }
        Self {
            start,
            count,
            k,
            span,
        }
    }

    fn apply(&self, o: usize, src: &[u8], step: usize) -> u8 {
        let mut s: i64 = 1i64 << (PRECISION - 1);
        let weights = &self.k[o * self.span..];
        let base = self.start[o] * step;
        for x in 0..self.count[o] {
            s += i64::from(src[base + x * step]) * i64::from(weights[x]);
        }
        (s >> PRECISION).clamp(0, 255) as u8
    }
}

fn shrink(rgba: &[u8], stride: usize, width: usize, height: usize, w: usize, h: usize, out: &mut [f32]) {
    let across = Weights::new(width, w);
    let down = Weights::new(height, h);
    let mut rows = vec![0u8; height * w * 3];
    for y in 0..height {
        let row = &rgba[y * stride..];
        let dst = &mut rows[y * w * 3..];
        for x in 0..w {
            for c in 0..3 {
                dst[x * 3 + c] = across.apply(x, &row[c..], 4);
            }
        }
    }
    for y in 0..h {
        for x in 0..(w * 3) {
            out[y * w * 3 + x] = f32::from(down.apply(y, &rows[x..], w * 3)) / 255.0;
        }
    }
}

fn box_blur(src: &[f32], dst: &mut [f32], h: usize, w: usize, ch: usize, r: i32) {
    let line = w * ch;
    let mut tmp = vec![0.0_f32; h * line];
    let mut acc = vec![0.0_f64; line.max(ch)];
    let size = (2 * r + 1) as f64;
    let h_max = (h - 1) as i32;
    let w_max = (w - 1) as i32;
    for k in -r..=r {
        let ry = k.clamp(0, h_max) as usize;
        let row = &src[ry * line..];
        for j in 0..line {
            acc[j] += f64::from(row[j]);
        }
    }
    for y in 0..h {
        let out = &mut tmp[y * line..(y + 1) * line];
        let y_in = (y as i32 + r + 1).clamp(0, h_max) as usize;
        let y_gone = (y as i32 - r).clamp(0, h_max) as usize;
        let row_in = &src[y_in * line..];
        let row_gone = &src[y_gone * line..];
        for j in 0..line {
            out[j] = (acc[j] / size) as f32;
            acc[j] += f64::from(row_in[j]) - f64::from(row_gone[j]);
        }
    }
    for y in 0..h {
        let row = &tmp[y * line..(y + 1) * line];
        let out = &mut dst[y * line..(y + 1) * line];
        for c in 0..ch {
            let mut s = 0.0_f64;
            for k in -r..=r {
                let rx = k.clamp(0, w_max) as usize;
                s += f64::from(row[rx * ch + c]);
            }
            for x in 0..w {
                out[x * ch + c] = (s / size) as f32;
                let x_in = (x as i32 + r + 1).clamp(0, w_max) as usize;
                let x_gone = (x as i32 - r).clamp(0, w_max) as usize;
                s += f64::from(row[x_in * ch + c]) - f64::from(row[x_gone * ch + c]);
            }
        }
    }
}

fn low_fuse(image: &[f32], alpha: &[f32], w: usize, h: usize, fore: &mut [f32], back: &mut [f32]) {
    let count = w * h;
    let mut packed = vec![0.0_f32; count * CHANNELS];
    let mut boxed = vec![0.0_f32; count * CHANNELS];
    for (i, &a) in alpha.iter().enumerate().take(count) {
        let p = &mut packed[i * CHANNELS..(i + 1) * CHANNELS];
        p[0] = a;
        for c in 0..3 {
            p[1 + c] = image[i * 3 + c] * a;
            p[4 + c] = image[i * 3 + c] * (1.0 - a);
        }
    }
    let radius = (90.0 * w as f64 / 1024.0) as i32;
    box_blur(&packed, &mut boxed, h, w, CHANNELS, radius.max(2));
    for (i, &a) in alpha.iter().enumerate().take(count) {
        let s = &boxed[i * CHANNELS..(i + 1) * CHANNELS];
        for c in 0..3 {
            let f = s[1 + c] / (s[0] + 1e-5);
            let b = s[4 + c] / ((1.0 - s[0]) + 1e-5);
            let e = image[i * 3 + c] - a * f - (1.0 - a) * b;
            fore[i * 3 + c] = (f + a * e).clamp(0.0, 1.0);
            back[i * 3 + c] = (b + (1.0 - a) * e).clamp(0.0, 1.0);
        }
    }
}

#[inline]
fn is_edge(a: f32) -> bool {
    a > 0.004 && a < 0.996
}

pub fn letterbox(width: i32, height: i32, size: i32) -> Letterbox {
    let scale = (f64::from(size) / f64::from(width)).min(f64::from(size) / f64::from(height));
    let w = ((f64::from(width) * scale + 0.5) as i32).max(1);
    let h = ((f64::from(height) * scale + 0.5) as i32).max(1);
    Letterbox {
        left: (size - w) / 2,
        top: (size - h) / 2,
        width: w,
        height: h,
    }
}

pub fn unpremultiply(rgba: &mut [u8], stride: usize, width: usize, height: usize) {
    for y in 0..height {
        let row = &mut rgba[y * stride..];
        for x in 0..width {
            let p = &mut row[x * 4..x * 4 + 4];
            let a = u32::from(p[3]);
            if a == 255 {
                continue;
            }
            for c in p.iter_mut().take(3) {
                *c = if a == 0 {
                    0
                } else {
                    ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8
                };
            }
        }
    }
}

pub fn net_input(
    rgba: &[u8],
    stride: usize,
    width: usize,
    height: usize,
    size: usize,
    box_: &Letterbox,
    planes: &mut [f32],
) {
    let plane = size * size;
    planes[..3 * plane].fill(0.5);
    let bw = box_.width as usize;
    let bh = box_.height as usize;
    let ys = Taps::new(bh, height, 0, bh);
    let xs = Taps::new(bw, width, 0, bw);
    for y in 0..bh {
        let r0 = &rgba[ys.i0[y] * stride..];
        let r1 = &rgba[ys.i1[y] * stride..];
        let fy = ys.f[y];
        let at = (box_.top as usize + y) * size + box_.left as usize;
        for x in 0..bw {
            let c0 = xs.i0[x] * 4;
            let c1 = xs.i1[x] * 4;
            let fx = xs.f[x];
            for c in 0..3 {
                planes[c * plane + at + x] = mix(
                    f32::from(r0[c0 + c]) / 255.0,
                    f32::from(r0[c1 + c]) / 255.0,
                    f32::from(r1[c0 + c]) / 255.0,
                    f32::from(r1[c1 + c]) / 255.0,
                    fx,
                    fy,
                );
            }
        }
    }
}

pub fn clean(alpha: &mut [f32], w: usize, h: usize) {
    let n = w * h;
    let reach = ((8.0 * w.max(h) as f64 / 1024.0).round() as usize).max(2);
    let inner = (reach / 2).max(1);
    let small = ((n as f64 * 0.0003) as usize).max(16);
    const CEIL: f32 = 0.12;
    const CORE: f32 = 0.6;
    const FAINT: f32 = 0.3;
    let mut label = vec![-1i32; n];
    let mut queue = vec![0usize; n];
    let mut alive = vec![0u8; n];
    let mut found = 0i32;
    for seed in 0..n {
        if alpha[seed] < CEIL || label[seed] >= 0 {
            continue;
        }
        let (mut head, mut tail, mut area, mut core) = (0usize, 0usize, 0usize, 0usize);
        let mut peak = 0.0_f32;
        queue[tail] = seed;
        tail += 1;
        label[seed] = 0;
        while head < tail {
            let at = queue[head];
            head += 1;
            area += 1;
            if alpha[at] >= CORE {
                core += 1;
            }
            peak = peak.max(alpha[at]);
            let x = at % w;
            let y = at / w;
            let next = [
                if x > 0 { Some(at - 1) } else { None },
                if x + 1 < w { Some(at + 1) } else { None },
                if y > 0 { Some(at - w) } else { None },
                if y + 1 < h { Some(at + w) } else { None },
            ];
            for to in next.into_iter().flatten() {
                if label[to] < 0 && alpha[to] >= CEIL {
                    label[to] = 0;
                    queue[tail] = to;
                    tail += 1;
                }
            }
        }
        let keep = core >= small || (peak >= FAINT && area >= small * 8);
        if keep {
            found += 1;
        }
        let mark = if keep { 1u8 } else { 2u8 };
        for &idx in &queue[..tail] {
            alive[idx] = mark;
        }
    }
    if found == 0 {
        return;
    }
    let far = (reach + 1).min(255) as u8;
    let mut dist: Vec<u8> = alive.iter().map(|&a| if a == 1 { 0 } else { far }).collect();
    let mut grown = vec![far; n];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut best = far;
            let lo = x.saturating_sub(reach);
            let hi = (x + reach).min(w - 1);
            for k in lo..=hi {
                if dist[row + k] == 0 {
                    best = best.min(k.abs_diff(x) as u8);
                }
            }
            grown[row + x] = best;
        }
    }
    for x in 0..w {
        for y in 0..h {
            let mut best = far;
            let lo = y.saturating_sub(reach);
            let hi = (y + reach).min(h - 1);
            for k in lo..=hi {
                let d = grown[k * w + x];
                if d < far {
                    best = best.min(d.max(k.abs_diff(y) as u8));
                }
            }
            dist[y * w + x] = best;
        }
    }
    for i in 0..n {
        if alive[i] == 2 {
            alpha[i] = 0.0;
        } else if alpha[i] < CEIL {
            let d = usize::from(dist[i]);
            if d >= reach {
                alpha[i] = 0.0;
            } else if d > inner {
                let t = (reach - d) as f32 / (reach - inner) as f32;
                alpha[i] *= t * t * (3.0 - 2.0 * t);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn refine(
    rgba: &mut [u8],
    stride: usize,
    width: usize,
    height: usize,
    alpha: &[f32],
    w: usize,
    h: usize,
    cancel: &AtomicBool,
) -> i32 {
    // An empty picture has no pixels to change, and slicing its rows would panic.
    if width == 0 || height == 0 {
        return i32::from(cancel.load(Ordering::Relaxed));
    }
    let low = w * h;
    let mut fore = vec![0.0_f32; low * 3];
    let mut back = vec![0.0_f32; low * 3];
    let mut al = vec![0.0_f32; (BAND + 2 * FINE) * width];
    let cols = Taps::new(width, w, 0, width);
    {
        let mut image = vec![0.0_f32; low * 3];
        shrink(rgba, stride, width, height, w, h, &mut image);
        low_fuse(&image, alpha, w, h, &mut fore, &mut back);
    }
    if cancel.load(Ordering::Relaxed) {
        return 1;
    }
    let mut y0 = 0;
    while y0 < height {
        if cancel.load(Ordering::Relaxed) {
            return 1;
        }
        let y1 = (y0 + BAND).min(height);
        let ya = y0.saturating_sub(FINE);
        let yb = (y1 + FINE).min(height);
        let n = yb - ya;
        let rows = Taps::new(height, h, ya, yb);
        for r in 0..n {
            let a0 = &alpha[rows.i0[r] * w..];
            let a1 = &alpha[rows.i1[r] * w..];
            let fy = rows.f[r];
            let out = &mut al[r * width..(r + 1) * width];
            for x in 0..width {
                let v = mix(
                    a0[cols.i0[x]],
                    a0[cols.i1[x]],
                    a1[cols.i0[x]],
                    a1[cols.i1[x]],
                    cols.f[x],
                    fy,
                );
                out[x] = if v > 0.999 {
                    1.0
                } else if v < 0.001 {
                    0.0
                } else {
                    v
                };
            }
        }
        let mut ex0 = width;
        let mut ex1: isize = -1;
        for y in y0..y1 {
            let row = &al[(y - ya) * width..(y - ya + 1) * width];
            for (x, &a) in row.iter().enumerate() {
                if is_edge(a) {
                    ex0 = ex0.min(x);
                    ex1 = ex1.max(x as isize);
                }
            }
        }
        if ex1 >= 0 {
            let ex1 = ex1 as usize;
            let c0 = ex0.saturating_sub(FINE);
            let c1 = (ex1 + FINE).min(width - 1);
            let span = ex1 - ex0 + 1;
            let wide = c1 - c0 + 1;
            let mut sums = vec![0.0_f32; CHANNELS * n * span];
            let mut prod = vec![0.0_f32; CHANNELS * wide];
            for r in 0..n {
                let f0 = &fore[rows.i0[r] * w * 3..];
                let f1 = &fore[rows.i1[r] * w * 3..];
                let b0 = &back[rows.i0[r] * w * 3..];
                let b1 = &back[rows.i1[r] * w * 3..];
                let arow = &al[r * width..];
                let fy = rows.f[r];
                for x in c0..=c1 {
                    let a = arow[x];
                    let i0 = cols.i0[x] * 3;
                    let i1 = cols.i1[x] * 3;
                    let fx = cols.f[x];
                    prod[x - c0] = a;
                    for c in 0..3 {
                        prod[(1 + c) * wide + x - c0] =
                            mix(f0[i0 + c], f0[i1 + c], f1[i0 + c], f1[i1 + c], fx, fy) * a;
                        prod[(4 + c) * wide + x - c0] =
                            mix(b0[i0 + c], b0[i1 + c], b1[i0 + c], b1[i1 + c], fx, fy) * (1.0 - a);
                    }
                }
                for ch in 0..CHANNELS {
                    let p = &prod[ch * wide..];
                    let out = &mut sums[(ch * n + r) * span..];
                    let mut s = 0.0_f64;
                    let w_max = (width - 1) as i32;
                    for k in -(FINE as i32)..=(FINE as i32) {
                        let idx = (ex0 as i32 + k).clamp(0, w_max) as usize - c0;
                        s += f64::from(p[idx]);
                    }
                    for x in ex0..=ex1 {
                        out[x - ex0] = (s / (2 * FINE + 1) as f64) as f32;
                        let x_in = (x + FINE + 1).min(c1) - c0;
                        let x_gone = (x as i32 - FINE as i32).clamp(0, w_max) as usize - c0;
                        s += f64::from(p[x_in]) - f64::from(p[x_gone]);
                    }
                }
            }
            for y in y0..y1 {
                let arow = &al[(y - ya) * width..];
                let px = &mut rgba[y * stride..];
                for x in ex0..=ex1 {
                    let a = arow[x];
                    if !is_edge(a) {
                        continue;
                    }
                    let mut s = [0.0_f32; CHANNELS];
                    let h_max = (height - 1) as i32;
                    for (ch, slot) in s.iter_mut().enumerate() {
                        let mut t = 0.0_f64;
                        for k in -(FINE as i32)..=(FINE as i32) {
                            let ry = (y as i32 + k).clamp(0, h_max) as usize - ya;
                            t += f64::from(sums[(ch * n + ry) * span + x - ex0]);
                        }
                        *slot = (t / (2 * FINE + 1) as f64) as f32;
                    }
                    let p = &mut px[x * 4..x * 4 + 4];
                    for c in 0..3 {
                        let f = s[1 + c] / (s[0] + 1e-5);
                        let b = s[4 + c] / ((1.0 - s[0]) + 1e-5);
                        let e = f32::from(p[c]) / 255.0 - a * f - (1.0 - a) * b;
                        p[c] = byte((f + a * e).clamp(0.0, 1.0));
                    }
                }
            }
        }
        for y in y0..y1 {
            let arow = &al[(y - ya) * width..];
            let px = &mut rgba[y * stride..];
            for (x, &av) in arow.iter().enumerate().take(width) {
                let a = i32::from(byte(av));
                let p = &mut px[x * 4 + 3];
                *p = if *p == 255 {
                    a as u8
                } else {
                    ((a * i32::from(*p) + 127) / 255) as u8
                };
            }
        }
        y0 += BAND;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterbox_and_unpremultiply() {
        let b = letterbox(1920, 1080, 512);
        assert_eq!(b.width, 512);
        assert_eq!(b.height, 288);
        assert_eq!(b.left, 0);
        assert_eq!(b.top, 112);

        let mut px = [128u8, 0, 64, 128];
        unpremultiply(&mut px, 4, 1, 1);
        assert_eq!(px, [255, 0, 128, 128]);
    }
}
