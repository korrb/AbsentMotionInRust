pub fn step(l: f64, smoothing: f64, u: f64) -> f64 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_step() {
        assert!((step(0.25, 0.0, 0.6) - 0.5).abs() < 1e-9);
        assert!((step(0.25, 0.5, 0.7) - 0.662).abs() < 1e-9);
    }
}
