//! Port of shared/cpp/textanim.h and shared/cpp/textanim.cpp (AbsentMotion, Apache-2.0).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Shape {
    Square = 0,
    RampUp = 1,
    RampDown = 2,
    Triangle = 3,
    Round = 4,
    Smooth = 5,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Direction {
    FromStart = 0,
    FromEnd = 1,
    FromCentre = 2,
    Random = 3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Charset {
    Letters = 0,
    Upper = 1,
    Lower = 2,
    Numbers = 3,
    LettersNumbers = 4,
    Symbols = 5,
    Custom = 6,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Timecode {
    Hmsf = 0,
    Hms = 1,
    Ms = 2,
    MsHundredths = 3,
    SHundredths = 4,
    Frames = 5,
    Msf = 6,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wiggle {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Segments {
    pub character: Vec<i32>,
    pub word: Vec<i32>,
    pub characters: i32,
    pub words: i32,
}

#[inline]
fn between(c: u32, a: u32, b: u32) -> bool {
    c >= a && c <= b
}

#[inline]
fn indic(c: u32) -> bool {
    between(c, 0x0900, 0x0DFF)
}

#[inline]
fn virama(c: u32) -> bool {
    indic(c) && (c & 0x7F) == 0x4D
}

#[inline]
fn consonant(c: u32) -> bool {
    indic(c) && (between(c & 0x7F, 0x15, 0x39) || between(c & 0x7F, 0x58, 0x5F))
}

fn extends(c: u32) -> bool {
    if indic(c) {
        let b = c & 0x7F;
        return b <= 0x03
            || b == 0x3C
            || between(b, 0x3E, 0x4F)
            || between(b, 0x51, 0x57)
            || b == 0x62
            || b == 0x63
            || c == 0x093A
            || c == 0x093B;
    }
    between(c, 0x0300, 0x036F)
        || between(c, 0x0483, 0x0489)
        || between(c, 0x0591, 0x05BD)
        || c == 0x05BF
        || c == 0x05C1
        || c == 0x05C2
        || c == 0x05C4
        || c == 0x05C5
        || c == 0x05C7
        || between(c, 0x0610, 0x061A)
        || between(c, 0x064B, 0x065F)
        || c == 0x0670
        || between(c, 0x06D6, 0x06DC)
        || between(c, 0x06DF, 0x06E4)
        || c == 0x06E7
        || c == 0x06E8
        || between(c, 0x06EA, 0x06ED)
        || c == 0x0E31
        || between(c, 0x0E34, 0x0E3A)
        || between(c, 0x0E47, 0x0E4E)
        || c == 0x0EB1
        || between(c, 0x0EB4, 0x0EBC)
        || between(c, 0x0EC8, 0x0ECE)
        || between(c, 0x1160, 0x11FF)
        || between(c, 0x1AB0, 0x1AFF)
        || between(c, 0x1DC0, 0x1DFF)
        || c == 0x200C
        || c == 0x200D
        || between(c, 0x20D0, 0x20FF)
        || between(c, 0x302A, 0x302F)
        || c == 0x3099
        || c == 0x309A
        || between(c, 0xFE00, 0xFE0F)
        || between(c, 0xFE20, 0xFE2F)
        || between(c, 0x1F3FB, 0x1F3FF)
        || between(c, 0xE0020, 0xE007F)
        || between(c, 0xE0100, 0xE01EF)
}

#[inline]
fn regional(c: u32) -> bool {
    between(c, 0x1F1E6, 0x1F1FF)
}

#[inline]
fn digit(c: u8) -> bool {
    c.is_ascii_digit()
}

#[inline]
fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c >= 0x80
}

fn format_num(mut v: f64, decimals: i32, separator: i32) -> String {
    let decimals = decimals.clamp(0, 63) as usize;
    if !v.is_finite() {
        v = if v.is_nan() {
            0.0
        } else {
            1e15_f64.copysign(v)
        };
    }
    let mut s = format!("{:.*}", decimals, v.clamp(-1e15, 1e15));
    if s.starts_with('-') && !s.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        s.remove(0);
    }
    let negative = s.starts_with('-');
    if negative {
        s.remove(0);
    }
    let (whole, frac) = match s.find('.') {
        Some(point) => (&s[..point], Some(&s[point + 1..])),
        None => (s.as_str(), None),
    };
    let group = match separator {
        1 => ',',
        2 => '.',
        _ => ' ',
    };
    let mut out = String::with_capacity(s.len() + 8);
    if negative {
        out.push('-');
    }
    for (i, ch) in whole.chars().enumerate() {
        if separator > 0 && i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(group);
        }
        out.push(ch);
    }
    if let Some(f) = frac {
        out.push(if separator == 2 { ',' } else { '.' });
        out.push_str(f);
    }
    out
}

#[inline]
pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

pub fn code_points(bytes: &[u8], mut starts: Option<&mut Vec<usize>>) -> Vec<u32> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let length = if b < 0x80 {
            1
        } else if (b >> 5) == 6 {
            2
        } else if (b >> 4) == 14 {
            3
        } else if (b >> 3) == 30 {
            4
        } else {
            1
        };
        let mut c = if length == 1 {
            if b < 0x80 { u32::from(b) } else { 0xFFFD }
        } else {
            u32::from(b & (0x7F >> length))
        };
        let mut valid = i + length <= bytes.len();
        let mut k = 1;
        while valid && k < length {
            let next = bytes[i + k];
            valid = (next & 0xC0) == 0x80;
            c = (c << 6) | u32::from(next & 0x3F);
            k += 1;
        }
        if let Some(st) = starts.as_mut() {
            st.push(i);
        }
        out.push(if valid { c } else { 0xFFFD });
        i += if valid { length } else { 1 };
    }
    out
}

