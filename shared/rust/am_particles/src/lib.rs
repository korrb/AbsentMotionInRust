//! Port of shared/cpp/particles.h and shared/cpp/particles.cpp (AbsentMotion, Apache-2.0).
use std::collections::HashMap;
use std::f64::consts::TAU;

const EARLY: f64 = 1e-3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(i32)]
pub enum Kind {
    #[default]
    Snow = 0,
    Sparks = 1,
    Confetti = 2,
    Bubbles = 3,
    Dust = 4,
    Hearts = 5,
    Stars = 6,
    Petals = 7,
    Layer = 8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(i32)]
pub enum Emitter {
    #[default]
    Point = 0,
    Line = 1,
    Area = 2,
    Outline = 3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(i32)]
pub enum Emission {
    #[default]
    Continuous = 0,
    Burst = 1,
    Beats = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(i32)]
pub enum Colouring {
    #[default]
    Single = 0,
    RandomMix = 1,
    OverLife = 2,
}

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub kind: i32,
    pub emission: i32,
    pub colouring: i32,
    pub beat_every: i32,
    pub follow: bool,
    pub prewarm: bool,
    pub depth: bool,
    pub rate: f32,
    pub count: f32,
    pub start: f32,
    pub every: f32,
    pub bpm: f32,
    pub lifetime: f32,
    pub life_variation: f32,
    pub speed: f32,
    pub speed_variation: f32,
    pub direction: f32,
    pub spread: f32,
    pub gravity: f32,
    pub wind: f32,
    pub drag: f32,
    pub swirl: f32,
    pub swirl_speed: f32,
    pub z_speed: f32,
    pub z_spread: f32,
    pub perspective: f32,
    pub size: f32,
    pub size_variation: f32,
    pub end_size: f32,
    pub spin: f32,
    pub spin_variation: f32,
    pub random_rotation: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub twinkle: f32,
    pub color_variation: f32,
    pub color: [f32; 3],
    pub color2: [f32; 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            kind: Kind::Snow as i32,
            emission: Emission::Continuous as i32,
            colouring: Colouring::Single as i32,
            beat_every: 1,
            follow: false,
            prewarm: true,
            depth: false,
            rate: 40.0,
            count: 100.0,
            start: 0.0,
            every: 0.0,
            bpm: 120.0,
            lifetime: 10.0,
            life_variation: 0.2,
            speed: 30.0,
            speed_variation: 0.5,
            direction: 90.0,
            spread: 40.0,
            gravity: 300.0,
            wind: 0.0,
            drag: 1.2,
            swirl: 18.0,
            swirl_speed: 0.25,
            z_speed: 0.0,
            z_spread: 0.0,
            perspective: 1.0,
            size: 1.0,
            size_variation: 0.6,
            end_size: 1.0,
            spin: 0.0,
            spin_variation: 0.5,
            random_rotation: 1.0,
            fade_in: 0.05,
            fade_out: 0.15,
            twinkle: 0.0,
            color_variation: 0.0,
            color: [1.0, 1.0, 1.0],
            color2: [1.0, 1.0, 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub angle: f32,
    pub size: f32,
    pub alpha: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub frame: i32,
    pub key: u64,
}

impl Default for Particle {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            angle: 0.0,
            size: 1.0,
            alpha: 1.0,
            r: 1.0,
            g: 1.0,
            b: 1.0,
            frame: 0,
            key: 0,
        }
    }
}

pub struct Field<'a> {
    pub seed: u64,
    pub unit: f32,
    pub rate_most: f32,
    pub life_most: f32,
    pub animated: bool,
    pub fps: f64,
    pub origin: f64,
    pub beats: &'a [f64],
    pub at: &'a dyn Fn(f64) -> Settings,
    pub emit: &'a dyn Fn(f64, f32, f32, f32) -> (f32, f32),
    pub orient: [f32; 9],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub since: f64,
    pub index: i64,
}

