//! Port of `shared/cpp/textanim.{h,cpp}`. Text is handled as bytes; invalid UTF-8 is accepted.

// Shape
pub const SQUARE: i32 = 0;
pub const RAMP_UP: i32 = 1;
pub const RAMP_DOWN: i32 = 2;
pub const TRIANGLE: i32 = 3;
pub const ROUND: i32 = 4;
pub const SMOOTH: i32 = 5;
// Direction
pub const FROM_START: i32 = 0;
pub const FROM_END: i32 = 1;
pub const FROM_CENTRE: i32 = 2;
pub const RANDOM: i32 = 3;
// Charset
pub const LETTERS: i32 = 0;
pub const UPPER: i32 = 1;
pub const LOWER: i32 = 2;
pub const NUMBERS: i32 = 3;
pub const LETTERS_NUMBERS: i32 = 4;
pub const SYMBOLS: i32 = 5;
pub const CUSTOM: i32 = 6;
// Timecode
pub const HMSF: i32 = 0;
pub const HMS: i32 = 1;
pub const MS: i32 = 2;
pub const MS_HUNDREDTHS: i32 = 3;
pub const S_HUNDREDTHS: i32 = 4;
pub const FRAMES: i32 = 5;
pub const MSF: i32 = 6;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Wiggle {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Segments {
    pub character: Vec<i32>,
    pub word: Vec<i32>,
    pub characters: i32,
    pub words: i32,
}

// std::max / std::min semantics, which differ from f32::max / f32::min on NaN.
fn fmax(a: f32, b: f32) -> f32 {
    if a < b { b } else { a }
}
fn fmin(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

fn between(c: u32, a: u32, b: u32) -> bool {
    c >= a && c <= b
}

fn indic(c: u32) -> bool {
    between(c, 0x0900, 0x0DFF)
}

fn virama(c: u32) -> bool {
    indic(c) && (c & 0x7F) == 0x4D
}

fn consonant(c: u32) -> bool {
    indic(c) && (between(c & 0x7F, 0x15, 0x39) || between(c & 0x7F, 0x58, 0x5F))
}

fn extends(c: u32) -> bool {
    if indic(c) {
        let b = c & 0x7F;
        return b <= 0x03 || b == 0x3C || between(b, 0x3E, 0x4F) || between(b, 0x51, 0x57) || b == 0x62 || b == 0x63
            || c == 0x093A || c == 0x093B;
    }
    matches!(c,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x05BF | 0x05C1 | 0x05C2 | 0x05C4 | 0x05C5 | 0x05C7
        | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7 | 0x06E8
        | 0x06EA..=0x06ED | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x0EB1 | 0x0EB4..=0x0EBC
        | 0x0EC8..=0x0ECE | 0x1160..=0x11FF | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200C | 0x200D
        | 0x20D0..=0x20FF | 0x302A..=0x302F | 0x3099 | 0x309A | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F
        | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F | 0xE0100..=0xE01EF)
}

fn regional(c: u32) -> bool {
    between(c, 0x1F1E6, 0x1F1FF)
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c >= 0x80
}

fn format_number(mut v: f64, decimals: i32, separator: i32) -> Vec<u8> {
    let decimals = decimals.clamp(0, 63) as usize;
    if !v.is_finite() {
        v = if v.is_nan() { 0.0 } else { 1e15f64.copysign(v) };
    }
    let mut s = format!("{:.*}", decimals, v.clamp(-1e15, 1e15)).into_bytes();
    s.truncate(63); // the C++ version prints into char[64]
    if s[0] == b'-' && !s.iter().any(|b| (b'1'..=b'9').contains(b)) {
        s.remove(0);
    }
    let negative = s[0] == b'-';
    if negative {
        s.remove(0);
    }
    let point = s.iter().position(|&b| b == b'.');
    let whole = &s[..point.unwrap_or(s.len())];
    let group = match separator {
        1 => b',',
        2 => b'.',
        _ => b' ',
    };
    let mut out = Vec::new();
    if negative {
        out.push(b'-');
    }
    for (i, &d) in whole.iter().enumerate() {
        if separator > 0 && i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(group);
        }
        out.push(d);
    }
    if let Some(p) = point {
        out.push(if separator == 2 { b',' } else { b'.' });
        out.extend_from_slice(&s[p + 1..]);
    }
    out
}

pub fn mix(x: u64) -> u64 {
    let mut x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

/// Decodes `s`; if `starts` is given, the byte offset of each code point is appended to it.
pub fn code_points(s: &[u8], mut starts: Option<&mut Vec<i32>>) -> Vec<u32> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let b = s[i];
        let length: usize = if b < 0x80 {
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
        let mut c: u32 = if length == 1 {
            if b < 0x80 { b as u32 } else { 0xFFFD }
        } else {
            b as u32 & (0x7F >> length)
        };
        let mut valid = i + length <= s.len();
        let mut k = 1;
        while valid && k < length {
            let next = s[i + k];
            valid = (next & 0xC0) == 0x80;
            c = (c << 6) | (next & 0x3F) as u32;
            k += 1;
        }
        if let Some(st) = starts.as_deref_mut() {
            st.push(i as i32);
        }
        out.push(if valid { c } else { 0xFFFD });
        i += if valid { length } else { 1 };
    }
    out
}

pub fn utf8(c: u32) -> Vec<u8> {
    let tail = |shift: u32| (0x80 | ((c >> shift) & 0x3F)) as u8;
    if c < 0x80 {
        vec![c as u8]
    } else if c < 0x800 {
        vec![(0xC0 | (c >> 6)) as u8, tail(0)]
    } else if c < 0x10000 {
        vec![(0xE0 | (c >> 12)) as u8, tail(6), tail(0)]
    } else {
        vec![(0xF0 | (c >> 18)) as u8, tail(12), tail(6), tail(0)]
    }
}

pub fn space(c: u32) -> bool {
    matches!(c, 0x20 | 0x09 | 0x0A | 0x0D | 0x0B | 0x0C | 0x85 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029
        | 0x202F | 0x205F | 0x3000)
}

pub fn spaceless(c: u32) -> bool {
    matches!(c, 0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x3040..=0x30FF | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF66..=0xFF9F)
}

// std::binary_search; written out so unsorted input gives the same answer as C++.
fn contains_sorted(v: &[i32], value: i32) -> bool {
    let (mut first, mut len) = (0, v.len());
    while len > 0 {
        let half = len >> 1;
        if v[first + half] < value {
            first += half + 1;
            len -= half + 1;
        } else {
            len = half;
        }
    }
    first < v.len() && value >= v[first]
}

pub fn split(text: &[u8], word_breaks: &[i32]) -> Segments {
    let mut s = Segments { character: vec![-1; text.len()], word: vec![-1; text.len()], characters: 0, words: 0 };
    let mut starts = Vec::new();
    let cps = code_points(text, Some(&mut starts));
    let mut regionals = 0;
    let (mut in_word, mut word_head) = (false, false);
    for i in 0..cps.len() {
        let c = cps[i];
        let previous = if i > 0 { cps[i - 1] } else { 0 };
        let joins = i > 0
            && (extends(c) || previous == 0x200D || (virama(previous) && consonant(c))
                || (previous == '\r' as u32 && c == '\n' as u32) || (regional(c) && regionals % 2 == 1));
        regionals = if regional(c) { if joins { regionals + 1 } else { 1 } } else { 0 };
        if !joins {
            s.characters += 1;
            word_head = !space(c);
            let cut = in_word && word_head && (spaceless(c) || spaceless(previous))
                && contains_sorted(word_breaks, starts[i]);
            if word_head && (!in_word || cut) {
                s.words += 1;
            }
            in_word = word_head;
        }
        let end = if i + 1 < cps.len() { starts[i + 1] as usize } else { text.len() };
        for b in starts[i] as usize..end {
            s.character[b] = s.characters - 1;
            s.word[b] = if word_head { s.words - 1 } else { -1 };
        }
    }
    s
}

/// Returns `(ranks, steps)`.
pub fn ranks(count: i32, direction: i32, seed: u64) -> (Vec<i32>, i32) {
    let mut ranks: Vec<i32> = (0..count.max(0)).collect();
    let mut steps = count;
    if count <= 0 {
        return (ranks, steps);
    }
    if direction == FROM_END {
        for r in &mut ranks {
            *r = count - 1 - *r;
        }
    } else if direction == FROM_CENTRE {
        for (i, r) in ranks.iter_mut().enumerate() {
            *r = (i as f64 - (count - 1) as f64 * 0.5).abs().floor() as i32;
        }
        steps = ranks.iter().copied().max().unwrap_or(0) + 1;
    } else if direction == RANDOM {
        let mut order: Vec<i32> = (0..count).collect();
        order.sort_by_cached_key(|&a| mix(seed ^ mix(a as u64 + 1))); // stable
        for (k, &o) in order.iter().enumerate() {
            ranks[o as usize] = k as i32;
        }
    }
    (ranks, steps)
}

pub fn shuffled_ranks(count: i32, seed: f32) -> Vec<i32> {
    const MASK: u64 = (1 << 48) - 1;
    const MULTIPLIER: u64 = 0x5DEECE66D;
    let scaled = seed * 35432882176.0f32;
    let start = 15234322.0f32 + scaled;
    let key: i64 = if start.is_finite() { (start as f64).clamp(-9.2e18, 9.2e18) as i64 } else { 0 };
    let mut state = (key as u64 ^ MULTIPLIER) & MASK;
    let mut next = || {
        state = state.wrapping_mul(MULTIPLIER).wrapping_add(0xB) & MASK;
        (state >> 17) as i64
    };
    let mut ranks: Vec<i32> = (0..count.max(0)).collect();
    let mut i = count;
    while i > 1 {
        let n = i as i64;
        let j = if (i & -i) == i {
            (n * next()) >> 31
        } else {
            loop {
                let bits = next();
                let j = bits % n;
                if bits - j + (n - 1) <= i32::MAX as i64 {
                    break j;
                }
            }
        };
        ranks.swap(i as usize - 1, j as usize);
        i -= 1;
    }
    ranks
}

pub fn reveal(progress: f32, rank: i32, steps: i32, softness: f32) -> f32 {
    if steps <= 0 {
        return 1.0;
    }
    let soft = fmax(softness, 0.0);
    ((progress * (steps as f32 + soft) - rank as f32) / (1.0 + soft)).clamp(0.0, 1.0)
}

pub fn range_weight(shape: i32, index: i32, count: i32, mut start: f32, mut end: f32) -> f32 {
    if count <= 0 {
        return 0.0;
    }
    if start > end {
        std::mem::swap(&mut start, &mut end);
    }
    let a = index as f32 / count as f32;
    let b = index.wrapping_add(1) as f32 / count as f32;
    let x = (a + b) / 2.0;
    if shape == SQUARE {
        return ((fmin(b, end) - fmax(a, start)) * count as f32).clamp(0.0, 1.0);
    }
    let width = end - start;
    if shape == RAMP_UP || shape == RAMP_DOWN {
        let u = if width > 1e-6 {
            ((x - start) / width).clamp(0.0, 1.0)
        } else if x >= start {
            1.0
        } else {
            0.0
        };
        return if shape == RAMP_UP { u } else { 1.0 - u };
    }
    if x < start || x > end || !(width > 1e-6) {
        return 0.0;
    }
    let u = (x - start) / width;
    if shape == TRIANGLE {
        return 1.0 - (2.0 * u - 1.0).abs();
    }
    if shape == ROUND {
        return fmax(0.0, 1.0 - (2.0 * u - 1.0) * (2.0 * u - 1.0)).sqrt();
    }
    0.5 - 0.5 * (6.2831853f32 * u).cos()
}

pub fn count_numbers(text: &[u8], add: f64, multiply: f64, decimals: i32, separator: i32) -> Vec<u8> {
    let point = if separator == 2 { b',' } else { b'.' };
    let group = |c: u8| if separator == 2 { c == b'.' } else { c == b',' || (separator == 3 && c == b' ') };
    let digit = |i: usize| i < text.len() && text[i].is_ascii_digit();
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let sign = text[i] == b'-' && digit(i + 1) && (i == 0 || (!is_word(text[i - 1]) && text[i - 1] != point));
        if !digit(i) && !sign {
            out.push(text[i]);
            i += 1;
            continue;
        }
        let mut j = i + sign as usize;
        let mut lead = j;
        let mut digits = String::from(if sign { "-" } else { "" });
        while digit(j) {
            digits.push(text[j] as char);
            j += 1;
        }
        while j - lead <= 3 && j + 3 < text.len() && group(text[j]) && digit(j + 1) && digit(j + 2) && digit(j + 3)
            && !digit(j + 4)
        {
            digits.extend(text[j + 1..j + 4].iter().map(|&b| b as char));
            j += 4;
            lead = j - 3;
        }
        let mut places: i32 = 0;
        if j + 1 < text.len() && text[j] == point && digit(j + 1) {
            digits.push('.');
            j += 1;
            while digit(j) {
                digits.push(text[j] as char);
                j += 1;
                places += 1;
            }
        }
        // `digits` is always -?D+(.D+)?, which parses (overflow gives infinity, as strtod does).
        let x = digits.parse::<f64>().unwrap_or(0.0);
        // The C++ build fused this on arm64; keep the same last digit there.
        let value = if cfg!(target_arch = "aarch64") { x.mul_add(multiply, add) } else { x * multiply + add };
        out.extend(format_number(value, if decimals < 0 { places } else { decimals.min(6) }, separator));
        i = j;
    }
    out
}