pub fn utf8(c: u32) -> String {
    let mut bytes = Vec::with_capacity(4);
    if c < 0x80 {
        bytes.push(c as u8);
    } else if c < 0x800 {
        bytes.push((0xC0 | (c >> 6)) as u8);
        bytes.push((0x80 | (c & 0x3F)) as u8);
    } else if c < 0x10000 {
        bytes.push((0xE0 | (c >> 12)) as u8);
        bytes.push((0x80 | ((c >> 6) & 0x3F)) as u8);
        bytes.push((0x80 | (c & 0x3F)) as u8);
    } else {
        bytes.push((0xF0 | (c >> 18)) as u8);
        bytes.push((0x80 | ((c >> 12) & 0x3F)) as u8);
        bytes.push((0x80 | ((c >> 6) & 0x3F)) as u8);
        bytes.push((0x80 | (c & 0x3F)) as u8);
    }
    String::from_utf8(bytes).unwrap_or_else(|_| "\u{FFFD}".to_string())
}

pub fn space(c: u32) -> bool {
    c == b' ' as u32
        || c == b'\t' as u32
        || c == b'\n' as u32
        || c == b'\r' as u32
        || c == 0x0B
        || c == 0x0C
        || c == 0x85
        || c == 0xA0
        || c == 0x1680
        || between(c, 0x2000, 0x200A)
        || c == 0x2028
        || c == 0x2029
        || c == 0x202F
        || c == 0x205F
        || c == 0x3000
}

pub fn spaceless(c: u32) -> bool {
    between(c, 0x0E00, 0x0EFF)
        || between(c, 0x1000, 0x109F)
        || between(c, 0x1780, 0x17FF)
        || between(c, 0x3040, 0x30FF)
        || between(c, 0x3400, 0x4DBF)
        || between(c, 0x4E00, 0x9FFF)
        || between(c, 0xF900, 0xFAFF)
        || between(c, 0xFF66, 0xFF9F)
}

