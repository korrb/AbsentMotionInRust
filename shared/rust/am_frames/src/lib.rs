//! Port of shared/cpp/frames.h (AbsentMotion, Apache-2.0).

#[inline]
pub fn latest_ms(time_ms: f64) -> f64 {
    time_ms + 0.999
}

#[inline]
pub fn held_ms(time_ms: f64, start_ms: f64, fps: f64) -> f64 {
    start_ms + ((latest_ms(time_ms) - start_ms) * fps / 1000.0).floor() * 1000.0 / fps
}

#[inline]
pub fn middle_ms(time_ms: f64, start_ms: f64, fps: f64) -> f64 {
    start_ms + ((((time_ms - start_ms) * fps / 1000.0 - 1e-6).ceil() - 1.0).max(0.0) + 0.5) * 1000.0 / fps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_cpp() {
        assert!((latest_ms(100.0) - 100.999).abs() < 1e-12);
        assert!((held_ms(100.0, 0.0, 30.0) - 100.0).abs() < 1e-9);
        assert!((held_ms(50.0, 0.0, 30.0) - (1000.0 / 30.0)).abs() < 1e-9);
        assert!((middle_ms(0.0, 0.0, 30.0) - (500.0 / 30.0)).abs() < 1e-9);
        assert!((middle_ms(100.0, 0.0, 30.0) - (2.5 * 1000.0 / 30.0)).abs() < 1e-9);
    }
}