pub fn frame_ms(ms: f64, fps: i32) -> f64 {
    if !ms.is_finite() {
        return 0.0;
    }
    let rate = fps.clamp(1, 1000) as i64;
    let whole = ms.clamp(-3.6e11, 3.6e11).round() as i64;
    let up = (whole + 1) * rate + 999;
    let frame = if up >= 0 { up / 1000 } else { -((999 - up) / 1000) };
    (frame - 1) as f64 * 1000.0 / rate as f64
}

pub fn format_timecode(mut seconds: f64, fps: f64, format: i32) -> String {
    if !seconds.is_finite() {
        seconds = 0.0;
    }
    let negative = seconds < 0.0;
    let s = seconds.abs().min(3.6e8);
    let rate: i64 = if fps.is_finite() { fps.clamp(1.0, 1000.0).round() as i64 } else { 30 };
    let frames = (s * rate as f64 + 1e-6).floor() as i64;
    let whole = (s + 1e-6).floor() as i64;
    let hundredths = (s * 100.0 + 1e-6).floor() as i64;
    let body = match format {
        HMS => format!("{:02}:{:02}:{:02}", whole / 3600, whole / 60 % 60, whole % 60),
        MS => format!("{:02}:{:02}", whole / 60, whole % 60),
        MS_HUNDREDTHS => format!("{:02}:{:02}.{:02}", hundredths / 6000, hundredths / 100 % 60, hundredths % 100),
        S_HUNDREDTHS => format!("{}.{:02}", hundredths / 100, hundredths % 100),
        FRAMES => format!("{}", frames),
        MSF => format!("{:02}:{:02}:{:02}", frames / (60 * rate), frames / rate % 60, frames % rate),
        _ => format!(
            "{:02}:{:02}:{:02}:{:02}",
            frames / (3600 * rate),
            frames / (60 * rate) % 60,
            frames / rate % 60,
            frames % rate
        ),
    };
    let nonzero = match format {
        FRAMES | HMSF | MSF => frames > 0,
        HMS | MS => whole > 0,
        _ => hundredths > 0,
    };
    if negative && nonzero { format!("-{body}") } else { body }
}