pub fn split(text: &str, breaks: &[i32]) -> Segments {
    let bytes = text.as_bytes();
    let mut s = Segments {
        character: vec![-1; bytes.len()],
        word: vec![-1; bytes.len()],
        characters: 0,
        words: 0,
    };
    let mut starts = Vec::new();
    let cps = code_points(bytes, Some(&mut starts));
    let mut regional_count = 0i32;
    let (mut in_word, mut word_head) = (false, false);
    for (i, &c) in cps.iter().enumerate() {
        let previous = if i > 0 { cps[i - 1] } else { 0 };
        let joins = i > 0
            && (extends(c)
                || previous == 0x200D
                || (virama(previous) && consonant(c))
                || (previous == b'\r' as u32 && c == b'\n' as u32)
                || (regional(c) && regional_count % 2 == 1));
        regional_count = if regional(c) {
            if joins { regional_count + 1 } else { 1 }
        } else {
            0
        };
        if !joins {
            s.characters += 1;
            word_head = !space(c);
            let cut = in_word
                && word_head
                && (spaceless(c) || spaceless(previous))
                && breaks.binary_search(&(starts[i] as i32)).is_ok();
            if word_head && (!in_word || cut) {
                s.words += 1;
            }
            in_word = word_head;
        }
        let end = if i + 1 < cps.len() {
            starts[i + 1]
        } else {
            bytes.len()
        };
        for b in starts[i]..end {
            s.character[b] = s.characters - 1;
            s.word[b] = if word_head { s.words - 1 } else { -1 };
        }
    }
    s
}

pub fn ranks(count: i32, direction: i32, seed: u64) -> (Vec<i32>, i32) {
    let n = count.max(0) as usize;
    let mut ranks: Vec<i32> = (0..n as i32).collect();
    let mut steps = count;
    if count <= 0 {
        return (ranks, steps);
    }
    if direction == Direction::FromEnd as i32 {
        for r in &mut ranks {
            *r = count - 1 - *r;
        }
    } else if direction == Direction::FromCentre as i32 {
        let mid = (count - 1) as f64 * 0.5;
        for (i, r) in ranks.iter_mut().enumerate() {
            *r = ((i as f64 - mid).abs()).floor() as i32;
        }
        steps = ranks.iter().copied().max().unwrap_or(0) + 1;
    } else if direction == Direction::Random as i32 {
        let mut order: Vec<i32> = (0..count).collect();
        order.sort_by_key(|&a| mix(seed ^ mix((a + 1) as u64)));
        for (k, &idx) in order.iter().enumerate() {
            ranks[idx as usize] = k as i32;
        }
    }
    (ranks, steps)
}

pub fn shuffled_ranks(count: i32, seed: f32) -> Vec<i32> {
    const MASK: u64 = (1u64 << 48) - 1;
    const MULTIPLIER: u64 = 0x5DEECE66D;
    let scaled = seed * 35_432_882_176.0_f32;
    let start = 15_234_322.0_f32 + scaled;
    let key = if start.is_finite() {
        f64::from(start).clamp(-9.2e18, 9.2e18) as i64
    } else {
        0
    };
    let mut state = ((key as u64) ^ MULTIPLIER) & MASK;
    let mut next = || -> i64 {
        state = (state.wrapping_mul(MULTIPLIER).wrapping_add(0xB)) & MASK;
        (state >> 17) as i64
    };
    let n = count.max(0) as usize;
    let mut ranks: Vec<i32> = (0..n as i32).collect();
    let mut i = count;
    while i > 1 {
        let ii = i64::from(i);
        let j = if (i & -i) == i {
            (ii * next()) >> 31
        } else {
            loop {
                let bits = next();
                let cand = bits % ii;
                if bits - cand + (ii - 1) <= i64::from(i32::MAX) {
                    break cand;
                }
            }
        };
        ranks.swap((i - 1) as usize, j as usize);
        i -= 1;
    }
    ranks
}