impl Default for Beat {
    fn default() -> Self {
        Self {
            since: 1e3,
            index: -1,
        }
    }
}

#[inline]
pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

#[inline]
fn unit(key: u64, channel: u64) -> f64 {
    let h = mix(key ^ mix(channel.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(0x632be59bd9b4e019)));
    (h >> 11) as f64 * (1.0 / 9007199254740992.0)
}

#[inline]
fn period(bpm: f64) -> f64 {
    60.0 / (if bpm.is_finite() { bpm } else { 120.0 }).clamp(20.0, 400.0)
}

#[inline]
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[inline]
fn clamp01(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

fn turn(c: &mut [f32; 3], turns: f64) {
    let a = turns * TAU;
    let k = a.cos();
    let s = a.sin() / 3.0_f64.sqrt();
    let m = (1.0 - k) / 3.0;
    let (r, g, b) = (f64::from(c[0]), f64::from(c[1]), f64::from(c[2]));
    c[0] = (r * (k + m) + g * (m - s) + b * (m + s)).clamp(0.0, 1.0) as f32;
    c[1] = (r * (m + s) + g * (k + m) + b * (m - s)).clamp(0.0, 1.0) as f32;
    c[2] = (r * (m - s) + g * (m + s) + b * (k + m)).clamp(0.0, 1.0) as f32;
}

#[inline]
pub fn capacity(kind: i32) -> usize {
    if kind == Kind::Layer as i32 {
        400
    } else {
        1500
    }
}

#[inline]
pub fn envelope(since: f64, decay: f64) -> f32 {
    let d = if decay.is_finite() { decay } else { 0.4 }.max(0.01);
    let x = since / d;
    if !(x >= 0.0) || x >= 1.0 {
        return if x < 0.0 { 1.0 } else { 0.0 };
    }
    ((1.0 - x) * (1.0 - x)) as f32
}

pub fn last_beat(beats: &[f64], seconds: f64, every: i32, offset: f64, bpm: f64) -> Beat {
    let mut out = Beat::default();
    let every = i64::from(every.max(1));
    let at = seconds - offset + EARLY;
    let (k, when) = if beats.is_empty() {
        let p = period(bpm);
        if !(at >= 0.0) {
            return out;
        }
        let mut k = (at / p).floor() as i64;
        k -= k % every;
        (k, k as f64 * p)
    } else {
        let pos = beats.partition_point(|&v| v <= at);
        let mut k = pos as i64 - 1;
        if k < 0 {
            return out;
        }
        k -= k % every;
        (k, beats[k as usize])
    };
    out.since = (seconds - offset - when).max(0.0);
    out.index = k / every;
    out
}

pub fn beats_between(
    beats: &[f64],
    from: f64,
    to: f64,
    every: i32,
    offset: f64,
    bpm: f64,
    out: &mut Vec<(f64, i64)>,
) {
    out.clear();
    let every = i64::from(every.max(1));
    let lo = from - offset;
    let hi = to - offset + EARLY;
    if !(hi >= lo) {
        return;
    }
    if beats.is_empty() {
        let p = period(bpm);
        let mut k = ((lo / p).ceil() as i64).max(0);
        k += (every - k % every) % every;
        while (k as f64) * p <= hi && out.len() < 4096 {
            out.push(((k as f64) * p + offset, k));
            k += every;
        }
        return;
    }
    let start = beats.partition_point(|&v| v < lo);
    for (k, &beat) in beats.iter().enumerate().skip(start) {
        if beat > hi {
            break;
        }
        if (k as i64) % every == 0 {
            out.push((beat + offset, k as i64));
        }
    }
}

pub fn simulate(f: &Field<'_>, t: f64, out: &mut Vec<Particle>) {
    out.clear();
    if !t.is_finite() {
        return;
    }
    let now = (f.at)(t);
    let cap = capacity(now.kind);
    let longest = (if f.life_most.is_finite() {
        f64::from(f.life_most)
    } else {
        0.0
    })
    .clamp(0.02, 120.0);
    let from = t - longest;
    let fps = f.fps.clamp(1.0, 240.0);
    let mut made: HashMap<i64, Settings> = HashMap::new();
    let mut settled = |b: f64| -> Settings {
        if !f.animated {
            return now;
        }
        let frame = (b * fps).floor() as i64;
        *made.entry(frame).or_insert_with(|| (f.at)(frame as f64 / fps))
    };
    let mut amount = |b: f64, room: usize| -> usize {
        let n = settled(b).count;
        if n.is_finite() {
            room.min(n.clamp(0.0, 100000.0).round() as usize)
        } else {
            0
        }
    };
    let mut births: Vec<(f64, u64)> = Vec::new();
    if now.emission == Emission::Continuous as i32 {
        let most = if f.rate_most.is_finite() {
            f64::from(f.rate_most).min(1000.0)
        } else {
            0.0
        };
        if most > 0.0 {
            let keep = (cap as f64 / (most * longest)).min(1.0);
            let last = (t * most).floor() as i64;
            let first = (from * most).floor() as i64 - 1;
            for k in first..=last {
                let key = mix(f.seed ^ mix(k as u64));
                let b = (k as f64 + unit(key, 0)) / most;
                if b > t || b < from || (!now.prewarm && b < 0.0) {
                    continue;
                }
                if unit(key, 1) * most >= f64::from(settled(b).rate) * keep {
                    continue;
                }
                births.push((b, key));
            }
        }
    } else if now.emission == Emission::Burst as i32 {
        let every = if now.every > 0.0 {
            f64::from(now.every).max(0.05)
        } else {
            0.0
        };
        let first = if now.start.is_finite() {
            f64::from(now.start).clamp(-1e9, 1e9)
        } else {
            0.0
        };
        let (j0, j1) = if every > 0.0 {
            (
                ((from - first) / every).ceil().max(0.0) as i64,
                ((t - first) / every).floor() as i64,
            )
        } else if first <= t && first >= from {
            (0, 0)
        } else {
            (0, -1)
        };
        let denom = if every > 0.0 {
            (longest / every).ceil() as usize
        } else {
            1
        };
        let share = (cap / denom.max(1)).max(1);
        for j in j0..=j1 {
            let b = first + (j as f64) * every;
            let n = amount(b, share);
            for m in 0..n {
                let key = mix(
                    f.seed
                        ^ mix((j as u64).wrapping_mul(0x100000001b3).wrapping_add(m as u64))
                        ^ 0xb5,
                );
                births.push((b, key));
            }
        }
    } else {
        let mut beats = Vec::new();
        beats_between(
            f.beats,
            f.origin + from,
            f.origin + t,
            now.beat_every,
            0.0,
            f64::from(now.bpm),
            &mut beats,
        );
        let mut room = cap;
        for &(beat_t, beat_idx) in beats.iter().rev() {
            if room == 0 {
                break;
            }
            let b = t.min(beat_t - f.origin);
            if !now.prewarm && b < 0.0 {
                continue;
            }
            let n = amount(b, room);
            room -= n;
            for m in 0..n {
                let key = mix(
                    f.seed
                        ^ mix(
                            (beat_idx as u64)
                                .wrapping_mul(0x100000001b3)
                                .wrapping_add(m as u64),
                        )
                        ^ 0xbe,
                );
                births.push((b, key));
            }
        }
        births.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    let unit_s = f64::from(f.unit);
    let gx = if now.wind.is_finite() {
        f64::from(now.wind)
    } else {
        0.0
    } * unit_s;
    let gy = if now.gravity.is_finite() {
        f64::from(now.gravity)
    } else {
        0.0
    } * unit_s;
    let k = if now.drag.is_finite() {
        f64::from(now.drag).clamp(0.0, 50.0)
    } else {
        0.0
    };
    let swirl = if now.swirl.is_finite() {
        f64::from(now.swirl.max(0.0))
    } else {
        0.0
    } * unit_s;
    let swirl_speed = if now.swirl_speed.is_finite() {
        f64::from(now.swirl_speed)
    } else {
        0.0
    };
    let fade_in = clamp01(now.fade_in);
    let fade_out = clamp01(now.fade_out);
    let twinkle = clamp01(now.twinkle);
    let end_size = if now.end_size.is_finite() {
        now.end_size.max(0.0)
    } else {
        1.0
    };

    out.reserve(births.len().min(cap));
    for (b, key) in births {
        let s = settled(b);
        let life = (f64::from(s.lifetime)
            * (1.0 + f64::from(clamp01(s.life_variation)) * (2.0 * unit(key, 2) - 1.0)))
            .max(0.02);
        let age = t - b;
        if !(age >= 0.0) || age >= life {
            continue;
        }
        let u = (age / life) as f32;
        let (ex, ey) = (f.emit)(b, unit(key, 3) as f32, unit(key, 4) as f32, s.direction);
        let heading =
            (f64::from(s.direction) + f64::from(s.spread) * (unit(key, 5) - 0.5)) * TAU / 360.0;
        let speed = (f64::from(s.speed)
            * (1.0 + f64::from(clamp01(s.speed_variation)) * (2.0 * unit(key, 6) - 1.0)))
            .max(0.0)
            * unit_s;
        let vx = speed * heading.cos();
        let vy = speed * heading.sin();
        let (f1, f2, fade) = if k * age < 1e-4 {
            (
                age - 0.5 * k * age * age,
                0.5 * age * age - k * age * age * age / 6.0,
                1.0 - k * age,
            )
        } else {
            let fade = (-k * age).exp();
            let f1 = (1.0 - fade) / k;
            let f2 = (age - f1) / k;
            (f1, f2, fade)
        };
        let mut x = f64::from(ex) + vx * f1 + gx * f2;
        let mut y = f64::from(ey) + vy * f1 + gy * f2;
        let mut dx = vx * fade + gx * f1;
        let mut dy = vy * fade + gy * f1;
        if swirl > 0.0 && swirl_speed != 0.0 {
            let radius = swirl * (0.5 + unit(key, 7));
            let w = TAU
                * swirl_speed
                * (0.6 + 0.8 * unit(key, 8))
                * if unit(key, 9) < 0.5 { -1.0 } else { 1.0 };
            let phase = TAU * unit(key, 10);
            let turn_a = w * age + phase;
            x += radius * (turn_a.cos() - phase.cos());
            y += radius * (turn_a.sin() - phase.sin());
            dx -= radius * w * turn_a.sin();
            dy += radius * w * turn_a.cos();
        }
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        let mut p = Particle::default();
        if now.depth {
            let z = (if s.z_spread.is_finite() {
                f64::from(s.z_spread)
            } else {
                0.0
            }) * unit_s
                * (2.0 * unit(key, 21) - 1.0)
                + (if s.z_speed.is_finite() {
                    f64::from(s.z_speed)
                } else {
                    0.0
                }) * unit_s
                    * f1;
            let m = f.orient;
            let ox = x - f64::from(ex);
            let oy = y - f64::from(ey);
            let rx = f64::from(m[0]) * ox + f64::from(m[1]) * oy + f64::from(m[2]) * z;
            let ry = f64::from(m[3]) * ox + f64::from(m[4]) * oy + f64::from(m[5]) * z;
            let rz = f64::from(m[6]) * ox + f64::from(m[7]) * oy + f64::from(m[8]) * z;
            let perspective = (if now.perspective.is_finite() {
                f64::from(now.perspective)
            } else {
                1.0
            })
            .clamp(0.0, 10.0);
            let scale = (1.0 / (1.0 + rz * perspective / (1080.0 * unit_s).max(1.0)).max(0.1))
                .clamp(0.1, 10.0);
            x = f64::from(ex) + rx * scale;
            y = f64::from(ey) + ry * scale;
            p.z = rz as f32;
            p.size = scale as f32;
        }
        p.key = key;
        p.x = x as f32;
        p.y = y as f32;
        if now.follow {
            p.angle = if dx * dx + dy * dy > 1e-9 {
                dy.atan2(dx)
            } else {
                heading
            } as f32;
        } else {
            let spread = clamp01(s.spin_variation);
            let spin = f64::from(s.spin)
                * (1.0 + f64::from(spread) * (2.0 * unit(key, 11) - 1.0))
                * if unit(key, 12) < 0.5 * f64::from(spread) {
                    -1.0
                } else {
                    1.0
                };
            p.angle = ((f64::from(clamp01(s.random_rotation)) * (unit(key, 13) - 0.5) * TAU
                + spin * age * TAU / 360.0)
                % TAU) as f32;
        }
        p.size *= s.size
            * (1.0 + clamp01(s.size_variation) * (2.0 * unit(key, 14) - 1.0) as f32).max(0.0)
            * (1.0 + (end_size - 1.0) * u);
        if !(p.size > 0.0) || !p.size.is_finite() {
            continue;
        }
        p.alpha = (if fade_in > 0.0 {
            smooth(u / fade_in)
        } else {
            1.0
        }) * (if fade_out > 0.0 {
            smooth((1.0 - u) / fade_out)
        } else {
            1.0
        });
        if twinkle > 0.0 {
            p.alpha *= 1.0
                - twinkle
                    * (0.5 + 0.5 * (TAU * ((1.5 + 2.5 * unit(key, 15)) * age + unit(key, 16))).sin())
                        as f32;
        }
        if !(p.alpha > 0.002) {
            continue;
        }
        let blend = if s.colouring == Colouring::RandomMix as i32 {
            unit(key, 17) as f32
        } else if s.colouring == Colouring::OverLife as i32 {
            u
        } else {
            0.0
        };
        let mut c = [0.0_f32; 3];
        for i in 0..3 {
            c[i] = clamp01(s.color[i] + (s.color2[i] - s.color[i]) * blend);
        }
        if s.color_variation > 0.0 {
            turn(&mut c, f64::from(clamp01(s.color_variation)) * (unit(key, 18) - 0.5));
        }
        p.r = c[0];
        p.g = c[1];
        p.b = c[2];
        if now.kind == Kind::Confetti as i32 {
            let flip = (TAU * ((0.6 + 1.6 * unit(key, 19)) * age + unit(key, 20)))
                .cos()
                .abs();
            p.frame = (((1.0 - flip) * 4.0) as i32).min(3);
        }
        out.push(p);
    }
    if out.len() > cap {
        let drop = out.len() - cap;
        out.drain(0..drop);
    }
    if now.depth {
        out.sort_by(|a, b| b.z.total_cmp(&a.z));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_simulation() {
        let s = Settings {
            rate: 10.0,
            lifetime: 2.0,
            ..Settings::default()
        };
        let f = Field {
            seed: 42,
            unit: 1.0,
            rate_most: 10.0,
            life_most: 2.0,
            animated: false,
            fps: 30.0,
            origin: 0.0,
            beats: &[],
            at: &|_| s,
            emit: &|_, u, v, _| (u * 100.0, v * 100.0),
            orient: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        };
        let mut a = Vec::new();
        let mut b = Vec::new();
        simulate(&f, 1.5, &mut a);
        simulate(&f, 1.5, &mut b);
        assert_eq!(a.len(), 19);
        assert_eq!(a, b);
        let p = a[0];
        assert_eq!(p.key, 12620977847676359676);
        assert!((p.x - 26.535151).abs() < 1e-4, "x={}", p.x);
        assert!((p.y - 377.374512).abs() < 1e-4, "y={}", p.y);
        assert!((p.angle - 0.834064).abs() < 1e-5, "angle={}", p.angle);
        assert!((p.size - 1.588843).abs() < 1e-5, "size={}", p.size);
        assert!((p.alpha - 0.366704).abs() < 1e-5, "alpha={}", p.alpha);
    }
}