#[allow(clippy::too_many_arguments)]
pub fn scramble(
    text: &[u8], progress: f32, direction: i32, seed: u64, tick: i64, charset: i32, custom: &[u8], keep_spaces: bool,
    amount: f32, start: f32, end: f32,
) -> Vec<u8> {
    const SETS: [&str; 6] = [
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "abcdefghijklmnopqrstuvwxyz",
        "0123456789",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
        "!#$%&*+-=?@^~<>/|\\{}[]",
    ];
    let mut pool: Vec<u32> = Vec::new();
    if charset == CUSTOM {
        pool.extend(code_points(custom, None).into_iter().filter(|&c| !space(c)));
    }
    if pool.is_empty() {
        pool = code_points(SETS[charset.clamp(0, 5) as usize].as_bytes(), None);
    }
    let seg = split(text, &[]);
    let mut clusters: Vec<(usize, usize)> = Vec::new();
    for b in 0..text.len() {
        if b == 0 || seg.character[b] != seg.character[b - 1] {
            clusters.push((b, b));
        }
        if let Some(last) = clusters.last_mut() {
            last.1 = b + 1;
        }
    }
    let mut eligible = vec![-1i32; clusters.len()];
    let mut count = 0;
    for (k, &(from, to)) in clusters.iter().enumerate() {
        let c = code_points(&text[from..to], None)[0];
        if c != '\n' as u32 && c != '\r' as u32 && !(keep_spaces && space(c)) {
            eligible[k] = count;
            count += 1;
        }
    }
    let (order, steps) = ranks(count, direction, seed);
    let mut out = Vec::new();
    for (k, &(from, to)) in clusters.iter().enumerate() {
        let e = eligible[k];
        let selection = (mix(seed ^ mix(k as u64 + 0xa37)) >> 40) as f32 / 16777216.0;
        let position = (k as f32 + 0.5) / fmax(clusters.len() as f32, 1.0);
        if e < 0 || reveal(progress, order[e as usize], steps, 0.0) >= 1.0 || amount <= selection || position < start
            || position >= end
        {
            out.extend_from_slice(&text[from..to]);
            continue;
        }
        let h = mix(seed
            ^ mix((k as u64).wrapping_mul(0x632be59bd9b4e019).wrapping_add(1))
            ^ mix((tick as u64).wrapping_add(0x51ed27)));
        out.extend(utf8(pool[(h % pool.len() as u64) as usize]));
    }
    out
}