pub fn reveal(progress: f32, rank: i32, steps: i32, softness: f32) -> f32 {
    if steps <= 0 {
        return 1.0;
    }
    let soft = softness.max(0.0);
    ((progress * (steps as f32 + soft) - rank as f32) / (1.0 + soft)).clamp(0.0, 1.0)
}

pub fn range_weight(shape: i32, index: i32, count: i32, mut start: f32, mut end: f32) -> f32 {
    if count <= 0 {
        return 0.0;
    }
    if start > end {
        std::mem::swap(&mut start, &mut end);
    }
    let cf = count as f32;
    let a = index as f32 / cf;
    let b = (index + 1) as f32 / cf;
    let x = (a + b) / 2.0;
    if shape == Shape::Square as i32 {
        return ((b.min(end) - a.max(start)) * cf).clamp(0.0, 1.0);
    }
    let width = end - start;
    if shape == Shape::RampUp as i32 || shape == Shape::RampDown as i32 {
        let u = if width > 1e-6 {
            ((x - start) / width).clamp(0.0, 1.0)
        } else if x >= start {
            1.0
        } else {
            0.0
        };
        return if shape == Shape::RampUp as i32 {
            u
        } else {
            1.0 - u
        };
    }
    if x < start || x > end || !(width > 1e-6) {
        return 0.0;
    }
    let u = (x - start) / width;
    if shape == Shape::Triangle as i32 {
        1.0 - (2.0 * u - 1.0).abs()
    } else if shape == Shape::Round as i32 {
        (1.0 - (2.0 * u - 1.0) * (2.0 * u - 1.0)).max(0.0).sqrt()
    } else {
        0.5 - 0.5 * (6.283_185_3_f32 * u).cos()
    }
}

