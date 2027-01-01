//! Port of shared/cpp/audio_dsp.h and shared/cpp/audio_dsp.cpp (AbsentMotion, Apache-2.0).
use std::f64::consts::PI;

#[inline]
fn bound(value: f64, low: f64, high: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        fallback
    }
}

#[inline]
fn rate(sample_rate: f64) -> f64 {
    bound(sample_rate, 8000.0, 192000.0, 48000.0)
}

#[inline]
fn clean(value: f64) -> f64 {
    if value.is_finite() && value.abs() >= 1.0e-24 {
        value
    } else {
        0.0
    }
}

#[inline]
fn output(value: f64) -> f32 {
    clean(value).clamp(-1.0e12, 1.0e12) as f32
}

#[inline]
fn db_gain(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[inline]
fn time_pole(milliseconds: f64, sample_rate: f64) -> f64 {
    (-1.0 / (milliseconds * 0.001 * sample_rate)).exp()
}

#[inline]
fn ramp_length(sample_rate: f64) -> i32 {
    (sample_rate * 0.015).round() as i32
}

fn time_control(control: &mut detail::Ramp, key: &mut f64, ms: f64, sample_rate: f64, samples: i32) {
    if ms != *key || samples == 0 {
        *key = ms;
        control.set(time_pole(ms, sample_rate), samples);
    }
}

pub trait Effect {
    fn prepare(&mut self, sample_rate: f64, max_block: i32);
    fn reset(&mut self);
    fn process(&mut self, data: &mut [f32], frames: usize);
}

pub mod detail {
    use super::{PI, bound, clean};

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Ramp {
        pub value: f64,
        pub target: f64,
        pub step: f64,
        pub remaining: i32,
    }

    impl Ramp {
        pub fn reset(&mut self, next_value: f64) {
            self.value = next_value;
            self.target = next_value;
            self.step = 0.0;
            self.remaining = 0;
        }

        pub fn set(&mut self, next_value: f64, samples: i32) {
            if samples <= 0 {
                self.reset(next_value);
            } else if next_value != self.target {
                self.target = next_value;
                self.remaining = samples;
                self.step = (self.target - self.value) / f64::from(samples);
            }
        }

        pub fn next(&mut self) -> f64 {
            if self.remaining > 0 {
                self.value += self.step;
                self.remaining -= 1;
                if self.remaining == 0 {
                    self.value = self.target;
                }
            }
            self.value
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Shape {
        LowShelf = 0,
        Peak = 1,
        HighShelf = 2,
        LowPass = 3,
        HighPass = 4,
    }

    #[derive(Clone, Debug, Default)]
    pub struct Biquad {
        pub coefficients: [Ramp; 5],
        pub history: [[f64; 4]; 2],
        pub key: [f64; 5],
        pub configured: bool,
    }

    impl Biquad {
        pub fn set(
            &mut self,
            shape: Shape,
            sample_rate: f64,
            frequency: f64,
            gain: f64,
            q: f64,
            samples: i32,
        ) {
            let frequency = bound(frequency, 20.0, 20000.0_f64.min(sample_rate * 0.45), 1000.0);
            let gain = bound(gain, -24.0, 24.0, 0.0);
            let q = bound(q, 0.1, 20.0, 0.70710678);
            let next_key = [shape as u8 as f64, sample_rate, frequency, gain, q];
            if self.configured && self.key == next_key && samples != 0 {
                return;
            }
            self.key = next_key;
            let angle = 2.0 * PI * frequency / sample_rate;
            let cosine = angle.cos();
            let alpha = angle.sin() / (2.0 * q);
            let amplitude = 10.0_f64.powf(gain / 40.0);
            let beta = 2.0 * amplitude.sqrt() * alpha;
            let (b0, b1, b2, a0, a1, a2) = match shape {
                Shape::Peak => (
                    1.0 + alpha * amplitude,
                    -2.0 * cosine,
                    1.0 - alpha * amplitude,
                    1.0 + alpha / amplitude,
                    -2.0 * cosine,
                    1.0 - alpha / amplitude,
                ),
                Shape::LowShelf => (
                    amplitude * ((amplitude + 1.0) - (amplitude - 1.0) * cosine + beta),
                    2.0 * amplitude * ((amplitude - 1.0) - (amplitude + 1.0) * cosine),
                    amplitude * ((amplitude + 1.0) - (amplitude - 1.0) * cosine - beta),
                    (amplitude + 1.0) + (amplitude - 1.0) * cosine + beta,
                    -2.0 * ((amplitude - 1.0) + (amplitude + 1.0) * cosine),
                    (amplitude + 1.0) + (amplitude - 1.0) * cosine - beta,
                ),
                Shape::HighShelf => (
                    amplitude * ((amplitude + 1.0) + (amplitude - 1.0) * cosine + beta),
                    -2.0 * amplitude * ((amplitude - 1.0) + (amplitude + 1.0) * cosine),
                    amplitude * ((amplitude + 1.0) + (amplitude - 1.0) * cosine - beta),
                    (amplitude + 1.0) - (amplitude - 1.0) * cosine + beta,
                    2.0 * ((amplitude - 1.0) - (amplitude + 1.0) * cosine),
                    (amplitude + 1.0) - (amplitude - 1.0) * cosine - beta,
                ),
                Shape::LowPass => {
                    let b = (1.0 - cosine) * 0.5;
                    (b, 1.0 - cosine, b, 1.0 + alpha, -2.0 * cosine, 1.0 - alpha)
                }
                Shape::HighPass => {
                    let b = (1.0 + cosine) * 0.5;
                    (b, -(1.0 + cosine), b, 1.0 + alpha, -2.0 * cosine, 1.0 - alpha)
                }
            };
            let values = [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
            let s = if self.configured { samples } else { 0 };
            for (c, &v) in self.coefficients.iter_mut().zip(&values) {
                c.set(v, s);
            }
            self.configured = true;
        }

        pub fn clear(&mut self) {
            self.history = [[0.0; 4]; 2];
        }

        pub fn tick(&mut self) {
            for c in &mut self.coefficients {
                c.next();
            }
        }

        pub fn run(&mut self, input: f64, channel: usize) -> f64 {
            let h = &mut self.history[channel];
            let c = &self.coefficients;
            let result = clean(
                c[0].value * input + c[1].value * h[0] + c[2].value * h[1]
                    - c[3].value * h[2]
                    - c[4].value * h[3],
            );
            h[1] = h[0];
            h[0] = clean(input);
            h[3] = h[2];
            h[2] = result;
            result
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct StereoBuffer {
        pub data: Vec<[f64; 2]>,
        pub position: usize,
    }

    impl StereoBuffer {
        pub fn prepare(&mut self, frames: usize) {
            self.data.clear();
            self.data.resize(frames.max(2), [0.0; 2]);
            self.position = 0;
        }

        pub fn clear(&mut self) {
            self.data.fill([0.0; 2]);
            self.position = 0;
        }

        pub fn write(&mut self, left: f64, right: f64) {
            self.data[self.position] = [clean(left), clean(right)];
        }

        pub fn read(&self, delay: f64, channel: usize) -> f64 {
            let len = self.data.len();
            let mut index = self.position as f64 - delay;
            if index < 0.0 {
                index += len as f64;
            }
            if index >= len as f64 {
                index -= len as f64;
            }
            let first = index as usize;
            let second = if first + 1 == len { 0 } else { first + 1 };
            let fraction = index - first as f64;
            self.data[first][channel] * (1.0 - fraction) + self.data[second][channel] * fraction
        }

        pub fn advance(&mut self) {
            self.position += 1;
            if self.position == self.data.len() {
                self.position = 0;
            }
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct Comb {
        pub data: Vec<f64>,
        pub position: usize,
        pub low: f64,
    }

    impl Comb {
        pub fn clear(&mut self) {
            self.data.fill(0.0);
            self.position = 0;
            self.low = 0.0;
        }

        pub fn run(&mut self, input: f64, feedback: f64, damping: f64) -> f64 {
            let delayed = self.data[self.position];
            self.low = clean(delayed * (1.0 - damping) + self.low * damping);
            self.data[self.position] = clean(input + self.low * feedback);
            self.position += 1;
            if self.position == self.data.len() {
                self.position = 0;
            }
            delayed
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct Allpass {
        pub data: Vec<f64>,
        pub position: usize,
    }

    impl Allpass {
        pub fn clear(&mut self) {
            self.data.fill(0.0);
            self.position = 0;
        }

        pub fn run(&mut self, input: f64) -> f64 {
            let delayed = self.data[self.position];
            let result = clean(delayed - input);
            self.data[self.position] = clean(input + delayed * 0.5);
            self.position += 1;
            if self.position == self.data.len() {
                self.position = 0;
            }
            result
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EqualizerBand {
    pub frequency: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EqualizerParams {
    pub low_shelf: EqualizerBand,
    pub peaks: [EqualizerBand; 3],
    pub high_shelf: EqualizerBand,
}

impl Default for EqualizerParams {
    fn default() -> Self {
        Self {
            low_shelf: EqualizerBand {
                frequency: 120.0,
                gain_db: 0.0,
                q: 0.70710678,
            },
            peaks: [
                EqualizerBand {
                    frequency: 400.0,
                    gain_db: 0.0,
                    q: 1.0,
                },
                EqualizerBand {
                    frequency: 1500.0,
                    gain_db: 0.0,
                    q: 1.0,
                },
                EqualizerBand {
                    frequency: 5000.0,
                    gain_db: 0.0,
                    q: 1.0,
                },
            ],
            high_shelf: EqualizerBand {
                frequency: 10000.0,
                gain_db: 0.0,
                q: 0.70710678,
            },
        }
    }
}

pub struct Equalizer {
    pub params: EqualizerParams,
    sample_rate: f64,
    ramp_samples: i32,
    filters: [detail::Biquad; 5],
}

impl Default for Equalizer {
    fn default() -> Self {
        Self {
            params: EqualizerParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            filters: std::array::from_fn(|_| detail::Biquad::default()),
        }
    }
}

impl Equalizer {
    fn configure(&mut self, samples: i32) {
        self.filters[0].set(
            detail::Shape::LowShelf,
            self.sample_rate,
            bound(f64::from(self.params.low_shelf.frequency), 20.0, 20000.0, 120.0),
            f64::from(self.params.low_shelf.gain_db),
            f64::from(self.params.low_shelf.q),
            samples,
        );
        const DEFAULTS: [f64; 3] = [400.0, 1500.0, 5000.0];
        for i in 0..3 {
            let b = self.params.peaks[i];
            self.filters[i + 1].set(
                detail::Shape::Peak,
                self.sample_rate,
                bound(f64::from(b.frequency), 20.0, 20000.0, DEFAULTS[i]),
                f64::from(b.gain_db),
                bound(f64::from(b.q), 0.1, 10.0, 1.0),
                samples,
            );
        }
        self.filters[4].set(
            detail::Shape::HighShelf,
            self.sample_rate,
            bound(f64::from(self.params.high_shelf.frequency), 20.0, 20000.0, 10000.0),
            f64::from(self.params.high_shelf.gain_db),
            f64::from(self.params.high_shelf.q),
            samples,
        );
    }
}

impl Effect for Equalizer {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.reset();
    }

    fn reset(&mut self) {
        for f in &mut self.filters {
            f.clear();
        }
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        for frame in 0..frames {
            for f in &mut self.filters {
                f.tick();
            }
            for ch in 0..2 {
                let mut value = clean(f64::from(data[2 * frame + ch]));
                for f in &mut self.filters {
                    value = f.run(value, ch);
                }
                data[2 * frame + ch] = output(value);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FiltersParams {
    pub low_pass: bool,
    pub high_pass: bool,
    pub low_pass_hz: f32,
    pub high_pass_hz: f32,
    pub resonance: f32,
    pub slope: i32,
    pub flat: bool,
}

impl Default for FiltersParams {
    fn default() -> Self {
        Self {
            low_pass: true,
            high_pass: false,
            low_pass_hz: 18000.0,
            high_pass_hz: 20.0,
            resonance: 0.70710678,
            slope: 12,
            flat: false,
        }
    }
}

pub struct Filters {
    pub params: FiltersParams,
    sample_rate: f64,
    ramp_samples: i32,
    low: [detail::Biquad; 2],
    high: [detail::Biquad; 2],
    low_mix: detail::Ramp,
    high_mix: detail::Ramp,
    second_mix: detail::Ramp,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            params: FiltersParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            low: std::array::from_fn(|_| detail::Biquad::default()),
            high: std::array::from_fn(|_| detail::Biquad::default()),
            low_mix: detail::Ramp::default(),
            high_mix: detail::Ramp::default(),
            second_mix: detail::Ramp::default(),
        }
    }
}

impl Filters {
    fn configure(&mut self, samples: i32) {
        let resonance = bound(f64::from(self.params.resonance), 0.1, 10.0, 0.70710678);
        let flat = self.params.flat && self.params.slope >= 24;
        let q = [
            if flat { 0.54119610 } else { resonance },
            if flat {
                resonance * 1.84775907
            } else {
                resonance
            },
        ];
        let low_hz = bound(f64::from(self.params.low_pass_hz), 20.0, 20000.0, 18000.0);
        let high_hz = bound(f64::from(self.params.high_pass_hz), 20.0, 20000.0, 20.0);
        for i in 0..2 {
            self.low[i].set(detail::Shape::LowPass, self.sample_rate, low_hz, 0.0, q[i], samples);
            self.high[i].set(detail::Shape::HighPass, self.sample_rate, high_hz, 0.0, q[i], samples);
        }
        self.low_mix.set(if self.params.low_pass { 1.0 } else { 0.0 }, samples);
        self.high_mix.set(if self.params.high_pass { 1.0 } else { 0.0 }, samples);
        self.second_mix.set(if self.params.slope >= 24 { 1.0 } else { 0.0 }, samples);
    }
}

impl Effect for Filters {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.reset();
    }

    fn reset(&mut self) {
        for f in &mut self.low {
            f.clear();
        }
        for f in &mut self.high {
            f.clear();
        }
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        for frame in 0..frames {
            for f in &mut self.low {
                f.tick();
            }
            for f in &mut self.high {
                f.tick();
            }
            let low_mix = self.low_mix.next();
            let high_mix = self.high_mix.next();
            let second = self.second_mix.next();
            for ch in 0..2 {
                let mut value = clean(f64::from(data[2 * frame + ch]));
                let high1 = self.high[0].run(value, ch);
                let high2 = self.high[1].run(high1, ch);
                value += high_mix * (high1 + second * (high2 - high1) - value);
                let low1 = self.low[0].run(value, ch);
                let low2 = self.low[1].run(low1, ch);
                value += low_mix * (low1 + second * (low2 - low1) - value);
                data[2 * frame + ch] = output(value);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReverbParams {
    pub room_size: f32,
    pub damping: f32,
    pub wet: f32,
    pub dry: f32,
    pub width: f32,
    pub pre_delay_ms: f32,
}

impl Default for ReverbParams {
    fn default() -> Self {
        Self {
            room_size: 0.5,
            damping: 0.5,
            wet: 0.3,
            dry: 1.0,
            width: 1.0,
            pre_delay_ms: 0.0,
        }
    }
}

pub struct Reverb {
    pub params: ReverbParams,
    sample_rate: f64,
    ramp_samples: i32,
    prepared: bool,
    combs: [[detail::Comb; 8]; 2],
    allpasses: [[detail::Allpass; 4]; 2],
    pre_delay: detail::StereoBuffer,
    controls: [detail::Ramp; 6],
}

impl Default for Reverb {
    fn default() -> Self {
        Self {
            params: ReverbParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            prepared: false,
            combs: std::array::from_fn(|_| std::array::from_fn(|_| detail::Comb::default())),
            allpasses: std::array::from_fn(|_| std::array::from_fn(|_| detail::Allpass::default())),
            pre_delay: detail::StereoBuffer::default(),
            controls: [detail::Ramp::default(); 6],
        }
    }
}

impl Reverb {
    fn configure(&mut self, samples: i32) {
        self.controls[0].set(0.7 + 0.28 * bound(f64::from(self.params.room_size), 0.0, 1.0, 0.5), samples);
        self.controls[1].set(0.4 * bound(f64::from(self.params.damping), 0.0, 1.0, 0.5), samples);
        self.controls[2].set(bound(f64::from(self.params.wet), 0.0, 1.0, 0.3), samples);
        self.controls[3].set(bound(f64::from(self.params.dry), 0.0, 1.0, 1.0), samples);
        self.controls[4].set(bound(f64::from(self.params.width), 0.0, 1.0, 1.0), samples);
        self.controls[5].set(
            bound(f64::from(self.params.pre_delay_ms), 0.0, 200.0, 0.0) * self.sample_rate * 0.001,
            samples,
        );
    }
}

impl Effect for Reverb {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        const COMB_LEN: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        const ALLPASS_LEN: [usize; 4] = [556, 441, 341, 225];
        for ch in 0..2 {
            for (i, &l) in COMB_LEN.iter().enumerate() {
                let len = (((l as f64) + 23.0 * ch as f64) * self.sample_rate / 44100.0).round()
                    as usize;
                self.combs[ch][i].data.clear();
                self.combs[ch][i].data.resize(len, 0.0);
            }
            for (i, &l) in ALLPASS_LEN.iter().enumerate() {
                let len = (((l as f64) + 23.0 * ch as f64) * self.sample_rate / 44100.0).round()
                    as usize;
                self.allpasses[ch][i].data.clear();
                self.allpasses[ch][i].data.resize(len, 0.0);
            }
        }
        self.pre_delay.prepare((self.sample_rate * 0.2).ceil() as usize + 2);
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        for ch in &mut self.combs {
            for c in ch {
                c.clear();
            }
        }
        for ch in &mut self.allpasses {
            for a in ch {
                a.clear();
            }
        }
        self.pre_delay.clear();
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        for frame in 0..frames {
            for c in &mut self.controls {
                c.next();
            }
            let left = clean(f64::from(data[2 * frame]));
            let right = clean(f64::from(data[2 * frame + 1]));
            self.pre_delay.write((left + right) * 0.015, 0.0);
            let input = self.pre_delay.read(self.controls[5].value, 0);
            self.pre_delay.advance();
            let mut wet = [0.0; 2];
            for (ch, slot) in wet.iter_mut().enumerate() {
                for c in &mut self.combs[ch] {
                    *slot += c.run(input, self.controls[0].value, self.controls[1].value);
                }
                for a in &mut self.allpasses[ch] {
                    *slot = a.run(*slot);
                }
            }
            let same = self.controls[2].value * (0.5 + 0.5 * self.controls[4].value);
            let cross = self.controls[2].value * (0.5 - 0.5 * self.controls[4].value);
            data[2 * frame] = output(left * self.controls[3].value + same * wet[0] + cross * wet[1]);
            data[2 * frame + 1] =
                output(right * self.controls[3].value + same * wet[1] + cross * wet[0]);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DelayParams {
    pub time_ms: f32,
    pub feedback: f32,
    pub mix: f32,
    pub ping_pong: bool,
    pub low_cut_hz: f32,
}

impl Default for DelayParams {
    fn default() -> Self {
        Self {
            time_ms: 250.0,
            feedback: 0.35,
            mix: 0.3,
            ping_pong: false,
            low_cut_hz: 80.0,
        }
    }
}

pub struct Delay {
    pub params: DelayParams,
    sample_rate: f64,
    ramp_samples: i32,
    prepared: bool,
    buffer: detail::StereoBuffer,
    low: [f64; 2],
    controls: [detail::Ramp; 6],
    cutoff_key: f64,
}

impl Default for Delay {
    fn default() -> Self {
        Self {
            params: DelayParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            prepared: false,
            buffer: detail::StereoBuffer::default(),
            low: [0.0; 2],
            controls: [detail::Ramp::default(); 6],
            cutoff_key: -1.0,
        }
    }
}

impl Delay {
    fn configure(&mut self, samples: i32) {
        self.controls[0].set(
            bound(f64::from(self.params.time_ms), 1.0, 2000.0, 250.0) * self.sample_rate * 0.001,
            samples,
        );
        self.controls[1].set(bound(f64::from(self.params.feedback), 0.0, 0.95, 0.35), samples);
        self.controls[2].set(bound(f64::from(self.params.mix), 0.0, 1.0, 0.3), samples);
        self.controls[3].set(if self.params.ping_pong { 1.0 } else { 0.0 }, samples);
        let cutoff = bound(f64::from(self.params.low_cut_hz), 0.0, 2000.0, 80.0);
        self.controls[5].set(if cutoff > 0.0 { 1.0 } else { 0.0 }, samples);
        if cutoff != self.cutoff_key || samples == 0 {
            self.cutoff_key = cutoff;
            self.controls[4].set(1.0 - (-2.0 * PI * cutoff / self.sample_rate).exp(), samples);
        }
    }
}

impl Effect for Delay {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.buffer.prepare((self.sample_rate * 2.0).ceil() as usize + 2);
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        self.buffer.clear();
        self.low = [0.0; 2];
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        for frame in 0..frames {
            for c in &mut self.controls {
                c.next();
            }
            let left = clean(f64::from(data[2 * frame]));
            let right = clean(f64::from(data[2 * frame + 1]));
            let delayed_l = self.buffer.read(self.controls[0].value, 0);
            let delayed_r = self.buffer.read(self.controls[0].value, 1);
            self.low[0] = clean(self.low[0] + self.controls[4].value * (delayed_l - self.low[0]));
            self.low[1] = clean(self.low[1] + self.controls[4].value * (delayed_r - self.low[1]));
            let fb_l = delayed_l - self.controls[5].value * self.low[0];
            let fb_r = delayed_r - self.controls[5].value * self.low[1];
            let ping = self.controls[3].value;
            let feedback = self.controls[1].value;
            let mix = self.controls[2].value;
            self.buffer.write(
                left + ping * ((left + right) * 0.5 - left)
                    + feedback * (fb_l + ping * (fb_r - fb_l)),
                right * (1.0 - ping) + feedback * (fb_r + ping * (fb_l - fb_r)),
            );
            self.buffer.advance();
            data[2 * frame] = output(left + mix * (delayed_l - left));
            data[2 * frame + 1] = output(right + mix * (delayed_r - right));
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CompressorParams {
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub knee_db: f32,
    pub makeup_db: f32,
}

impl Default for CompressorParams {
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            knee_db: 6.0,
            makeup_db: 0.0,
        }
    }
}

pub struct Compressor {
    pub params: CompressorParams,
    sample_rate: f64,
    ramp_samples: i32,
    envelope: f64,
    controls: [detail::Ramp; 6],
    time_keys: [f64; 2],
}

impl Default for Compressor {
    fn default() -> Self {
        Self {
            params: CompressorParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            envelope: 0.0,
            controls: [detail::Ramp::default(); 6],
            time_keys: [-1.0, -1.0],
        }
    }
}

impl Compressor {
    fn configure(&mut self, samples: i32) {
        self.controls[0].set(bound(f64::from(self.params.threshold_db), -80.0, 0.0, -18.0), samples);
        self.controls[1].set(bound(f64::from(self.params.ratio), 1.0, 20.0, 4.0), samples);
        time_control(
            &mut self.controls[2],
            &mut self.time_keys[0],
            bound(f64::from(self.params.attack_ms), 0.1, 200.0, 10.0),
            self.sample_rate,
            samples,
        );
        time_control(
            &mut self.controls[3],
            &mut self.time_keys[1],
            bound(f64::from(self.params.release_ms), 5.0, 2000.0, 100.0),
            self.sample_rate,
            samples,
        );
        self.controls[4].set(bound(f64::from(self.params.knee_db), 0.0, 24.0, 6.0), samples);
        self.controls[5].set(bound(f64::from(self.params.makeup_db), -24.0, 24.0, 0.0), samples);
    }
}

impl Effect for Compressor {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.reset();
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        const LN2_TO_DB: f64 = 6.020599913279624;
        const DB_TO_LOG2: f64 = 0.16609640474436812;
        for frame in 0..frames {
            for c in &mut self.controls {
                c.next();
            }
            let left = clean(f64::from(data[2 * frame]));
            let right = clean(f64::from(data[2 * frame + 1]));
            let peak = left.abs().max(right.abs());
            let pole = if peak > self.envelope {
                self.controls[2].value
            } else {
                self.controls[3].value
            };
            self.envelope = clean(peak + pole * (self.envelope - peak));
            let level = LN2_TO_DB * self.envelope.max(1.0e-20).log2();
            let over = level - self.controls[0].value;
            let knee = self.controls[4].value;
            let slope = 1.0 / self.controls[1].value - 1.0;
            let reduction = if over >= knee * 0.5 {
                slope * over
            } else if knee > 0.0 && over > -knee * 0.5 {
                slope * (over + knee * 0.5) * (over + knee * 0.5) / (2.0 * knee)
            } else {
                0.0
            };
            let gain = ((reduction + self.controls[5].value) * DB_TO_LOG2).exp2();
            data[2 * frame] = output(left * gain);
            data[2 * frame + 1] = output(right * gain);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct NoiseGateParams {
    pub threshold_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub range_db: f32,
}

impl Default for NoiseGateParams {
    fn default() -> Self {
        Self {
            threshold_db: -50.0,
            attack_ms: 5.0,
            hold_ms: 50.0,
            release_ms: 100.0,
            range_db: 80.0,
        }
    }
}

pub struct NoiseGate {
    pub params: NoiseGateParams,
    sample_rate: f64,
    ramp_samples: i32,
    gain: f64,
    hold_remaining: i32,
    controls: [detail::Ramp; 5],
    time_keys: [f64; 2],
}

impl Default for NoiseGate {
    fn default() -> Self {
        Self {
            params: NoiseGateParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            gain: 0.0,
            hold_remaining: 0,
            controls: [detail::Ramp::default(); 5],
            time_keys: [-1.0, -1.0],
        }
    }
}

impl NoiseGate {
    fn configure(&mut self, samples: i32) {
        self.controls[0].set(
            db_gain(bound(f64::from(self.params.threshold_db), -100.0, 0.0, -50.0)),
            samples,
        );
        time_control(
            &mut self.controls[1],
            &mut self.time_keys[0],
            bound(f64::from(self.params.attack_ms), 0.1, 200.0, 5.0),
            self.sample_rate,
            samples,
        );
        self.controls[2].set(
            bound(f64::from(self.params.hold_ms), 0.0, 1000.0, 50.0) * self.sample_rate * 0.001,
            samples,
        );
        time_control(
            &mut self.controls[3],
            &mut self.time_keys[1],
            bound(f64::from(self.params.release_ms), 5.0, 2000.0, 100.0),
            self.sample_rate,
            samples,
        );
        self.controls[4].set(
            db_gain(-bound(f64::from(self.params.range_db), 0.0, 100.0, 80.0)),
            samples,
        );
    }
}

impl Effect for NoiseGate {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.reset();
    }

    fn reset(&mut self) {
        self.hold_remaining = 0;
        self.configure(0);
        self.gain = self.controls[4].value;
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        for frame in 0..frames {
            for c in &mut self.controls {
                c.next();
            }
            let left = clean(f64::from(data[2 * frame]));
            let right = clean(f64::from(data[2 * frame + 1]));
            let above = left.abs().max(right.abs()) >= self.controls[0].value;
            if above {
                self.hold_remaining = self.controls[2].value.ceil() as i32;
            }
            let open = above || self.hold_remaining > 0;
            if !above && self.hold_remaining > 0 {
                self.hold_remaining -= 1;
            }
            let target = if open { 1.0 } else { self.controls[4].value };
            let pole = if open {
                self.controls[1].value
            } else {
                self.controls[3].value
            };
            self.gain = clean(target + pole * (self.gain - target));
            data[2 * frame] = output(left * self.gain);
            data[2 * frame + 1] = output(right * self.gain);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PitchShifterParams {
    pub semitones: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Head {
    position: f64,
    phase: i32,
}

pub struct PitchShifter {
    pub params: PitchShifterParams,
    sample_rate: f64,
    ramp_samples: i32,
    prepared: bool,
    grain: i32,
    search: i32,
    window: i32,
    mask: usize,
    written: i64,
    ring: Vec<[f32; 2]>,
    mono: Vec<f32>,
    shape: Vec<f32>,
    heads: [Head; 2],
    ratio: detail::Ramp,
}

impl Default for PitchShifter {
    fn default() -> Self {
        Self {
            params: PitchShifterParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            prepared: false,
            grain: 0,
            search: 0,
            window: 0,
            mask: 0,
            written: 0,
            ring: Vec::new(),
            mono: Vec::new(),
            shape: Vec::new(),
            heads: [Head::default(); 2],
            ratio: detail::Ramp::default(),
        }
    }
}

impl PitchShifter {
    fn configure(&mut self, samples: i32) {
        let semi = bound(f64::from(self.params.semitones), -12.0, 12.0, 0.0);
        self.ratio.set((semi / 12.0).exp2(), samples);
    }

    fn read(&self, position: f64, channel: usize) -> f64 {
        let base = position.floor() as i64;
        let t = position - base as f64;
        let at = |idx: i64| f64::from(self.ring[(idx as usize) & self.mask][channel]);
        let (y0, y1, y2, y3) = (at(base - 1), at(base), at(base + 1), at(base + 2));
        y1 + 0.5
            * t
            * (y2 - y0
                + t * (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3
                    + t * (3.0 * (y1 - y2) + y3 - y0)))
    }

    fn restart(&mut self, head_idx: usize) {
        const GUARD: i64 = 4;
        let ratio = self.ratio.value;
        let nominal = self.written
            - GUARD
            - i64::from(self.search)
            - ((ratio - 1.0).max(0.0) * f64::from(self.grain)).ceil() as i64;
        let end = self.heads[1 - head_idx].position.floor() as i64;
        let score = |shift: i32, stride: usize| -> f64 {
            let (mut cross, mut power) = (0.0, 0.0);
            let a = end - i64::from(self.window);
            let b = nominal + i64::from(shift) - i64::from(self.window);
            let mut j = 0;
            while j < self.window as usize {
                let x = f64::from(self.mono[((a + j as i64) as usize) & self.mask]);
                let y = f64::from(self.mono[((b + j as i64) as usize) & self.mask]);
                cross += x * y;
                power += y * y;
                j += stride;
            }
            cross / (power + 1.0e-9).sqrt()
        };
        let mut best = 0i32;
        let mut top = score(0, 2);
        let mut shift = -self.search;
        while shift <= self.search {
            let val = score(shift, 2);
            if val > top + 1.0e-12 {
                top = val;
                best = shift;
            }
            shift += 4;
        }
        let centre = best;
        top = score(centre, 1);
        for shift in (centre - 3)..=(centre + 3) {
            if shift == centre || shift < -self.search || shift > self.search {
                continue;
            }
            let val = score(shift, 1);
            if val > top + 1.0e-12 {
                top = val;
                best = shift;
            }
        }
        self.heads[head_idx].position = (nominal + i64::from(best)) as f64;
    }
}

impl Effect for PitchShifter {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.grain = 64.max(2 * (self.sample_rate * 0.0175).round() as i32);
        self.search = 8.max((self.sample_rate * 0.006).round() as i32);
        self.window = 16.max((self.sample_rate * 0.008).round() as i32);
        let need = (self.grain + 2 * self.search + self.window + 32) as usize;
        let mut size = 1usize;
        while size < need {
            size <<= 1;
        }
        self.mask = size - 1;
        self.ring.clear();
        self.ring.resize(size, [0.0; 2]);
        self.mono.clear();
        self.mono.resize(size, 0.0);
        self.shape.resize(self.grain as usize, 0.0);
        for (i, slot) in self.shape.iter_mut().enumerate() {
            *slot = (0.5 - 0.5 * (2.0 * PI * i as f64 / f64::from(self.grain)).cos()) as f32;
        }
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        self.ring.fill([0.0; 2]);
        self.mono.fill(0.0);
        self.written = 0;
        self.heads[0] = Head {
            position: 0.0,
            phase: 0,
        };
        self.heads[1] = Head {
            position: -1.0e9,
            phase: self.grain / 2,
        };
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        let lowest = 4.0 - self.mask as f64;
        for frame in 0..frames {
            self.ratio.next();
            let left = clean(f64::from(data[2 * frame]));
            let right = clean(f64::from(data[2 * frame + 1]));
            let slot = (self.written as usize) & self.mask;
            self.ring[slot] = [left as f32, right as f32];
            self.mono[slot] = (0.5 * (left + right)) as f32;
            self.written += 1;
            let newest = self.written as f64 - 3.0;
            let mut sum = [0.0; 2];
            for i in 0..2 {
                if self.heads[i].phase == 0 {
                    self.restart(i);
                }
                let pos = self.heads[i]
                    .position
                    .clamp(self.written as f64 + lowest, newest);
                self.heads[i].position = pos;
                let weight = f64::from(self.shape[self.heads[i].phase as usize]);
                sum[0] += weight * self.read(pos, 0);
                sum[1] += weight * self.read(pos, 1);
                self.heads[i].position += self.ratio.value;
                self.heads[i].phase += 1;
                if self.heads[i].phase == self.grain {
                    self.heads[i].phase = 0;
                }
            }
            data[2 * frame] = output(sum[0]);
            data[2 * frame + 1] = output(sum[1]);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VibratoParams {
    pub rate_hz: f32,
    pub depth: f32,
}

impl Default for VibratoParams {
    fn default() -> Self {
        Self {
            rate_hz: 5.0,
            depth: 0.3,
        }
    }
}

pub struct Vibrato {
    pub params: VibratoParams,
    sample_rate: f64,
    ramp_samples: i32,
    prepared: bool,
    phase: f64,
    buffer: detail::StereoBuffer,
    controls: [detail::Ramp; 2],
}

impl Default for Vibrato {
    fn default() -> Self {
        Self {
            params: VibratoParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            prepared: false,
            phase: 0.0,
            buffer: detail::StereoBuffer::default(),
            controls: [detail::Ramp::default(); 2],
        }
    }
}

impl Vibrato {
    fn configure(&mut self, samples: i32) {
        let hz = bound(f64::from(self.params.rate_hz), 0.5, 12.0, 5.0);
        let semitones = 2.0 * bound(f64::from(self.params.depth), 0.0, 1.0, 0.3);
        let step = 2.0 * PI * hz / self.sample_rate;
        self.controls[0].set(step, samples);
        self.controls[1].set((2.0_f64.powf(semitones / 12.0) - 1.0) / step, samples);
    }
}

impl Effect for Vibrato {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.buffer.prepare((self.sample_rate * 0.1).ceil() as usize + 4);
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        self.buffer.clear();
        self.phase = 0.0;
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        for frame in 0..frames {
            for c in &mut self.controls {
                c.next();
            }
            let delay = 1.0 + self.controls[1].value * (1.0 - self.phase.cos());
            let left = self.buffer.read(delay, 0);
            let right = self.buffer.read(delay, 1);
            self.buffer.write(f64::from(data[2 * frame]), f64::from(data[2 * frame + 1]));
            self.buffer.advance();
            self.phase += self.controls[0].value;
            if self.phase >= 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
            data[2 * frame] = output(left);
            data[2 * frame + 1] = output(right);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RingModulatorParams {
    pub frequency_hz: f32,
}

impl Default for RingModulatorParams {
    fn default() -> Self {
        Self {
            frequency_hz: 100.0,
        }
    }
}

pub struct RingModulator {
    pub params: RingModulatorParams,
    sample_rate: f64,
    ramp_samples: i32,
    prepared: bool,
    phase: f64,
    step: detail::Ramp,
}

impl Default for RingModulator {
    fn default() -> Self {
        Self {
            params: RingModulatorParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            prepared: false,
            phase: 0.0,
            step: detail::Ramp::default(),
        }
    }
}

impl RingModulator {
    fn configure(&mut self, samples: i32) {
        let hz = bound(f64::from(self.params.frequency_hz), 5.0, 5000.0, 100.0);
        self.step.set(2.0 * PI * hz / self.sample_rate, samples);
    }
}

impl Effect for RingModulator {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        for frame in 0..frames {
            let carrier = self.phase.sin();
            self.phase += self.step.next();
            if self.phase >= 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
            data[2 * frame] = output(clean(f64::from(data[2 * frame])) * carrier);
            data[2 * frame + 1] = output(clean(f64::from(data[2 * frame + 1])) * carrier);
        }
    }
}

#[inline]
fn log_cosh(x: f64) -> f64 {
    let ax = x.abs();
    ax + (-2.0 * ax).exp().ln_1p()
}

#[inline]
fn soft_clip(x: f64, before: f64) -> f64 {
    let step = x - before;
    if step.abs() < 1.0e-4 {
        (0.5 * (x + before)).tanh()
    } else {
        (log_cosh(x) - log_cosh(before)) / step
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DistortionParams {
    pub drive_db: f32,
    pub tone_hz: f32,
    pub level_db: f32,
}

impl Default for DistortionParams {
    fn default() -> Self {
        Self {
            drive_db: 24.0,
            tone_hz: 9000.0,
            level_db: -6.0,
        }
    }
}

pub struct Distortion {
    pub params: DistortionParams,
    sample_rate: f64,
    ramp_samples: i32,
    prepared: bool,
    last: [f64; 2],
    drive: detail::Ramp,
    level: detail::Ramp,
    tone: detail::Biquad,
}

impl Default for Distortion {
    fn default() -> Self {
        Self {
            params: DistortionParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            prepared: false,
            last: [0.0; 2],
            drive: detail::Ramp::default(),
            level: detail::Ramp::default(),
            tone: detail::Biquad::default(),
        }
    }
}

impl Distortion {
    fn configure(&mut self, samples: i32) {
        self.drive.set(db_gain(bound(f64::from(self.params.drive_db), 0.0, 60.0, 24.0)), samples);
        self.level.set(db_gain(bound(f64::from(self.params.level_db), -36.0, 12.0, -6.0)), samples);
        self.tone.set(
            detail::Shape::LowPass,
            self.sample_rate,
            bound(f64::from(self.params.tone_hz), 500.0, 20000.0, 9000.0),
            0.0,
            0.70710678,
            samples,
        );
    }
}

impl Effect for Distortion {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        self.last = [0.0; 2];
        self.tone.clear();
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        for frame in 0..frames {
            self.tone.tick();
            let drive = self.drive.next();
            let level = self.level.next();
            for ch in 0..2 {
                let pushed = clean(f64::from(data[2 * frame + ch])).clamp(-1.0e6, 1.0e6) * drive;
                let before = self.last[ch];
                data[2 * frame + ch] = output(level * self.tone.run(soft_clip(pushed, before), ch));
                self.last[ch] = pushed;
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rotate8DParams {
    pub seconds_per_turn: f32,
    pub width: f32,
    pub room: f32,
}

impl Default for Rotate8DParams {
    fn default() -> Self {
        Self {
            seconds_per_turn: 8.0,
            width: 1.0,
            room: 0.25,
        }
    }
}

pub struct Rotate8D {
    pub params: Rotate8DParams,
    sample_rate: f64,
    ramp_samples: i32,
    prepared: bool,
    phase: f64,
    buffer: detail::StereoBuffer,
    low: [f64; 2],
    controls: [detail::Ramp; 2],
    room: Reverb,
}

impl Default for Rotate8D {
    fn default() -> Self {
        Self {
            params: Rotate8DParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            prepared: false,
            phase: 0.0,
            buffer: detail::StereoBuffer::default(),
            low: [0.0; 2],
            controls: [detail::Ramp::default(); 2],
            room: Reverb::default(),
        }
    }
}

impl Rotate8D {
    fn configure(&mut self, samples: i32) {
        let spt = bound(f64::from(self.params.seconds_per_turn), 1.0, 60.0, 8.0);
        self.controls[0].set(2.0 * PI / (spt * self.sample_rate), samples);
        self.controls[1].set(bound(f64::from(self.params.width), 0.0, 1.0, 1.0), samples);
        let room = bound(f64::from(self.params.room), 0.0, 1.0, 0.25);
        self.room.params.room_size = (0.55 + 0.3 * room) as f32;
        self.room.params.damping = 0.6;
        self.room.params.wet = (0.4 * room) as f32;
        self.room.params.dry = 1.0;
        self.room.params.width = 1.0;
        self.room.params.pre_delay_ms = 12.0;
    }
}

impl Effect for Rotate8D {
    fn prepare(&mut self, sample_rate: f64, max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        self.buffer.prepare((self.sample_rate * 0.002).ceil() as usize + 4);
        self.room.prepare(self.sample_rate, max_block);
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        self.buffer.clear();
        self.low = [0.0; 2];
        self.phase = 0.0;
        self.configure(0);
        self.room.reset();
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        let open = (-2.0 * PI * 18000.0 / self.sample_rate).exp();
        let closed = (-2.0 * PI * 2500.0 / self.sample_rate).exp();
        let spread = 0.00065 * self.sample_rate;
        for frame in 0..frames {
            let step = self.controls[0].next();
            let width = self.controls[1].next();
            self.phase += step;
            if self.phase >= 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
            let pan = width * self.phase.sin();
            let behind = width * (-self.phase.cos()).max(0.0);
            let angle = (pan + 1.0) * PI * 0.25;
            let input = 0.5
                * (clean(f64::from(data[2 * frame])) + clean(f64::from(data[2 * frame + 1])))
                * (1.0 - 0.35 * behind)
                * std::f64::consts::SQRT_2;
            let pole = open + (closed - open) * behind;
            self.low[0] = clean((1.0 - pole) * input * angle.cos() + pole * self.low[0]);
            self.low[1] = clean((1.0 - pole) * input * angle.sin() + pole * self.low[1]);
            self.buffer.write(self.low[0], self.low[1]);
            let left = self.buffer.read(1.0 + pan.max(0.0) * spread, 0);
            let right = self.buffer.read(1.0 + (-pan).max(0.0) * spread, 1);
            self.buffer.advance();
            data[2 * frame] = output(left);
            data[2 * frame + 1] = output(right);
        }
        self.room.process(data, frames);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HarmonyParams {
    pub semitones: [f32; 2],
    pub level: [f32; 2],
}

impl Default for HarmonyParams {
    fn default() -> Self {
        Self {
            semitones: [4.0, 7.0],
            level: [0.5, 0.35],
        }
    }
}

pub struct Harmony {
    pub params: HarmonyParams,
    ramp_samples: i32,
    max_block: usize,
    prepared: bool,
    voices: [PitchShifter; 2],
    scratch: [Vec<f32>; 2],
    levels: [detail::Ramp; 2],
}

impl Default for Harmony {
    fn default() -> Self {
        Self {
            params: HarmonyParams::default(),
            ramp_samples: 720,
            max_block: 4096,
            prepared: false,
            voices: [PitchShifter::default(), PitchShifter::default()],
            scratch: [Vec::new(), Vec::new()],
            levels: [detail::Ramp::default(); 2],
        }
    }
}

impl Harmony {
    fn configure(&mut self, samples: i32) {
        for i in 0..2 {
            self.voices[i].params.semitones =
                bound(f64::from(self.params.semitones[i]), -12.0, 12.0, 0.0) as f32;
            self.levels[i].set(bound(f64::from(self.params.level[i]), 0.0, 1.0, 0.0), samples);
        }
    }
}

impl Effect for Harmony {
    fn prepare(&mut self, sample_rate: f64, max_block: i32) {
        self.ramp_samples = ramp_length(rate(sample_rate));
        self.max_block = max_block.clamp(1, 4096) as usize;
        for v in &mut self.voices {
            v.prepare(sample_rate, self.max_block as i32);
        }
        for s in &mut self.scratch {
            s.clear();
            s.resize(2 * self.max_block, 0.0);
        }
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        for s in &mut self.scratch {
            s.fill(0.0);
        }
        self.configure(0);
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        let mut offset = 0;
        while offset < frames {
            let block = self.max_block.min(frames - offset);
            let current = &mut data[2 * offset..2 * (offset + block)];
            for i in 0..2 {
                self.scratch[i][..2 * block].copy_from_slice(current);
                self.voices[i].process(&mut self.scratch[i], block);
            }
            for frame in 0..block {
                let first = self.levels[0].next();
                let second = self.levels[1].next();
                let norm = 1.0 / (1.0 + 0.5 * (first + second));
                for ch in 0..2 {
                    let idx = 2 * frame + ch;
                    current[idx] = output(
                        (clean(f64::from(current[idx]))
                            + first * f64::from(self.scratch[0][idx])
                            + second * f64::from(self.scratch[1][idx]))
                            * norm,
                    );
                }
            }
            offset += self.max_block;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LimiterParams {
    pub lookahead_ms: f32,
    pub ceiling_db: f32,
    pub release_ms: f32,
}

impl Default for LimiterParams {
    fn default() -> Self {
        Self {
            lookahead_ms: 3.0,
            ceiling_db: -1.0,
            release_ms: 100.0,
        }
    }
}

pub struct Limiter {
    pub params: LimiterParams,
    sample_rate: f64,
    ramp_samples: i32,
    prepared: bool,
    gain: f64,
    hold_remaining: i32,
    buffer: detail::StereoBuffer,
    gains: Vec<f64>,
    gain_position: usize,
    gain_sum: f64,
    box_width: i32,
    since_exact: i32,
    history: [[f64; 4]; 2],
    controls: [detail::Ramp; 3],
    release_key: f64,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            params: LimiterParams::default(),
            sample_rate: 48000.0,
            ramp_samples: 720,
            prepared: false,
            gain: 1.0,
            hold_remaining: 0,
            buffer: detail::StereoBuffer::default(),
            gains: Vec::new(),
            gain_position: 0,
            gain_sum: 0.0,
            box_width: 0,
            since_exact: 0,
            history: [[0.0; 4]; 2],
            controls: [detail::Ramp::default(); 3],
            release_key: -1.0,
        }
    }
}

impl Limiter {
    pub fn latency_frames(&self) -> i32 {
        (bound(f64::from(self.params.lookahead_ms), 1.0, 5.0, 3.0) * self.sample_rate * 0.001).round()
            as i32
    }

    fn configure(&mut self, samples: i32) {
        self.controls[0].set(f64::from(self.latency_frames()), samples);
        self.controls[1].set(
            db_gain(bound(f64::from(self.params.ceiling_db), -24.0, 0.0, -1.0)),
            samples,
        );
        time_control(
            &mut self.controls[2],
            &mut self.release_key,
            bound(f64::from(self.params.release_ms), 5.0, 2000.0, 100.0),
            self.sample_rate,
            samples,
        );
    }
}

impl Effect for Limiter {
    fn prepare(&mut self, sample_rate: f64, _max_block: i32) {
        self.sample_rate = rate(sample_rate);
        self.ramp_samples = ramp_length(self.sample_rate);
        let len = (self.sample_rate * 0.005).ceil() as usize + 3;
        self.buffer.prepare(len);
        self.gains.clear();
        self.gains.resize(len, 1.0);
        self.prepared = true;
        self.reset();
    }

    fn reset(&mut self) {
        self.buffer.clear();
        self.history = [[0.0; 4]; 2];
        self.gain = 1.0;
        self.hold_remaining = 0;
        self.gains.fill(1.0);
        self.gain_position = 0;
        self.configure(0);
        self.box_width = self.controls[0].value as i32 + 1;
        self.gain_sum = f64::from(self.box_width);
        self.since_exact = 0;
    }

    fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        self.configure(self.ramp_samples);
        let size = self.gains.len();
        for frame in 0..frames {
            for c in &mut self.controls {
                c.next();
            }
            let left = clean(f64::from(data[2 * frame]));
            let right = clean(f64::from(data[2 * frame + 1]));
            let mut peak = left.abs().max(right.abs());
            for ch in 0..2 {
                let h = &mut self.history[ch];
                h[0] = h[1];
                h[1] = h[2];
                h[2] = h[3];
                h[3] = if ch == 0 { left } else { right };
                for phase in 1..4 {
                    let t = phase as f64 * 0.25;
                    let interp = h[1]
                        + 0.5
                            * t
                            * (h[2] - h[0]
                                + t * (2.0 * h[0] - 5.0 * h[1] + 4.0 * h[2] - h[3]
                                    + t * (3.0 * (h[1] - h[2]) + h[3] - h[0])));
                    peak = peak.max(interp.abs());
                }
            }
            let ceiling = self.controls[1].value;
            let desired = if peak > ceiling { ceiling / peak } else { 1.0 };
            if desired <= self.gain {
                self.gain = desired;
                self.hold_remaining = (self.sample_rate * 0.005).ceil() as i32 + 3;
            } else if self.hold_remaining > 0 {
                self.hold_remaining -= 1;
            } else {
                self.gain = desired + self.controls[2].value * (self.gain - desired);
            }
            self.gains[self.gain_position] = self.gain;
            let width = (self.controls[0].value as i32).min(size as i32 - 2) + 1;
            self.since_exact += 1;
            if width != self.box_width || self.since_exact >= width {
                self.box_width = width;
                self.since_exact = 0;
                self.gain_sum = 0.0;
                for i in 0..width as usize {
                    self.gain_sum += self.gains[(self.gain_position + size - i) % size];
                }
            } else {
                self.gain_sum +=
                    self.gain - self.gains[(self.gain_position + size - width as usize) % size];
            }
            self.gain_position += 1;
            if self.gain_position == size {
                self.gain_position = 0;
            }
            let smoothed = (self.gain_sum / f64::from(width)).min(1.0);
            self.buffer.write(left, right);
            let delayed_l = self.buffer.read(self.controls[0].value, 0);
            let delayed_r = self.buffer.read(self.controls[0].value, 1);
            self.buffer.advance();
            let ceil_f32 = ceiling as f32;
            let safe_ceiling = f64::from(if ceil_f32 > 0.0 {
                ceil_f32.next_down()
            } else {
                0.0
            });
            data[2 * frame] = output((delayed_l * smoothed).clamp(-safe_ceiling, safe_ceiling));
            data[2 * frame + 1] = output((delayed_r * smoothed).clamp(-safe_ceiling, safe_ceiling));
        }
    }
}

pub struct Slot {
    pub mix: f32,
    pub bypass: bool,
    effect: Box<dyn Effect>,
    amount: detail::Ramp,
}

#[derive(Default)]
pub struct Chain {
    slots: Vec<Slot>,
    max_block: usize,
    ramp_samples: i32,
    prepared: bool,
    dry: Vec<f32>,
}

impl Chain {
    pub const CAPACITY: usize = 16;

    pub fn add(&mut self, effect: Box<dyn Effect>, mix: f32, bypass: bool) -> bool {
        if self.slots.len() == Self::CAPACITY || self.prepared {
            return false;
        }
        self.slots.push(Slot {
            mix,
            bypass,
            effect,
            amount: detail::Ramp::default(),
        });
        true
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut Slot> {
        self.slots.get_mut(index)
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.prepared = false;
    }

    pub fn prepare(&mut self, sample_rate: f64, max_block: i32) {
        let sr = rate(sample_rate);
        self.ramp_samples = ramp_length(sr);
        self.max_block = max_block.clamp(1, 4096) as usize;
        self.dry.clear();
        self.dry.resize(2 * self.max_block, 0.0);
        for slot in &mut self.slots {
            slot.effect.prepare(sr, self.max_block as i32);
        }
        self.prepared = true;
        self.reset();
    }

    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.effect.reset();
            let target = if slot.bypass {
                0.0
            } else {
                bound(f64::from(slot.mix), 0.0, 1.0, 1.0)
            };
            slot.amount.reset(target);
        }
    }

    pub fn process(&mut self, data: &mut [f32], frames: usize) {
        if !self.prepared || frames == 0 {
            return;
        }
        for slot in &mut self.slots {
            let target = if slot.bypass {
                0.0
            } else {
                bound(f64::from(slot.mix), 0.0, 1.0, 1.0)
            };
            slot.amount.set(target, self.ramp_samples);
            let mut offset = 0;
            while offset < frames {
                let block = self.max_block.min(frames - offset);
                let current = &mut data[2 * offset..2 * (offset + block)];
                self.dry[..2 * block].copy_from_slice(current);
                slot.effect.process(current, block);
                for frame in 0..block {
                    let amount = slot.amount.next();
                    for ch in 0..2 {
                        let idx = 2 * frame + ch;
                        let dry = f64::from(self.dry[idx]);
                        current[idx] = output(dry + amount * (f64::from(current[idx]) - dry));
                    }
                }
                offset += block;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_enforces_ceiling() {
        let mut lim = Limiter::default();
        lim.params.ceiling_db = -6.0;
        lim.prepare(48000.0, 512);
        let mut buf = vec![2.0_f32; 512 * 2];
        lim.process(&mut buf, 512);
        let ceiling = db_gain(-6.0) as f32;
        for &s in &buf {
            assert!(s.abs() <= ceiling, "{s} > {ceiling}");
        }
    }

    #[test]
    fn equalizer_matches_cpp() {
        let mut eq = Equalizer::default();
        eq.params.low_shelf.gain_db = 3.0;
        eq.params.peaks[1].gain_db = -4.0;
        eq.prepare(48000.0, 64);
        let mut buf = vec![0.0_f32; 64 * 2];
        for i in 0..64 {
            let v = (i as f32 * 0.1).sin() * 0.5;
            buf[2 * i] = v;
            buf[2 * i + 1] = -v;
        }
        eq.process(&mut buf, 64);
        assert!((buf[126] - (-0.0851568)).abs() < 1e-6, "l={}", buf[126]);
        assert!((buf[127] - 0.0851568).abs() < 1e-6, "r={}", buf[127]);
    }
}