fn stop(c: u32) -> bool {
    matches!(c, 0x2E | 0x2C | 0x21 | 0x3F | 0x3B | 0x3A | 0x2026 | 0x3001 | 0x3002 | 0xFF01 | 0xFF0C | 0xFF1A | 0xFF1B
        | 0xFF1F)
}

fn silent(c: u32) -> bool {
    space(c) || stop(c) || (c < 128 && !(c as u8).is_ascii_alphanumeric()) || between(c, 0x2010, 0x205E)
        || between(c, 0x3000, 0x303F) || between(c, 0xFF01, 0xFF0F)
}

fn firsts(text: &[u8]) -> Vec<u32> {
    let mut starts = Vec::new();
    let cps = code_points(text, Some(&mut starts));
    let s = split(text, &[]);
    let mut first = vec![0u32; s.characters as usize];
    let mut seen = vec![false; s.characters as usize];
    for (&cp, &at) in cps.iter().zip(&starts) {
        let c = s.character[at as usize];
        if c >= 0 && !seen[c as usize] {
            seen[c as usize] = true;
            first[c as usize] = cp;
        }
    }
    first
}

fn typed(first: &[u32], speed: f32, pause: f32) -> Vec<f32> {
    let mut at = vec![0.0f32; first.len()];
    let step = 1.0 / (if speed.is_finite() { speed } else { 30.0 }).clamp(0.1, 1000.0);
    let pause = if pause.is_finite() { fmax(pause, 0.0) } else { 0.0 };
    let mut clock = 0.0f32;
    for k in 0..first.len() {
        at[k] = clock;
        if space(first[k]) {
            continue;
        }
        clock += step;
        if stop(first[k])
            && (k + 1 == first.len() || space(first[k + 1]) || (first[k] >= 0x3000 && !stop(first[k + 1])))
        {
            clock += pause;
        }
    }
    at
}