pub fn count_numbers(text: &str, add: f64, multiply: f64, decimals: i32, separator: i32) -> String {
    let bytes = text.as_bytes();
    let point = if separator == 2 { b',' } else { b'.' };
    let group = |c: u8| {
        if separator == 2 {
            c == b'.'
        } else {
            c == b',' || (separator == 3 && c == b' ')
        }
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let sign = bytes[i] == b'-'
            && i + 1 < bytes.len()
            && digit(bytes[i + 1])
            && (i == 0 || (!word(bytes[i - 1]) && bytes[i - 1] != point));
        if !digit(bytes[i]) && !sign {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let mut j = i + usize::from(sign);
        let mut lead = j;
        let mut digits = if sign {
            "-".to_string()
        } else {
            String::new()
        };
        while j < bytes.len() && digit(bytes[j]) {
            digits.push(bytes[j] as char);
            j += 1;
        }
        while j - lead <= 3
            && j + 3 < bytes.len()
            && group(bytes[j])
            && digit(bytes[j + 1])
            && digit(bytes[j + 2])
            && digit(bytes[j + 3])
            && (j + 4 >= bytes.len() || !digit(bytes[j + 4]))
        {
            for &b in &bytes[j + 1..j + 4] {
                digits.push(b as char);
            }
            j += 4;
            lead = j - 3;
        }
        let mut places = 0i32;
        if j + 1 < bytes.len() && bytes[j] == point && digit(bytes[j + 1]) {
            digits.push('.');
            j += 1;
            while j < bytes.len() && digit(bytes[j]) {
                digits.push(bytes[j] as char);
                j += 1;
                places += 1;
            }
        }
        let value = digits.parse::<f64>().unwrap_or(0.0) * multiply + add;
        let dec = if decimals < 0 {
            places
        } else {
            decimals.min(6)
        };
        out.push_str(&format_num(value, dec, separator));
        i = j;
    }
    out
}

pub fn frame_ms(ms: f64, fps: i32) -> f64 {
    if !ms.is_finite() {
        return 0.0;
    }
    let rate = i64::from(fps.clamp(1, 1000));
    let whole = ms.clamp(-3.6e11, 3.6e11).round() as i64;
    let up = (whole + 1) * rate + 999;
    let q = if up >= 0 {
        up / 1000
    } else {
        -((999 - up) / 1000)
    };
    (q - 1) as f64 * 1000.0 / rate as f64
}

pub fn format_timecode(mut seconds: f64, fps: f64, format: i32) -> String {
    if !seconds.is_finite() {
        seconds = 0.0;
    }
    let negative = seconds < 0.0;
    let s = seconds.abs().min(3.6e8);
    let rate = if fps.is_finite() {
        fps.clamp(1.0, 1000.0).round() as i64
    } else {
        30
    };
    let frames = (s * rate as f64 + 1e-6).floor() as i64;
    let whole = (s + 1e-6).floor() as i64;
    let hundredths = (s * 100.0 + 1e-6).floor() as i64;
    let body = match format {
        x if x == Timecode::Hms as i32 => {
            format!("{:02}:{:02}:{:02}", whole / 3600, whole / 60 % 60, whole % 60)
        }
        x if x == Timecode::Ms as i32 => format!("{:02}:{:02}", whole / 60, whole % 60),
        x if x == Timecode::MsHundredths as i32 => format!(
            "{:02}:{:02}.{:02}",
            hundredths / 6000,
            hundredths / 100 % 60,
            hundredths % 100
        ),
        x if x == Timecode::SHundredths as i32 => {
            format!("{}.{:02}", hundredths / 100, hundredths % 100)
        }
        x if x == Timecode::Frames as i32 => format!("{frames}"),
        x if x == Timecode::Msf as i32 => format!(
            "{:02}:{:02}:{:02}",
            frames / (60 * rate),
            frames / rate % 60,
            frames % rate
        ),
        _ => format!(
            "{:02}:{:02}:{:02}:{:02}",
            frames / (3600 * rate),
            frames / (60 * rate) % 60,
            frames / rate % 60,
            frames % rate
        ),
    };
    let nonzero = if format == Timecode::Frames as i32
        || format == Timecode::Hmsf as i32
        || format == Timecode::Msf as i32
    {
        frames > 0
    } else if format == Timecode::Hms as i32 || format == Timecode::Ms as i32 {
        whole > 0
    } else {
        hundredths > 0
    };
    if negative && nonzero {
        format!("-{body}")
    } else {
        body
    }
}

#[allow(clippy::too_many_arguments)]
pub fn scramble(
    text: &str,
    progress: f32,
    direction: i32,
    seed: u64,
    tick: i64,
    charset: i32,
    custom: &str,
    keep_spaces: bool,
    amount: f32,
    start: f32,
    end: f32,
) -> String {
    const SETS: [&str; 6] = [
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "abcdefghijklmnopqrstuvwxyz",
        "0123456789",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
        "!#$%&*+-=?@^~<>/|\\{}[]",
    ];
    let mut pool = Vec::new();
    if charset == Charset::Custom as i32 {
        for c in code_points(custom.as_bytes(), None) {
            if !space(c) {
                pool.push(c);
            }
        }
    }
    if pool.is_empty() {
        pool = code_points(SETS[charset.clamp(0, 5) as usize].as_bytes(), None);
    }
    let bytes = text.as_bytes();
    let seg = split(text, &[]);
    let mut clusters: Vec<(usize, usize)> = Vec::new();
    for b in 0..bytes.len() {
        if b == 0 || seg.character[b] != seg.character[b - 1] {
            clusters.push((b, b));
        }
        clusters.last_mut().unwrap().1 = b + 1;
    }
    let mut eligible = vec![-1i32; clusters.len()];
    let mut count = 0i32;
    for (k, &(a, b)) in clusters.iter().enumerate() {
        let c = code_points(&bytes[a..b], None)[0];
        if c != b'\n' as u32 && c != b'\r' as u32 && !(keep_spaces && space(c)) {
            eligible[k] = count;
            count += 1;
        }
    }
    let (ranks_v, steps) = ranks(count, direction, seed);
    let mut out = String::with_capacity(text.len());
    let denom = (clusters.len() as f32).max(1.0);
    for (k, &(a, b)) in clusters.iter().enumerate() {
        let e = eligible[k];
        let selection = (mix(seed ^ mix(k as u64 + 0xa37)) >> 40) as f32 / 16_777_216.0_f32;
        let position = (k as f32 + 0.5) / denom;
        if e < 0
            || reveal(progress, ranks_v[e as usize], steps, 0.0) >= 1.0
            || amount <= selection
            || position < start
            || position >= end
        {
            out.push_str(&text[a..b]);
            continue;
        }
        let h = mix(
            seed ^ mix((k as u64).wrapping_mul(0x632be59bd9b4e019).wrapping_add(1))
                ^ mix((tick as u64).wrapping_add(0x51ed27)),
        );
        out.push_str(&utf8(pool[(h as usize) % pool.len()]));
    }
    out
}

fn is_stop(c: u32) -> bool {
    matches!(
        c,
        0x2E | 0x2C | 0x21 | 0x3F | 0x3B | 0x3A | 0x2026 | 0x3001 | 0x3002 | 0xFF01 | 0xFF0C | 0xFF1A | 0xFF1B | 0xFF1F
    )
}

fn is_silent(c: u32) -> bool {
    space(c)
        || is_stop(c)
        || (c < 128 && !(c as u8).is_ascii_alphanumeric())
        || between(c, 0x2010, 0x205E)
        || between(c, 0x3000, 0x303F)
        || between(c, 0xFF01, 0xFF0F)
}

fn firsts(text: &str) -> Vec<u32> {
    let mut starts = Vec::new();
    let cps = code_points(text.as_bytes(), Some(&mut starts));
    let s = split(text, &[]);
    let n = s.characters.max(0) as usize;
    let mut first = vec![0u32; n];
    let mut seen = vec![false; n];
    for (i, &cp) in cps.iter().enumerate() {
        let c = s.character[starts[i]];
        if c >= 0 && !seen[c as usize] {
            seen[c as usize] = true;
            first[c as usize] = cp;
        }
    }
    first
}

fn typed(first: &[u32], speed: f32, pause: f32) -> Vec<f32> {
    let mut at = vec![0.0_f32; first.len()];
    let step = 1.0 / (if speed.is_finite() { speed } else { 30.0 }).clamp(0.1, 1000.0);
    let pause = if pause.is_finite() {
        pause.max(0.0)
    } else {
        0.0
    };
    let mut clock = 0.0_f32;
    for (k, &ch) in first.iter().enumerate() {
        at[k] = clock;
        if space(ch) {
            continue;
        }
        clock += step;
        if is_stop(ch)
            && (k + 1 == first.len()
                || space(first[k + 1])
                || (ch >= 0x3000 && !is_stop(first[k + 1])))
        {
            clock += pause;
        }
    }
    at
}

#[inline]
fn signed(h: u64) -> f32 {
    (h >> 40) as f32 / 8_388_607.5_f32 - 1.0
}

pub fn space_rows(before: f32, space_w: f32, count: i32, width: f32) -> Vec<i32> {
    if count <= 0
        || !(space_w > 0.0)
        || !space_w.is_finite()
        || !before.is_finite()
        || !width.is_finite()
    {
        return vec![count.max(0)];
    }
    let fit = |room: f32| ((room / space_w + 1e-3).floor()).clamp(0.0, count as f32) as i32;
    let mut rows = vec![fit(width - before)];
    if !(before > 0.0) {
        rows[0] = rows[0].max(1);
    }
    let full = fit(width).max(1);
    let mut left = count - rows[0];
    while left > 0 {
        let take = left.min(full);
        rows.push(take);
        left -= take;
    }
    rows
}

pub fn type_times(text: &str, speed: f32, pause: f32) -> Vec<f32> {
    typed(&firsts(text), speed, pause)
}

pub fn blip_times(text: &str, speed: f32, pause: f32, every: i32) -> Vec<f32> {
    let first = firsts(text);
    let at = typed(&first, speed, pause);
    let every = every.max(1);
    let mut out = Vec::new();
    let mut n = 0i32;
    for (k, &ch) in first.iter().enumerate() {
        if is_silent(ch) {
            continue;
        }
        if n % every == 0 {
            out.push(at[k]);
        }
        n += 1;
    }
    out
}

pub fn picked(index: i32, seed: u64, seconds: f32, fraction: f32, every: f32) -> bool {
    if !(fraction < 1.0) {
        return true;
    }
    if !(fraction > 0.0) {
        return false;
    }
    let round = if every > 0.0 && seconds.is_finite() {
        (f64::from(seconds) / f64::from(every)).floor() as i64
    } else {
        0
    };
    let h = mix(
        seed ^ 0x5DEECE66D
            ^ mix((index as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ mix(round as u64)),
    );
    (signed(h) + 1.0) * 0.5 < fraction
}

#[allow(clippy::too_many_arguments)]
pub fn shake(
    style: i32,
    index: i32,
    seed: u64,
    seconds: f32,
    speed: f32,
    cycles: f32,
    spread: f32,
    amount: f32,
    turn: f32,
) -> Wiggle {
    let mut w = Wiggle::default();
    if !seconds.is_finite() {
        return w;
    }
    let random = |step: i64, axis: u64| {
        let h = mix(
            seed ^ mix(
                (index as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ mix((step as u64) ^ (axis << 56)),
            ),
        );
        signed(h)
    };
    if style <= 1 {
        let clock = f64::from(seconds) * f64::from(speed.max(0.0));
        let step = clock.floor() as i64;
        let f = if style == 0 {
            (clock - step as f64) as f32
        } else {
            0.0
        };
        let s = f * f * (3.0 - 2.0 * f);
        let at = |axis: u64| {
            let a = random(step, axis);
            let b = random(step + 1, axis);
            a + (b - a) * s
        };
        w.x = amount * at(1);
        w.y = amount * at(2);
        w.angle = turn * at(3);
        return w;
    }
    let phase = 6.283_185_3_f32 * ((f64::from(seconds) * f64::from(cycles)) % 1.0) as f32
        - index as f32 * spread * 0.017_453_293_f32;
    if style == 2 {
        w.y = amount * phase.sin();
    } else if style == 3 {
        w.x = amount * phase.cos();
        w.y = amount * phase.sin();
    } else {
        w.angle = turn * phase.sin();
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_textanim() {
        let s = split("Hi e\u{0301}!", &[]);
        assert_eq!(s.characters, 5);
        assert_eq!(s.words, 2);
        assert_eq!(format_timecode(61.5, 30.0, Timecode::Hmsf as i32), "00:01:01:15");
        assert_eq!(count_numbers("score 1,234.50", 10.0, 2.0, 2, 1), "score 2,479.00");
        assert_eq!(
            scramble(
                "Hello, world!",
                0.4,
                Direction::Random as i32,
                12345,
                7,
                Charset::LettersNumbers as i32,
                "",
                true,
                1.0,
                0.0,
                1.0
            ),
            "HenuWH wurPv1"
        );
        let sh = shake(0, 2, 99, 1.25, 3.0, 2.0, 45.0, 10.0, 15.0);
        assert!((sh.x - 4.980361).abs() < 1e-5, "x={}", sh.x);
        assert!((sh.y - 0.754369).abs() < 1e-5, "y={}", sh.y);
        assert!((sh.angle - 3.362353).abs() < 1e-5, "angle={}", sh.angle);
    }
}