fn signed(h: u64) -> f32 {
    (h >> 40) as f32 / 8388607.5 - 1.0
}

pub fn space_rows(before: f32, space: f32, count: i32, width: f32) -> Vec<i32> {
    if count <= 0 || !(space > 0.0) || !space.is_finite() || !before.is_finite() || !width.is_finite() {
        return vec![count.max(0)];
    }
    let fit = |room: f32| (room / space + 1e-3).floor().clamp(0.0, count as f32) as i32;
    let mut rows = vec![fit(width - before)];
    if !(before > 0.0) {
        rows[0] = rows[0].max(1);
    }
    let full = fit(width).max(1);
    let mut left = count - rows[0];
    while left > 0 {
        let row = left.min(full);
        rows.push(row);
        left -= row;
    }
    rows
}

pub fn type_times(text: &[u8], speed: f32, pause: f32) -> Vec<f32> {
    typed(&firsts(text), speed, pause)
}

pub fn blip_times(text: &[u8], speed: f32, pause: f32, every: i32) -> Vec<f32> {
    let first = firsts(text);
    let at = typed(&first, speed, pause);
    first
        .iter()
        .zip(&at)
        .filter(|&(&c, _)| !silent(c))
        .step_by(every.max(1) as usize)
        .map(|(_, &t)| t)
        .collect()
}

pub fn picked(index: i32, seed: u64, seconds: f32, fraction: f32, every: f32) -> bool {
    if !(fraction < 1.0) {
        return true;
    }
    if !(fraction > 0.0) {
        return false;
    }
    let round: i64 =
        if every > 0.0 && seconds.is_finite() { (seconds as f64 / every as f64).floor() as i64 } else { 0 };
    let h = mix(seed ^ 0x5DEECE66D ^ mix((index as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ mix(round as u64)));
    (signed(h) + 1.0) * 0.5 < fraction
}

#[allow(clippy::too_many_arguments)]
pub fn shake(
    style: i32, index: i32, seed: u64, seconds: f32, speed: f32, cycles: f32, spread: f32, amount: f32, turn: f32,
) -> Wiggle {
    let mut w = Wiggle::default();
    if !seconds.is_finite() {
        return w;
    }
    let random = |step: i64, axis: u64| {
        signed(mix(seed ^ mix((index as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ mix(step as u64 ^ (axis << 56)))))
    };
    if style <= 1 {
        let clock = seconds as f64 * fmax(speed, 0.0) as f64;
        let step = clock.floor() as i64;
        let f = if style == 0 { (clock - step as f64) as f32 } else { 0.0 };
        let s = f * f * (3.0 - 2.0 * f);
        let at = |axis: u64| {
            random(step, axis) + (random(step.wrapping_add(1), axis) - random(step, axis)) * s
        };
        w.x = amount * at(1);
        w.y = amount * at(2);
        w.angle = turn * at(3);
        return w;
    }
    let phase = 6.2831853f32 * ((seconds as f64 * cycles as f64) % 1.0) as f32 - index as f32 * spread * 0.017453293f32;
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

/// C ABI used by shared/cpp/textanim_rust.cpp. Variable length results go to a `Sink`,
/// which copies them into the caller's std::string or std::vector.
pub mod ffi {
    use super::*;

    pub type Sink = unsafe extern "C" fn(out: *mut u8, data: *const u8, n: usize);

    unsafe fn send<T>(sink: Sink, out: *mut u8, v: &[T]) {
        unsafe { sink(out, v.as_ptr().cast(), v.len()) }
    }

    unsafe fn slice<'a, T>(data: *const T, n: usize) -> &'a [T] {
        if n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, n) } }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn am_text_mix(x: u64) -> u64 { mix(x) }
    #[unsafe(no_mangle)]
    pub extern "C" fn am_text_space(c: u32) -> bool { space(c) }
    #[unsafe(no_mangle)]
    pub extern "C" fn am_text_spaceless(c: u32) -> bool { spaceless(c) }
    #[unsafe(no_mangle)]
    pub extern "C" fn am_text_reveal(progress: f32, rank: i32, steps: i32, softness: f32) -> f32 { reveal(progress, rank, steps, softness) }
    #[unsafe(no_mangle)]
    pub extern "C" fn am_text_range_weight(shape: i32, index: i32, count: i32, start: f32, end: f32) -> f32 { range_weight(shape, index, count, start, end) }
    #[unsafe(no_mangle)]
    pub extern "C" fn am_text_frame_ms(ms: f64, fps: i32) -> f64 { frame_ms(ms, fps) }
    #[unsafe(no_mangle)]
    pub extern "C" fn am_text_picked(index: i32, seed: u64, seconds: f32, fraction: f32, every: f32) -> bool { picked(index, seed, seconds, fraction, every) }
    #[unsafe(no_mangle)]
    pub extern "C" fn am_text_shake(style: i32, index: i32, seed: u64, seconds: f32, speed: f32, cycles: f32, spread: f32, amount: f32, turn: f32) -> Wiggle {
        shake(style, index, seed, seconds, speed, cycles, spread, amount, turn)
    }

    /// # Safety
    /// For every function below: pointers are valid for their lengths and `sink` accepts `out`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_code_points(text: *const u8, n: usize, sink: Sink, out: *mut u8, starts_out: *mut u8) {
        let mut starts = Vec::new();
        let points = code_points(unsafe { slice(text, n) }, Some(&mut starts));
        unsafe {
            send(sink, out, &points);
        }
        if !starts_out.is_null() {
            // `starts` is an int vector, so it needs its own sink.
            unsafe { am_text_fill_ints(starts_out, starts.as_ptr(), starts.len()) }
        }
    }

    unsafe extern "C" {
        fn am_text_fill_ints(out: *mut u8, data: *const i32, n: usize);
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_utf8(c: u32, sink: Sink, out: *mut u8) {
        unsafe { send(sink, out, &utf8(c)) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_split(text: *const u8, n: usize, breaks: *const i32, nb: usize, sink: Sink, character: *mut u8, word: *mut u8, words: *mut i32) -> i32 {
        let s = split(unsafe { slice(text, n) }, unsafe { slice(breaks, nb) });
        unsafe {
            send(sink, character, &s.character);
            send(sink, word, &s.word);
            words.write(s.words);
        }
        s.characters
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_ranks(count: i32, direction: i32, seed: u64, sink: Sink, out: *mut u8) -> i32 {
        let (r, steps) = ranks(count, direction, seed);
        unsafe { send(sink, out, &r) };
        steps
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_shuffled_ranks(count: i32, seed: f32, sink: Sink, out: *mut u8) {
        unsafe { send(sink, out, &shuffled_ranks(count, seed)) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_count_numbers(text: *const u8, n: usize, add: f64, multiply: f64, decimals: i32, separator: i32, sink: Sink, out: *mut u8) {
        let r = count_numbers(unsafe { slice(text, n) }, add, multiply, decimals, separator);
        unsafe { send(sink, out, &r) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_timecode(seconds: f64, fps: f64, format: i32, sink: Sink, out: *mut u8) {
        unsafe { send(sink, out, format_timecode(seconds, fps, format).as_bytes()) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_scramble(text: *const u8, n: usize, progress: f32, direction: i32, seed: u64, tick: i64, charset: i32,
        custom: *const u8, nc: usize, keep_spaces: bool, amount: f32, start: f32, end: f32, sink: Sink, out: *mut u8) {
        let r = scramble(unsafe { slice(text, n) }, progress, direction, seed, tick, charset, unsafe { slice(custom, nc) }, keep_spaces, amount, start, end);
        unsafe { send(sink, out, &r) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_space_rows(before: f32, space: f32, count: i32, width: f32, sink: Sink, out: *mut u8) {
        unsafe { send(sink, out, &space_rows(before, space, count, width)) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_type_times(text: *const u8, n: usize, speed: f32, pause: f32, sink: Sink, out: *mut u8) {
        unsafe { send(sink, out, &type_times(slice(text, n), speed, pause)) }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn am_text_blip_times(text: *const u8, n: usize, speed: f32, pause: f32, every: i32, sink: Sink, out: *mut u8) {
        unsafe { send(sink, out, &blip_times(slice(text, n), speed, pause, every)) }
    }
}

#[cfg(test)]
mod tests {
    // Expected values come from the C++ version.
    use super::*;

    fn near(got: &[f32], want: &[f32]) {
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() <= 1e-5 * w.abs().max(1.0), "{g} != {w}");
        }
    }

    #[test]
    fn matches_cpp() {
        assert_eq!(mix(42), 13679457532755275413);
        assert_eq!(shuffled_ranks(8, 0.25), [1, 6, 4, 5, 7, 0, 3, 2]);
        assert_eq!(ranks(7, RANDOM, 9).0, [1, 5, 0, 6, 4, 3, 2]);
        assert_eq!(count_numbers(b"$1,234.50 and -7", 0.0, 1000.0, -1, 1), b"$1,234,500.00 and -7,000");
        assert_eq!(format_timecode(-3723.5, 30.0, HMSF), "-01:02:03:15");
        assert_eq!(scramble(b"Hello world", 0.3, FROM_START, 5, 2, UPPER, b"", true, 1.0, 0.0, 1.0), b"HelWR FWCSA");
        near(&type_times(b"Hi, yo.", 20.0, 0.5), &[0.0, 0.05, 0.1, 0.65, 0.65, 0.7, 0.75]);
        let w = shake(0, 3, 11, 1.3, 4.0, 1.0, 30.0, 10.0, 5.0);
        near(&[w.x, w.y, w.angle], &[1.9001663, 7.6701903, 0.55131924]);
        near(&[range_weight(SMOOTH, 2, 10, 0.0, 1.0), reveal(0.4, 2, 8, 2.0)], &[0.5, 0.6666667]);
    }
}
