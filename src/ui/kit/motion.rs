//! How things move. The curves go from 0 to 1 as their input does.

/// The most time that a frame counts for, so that a slow one skips nothing.
pub const LONGEST_FRAME: f32 = 0.04;

/// Slows down towards the end.
pub fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

/// Starts and ends slowly. The same backwards, so that one thing makes room for another evenly.
pub fn ease_in_out(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// Slows down towards the end, but goes a little too far first.
pub fn overshoot(x: f32) -> f32 {
    const MORE: f32 = 1.4;
    let left = x - 1.0;
    1.0 + (MORE + 1.0) * left.powi(3) + MORE * left.powi(2)
}

/// The next value on the way from one to another. `haste` is about the part of the way that it covers.
pub fn approach(from: f32, to: f32, haste: f32) -> f32 {
    // There at last.
    if (to - from).abs() < 0.001 {
        to
    } else {
        from + (to - from) * (1.0 - (-haste).exp())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_begin_and_end_in_place() {
        for curve in [ease_out, ease_in_out, overshoot] {
            assert!(curve(0.0).abs() < 1e-6);
            assert_eq!(curve(1.0), 1.0);
        }
        for x in [0.1, 0.25, 0.4] {
            assert!((ease_in_out(x) + ease_in_out(1.0 - x) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn an_approach_arrives() {
        let mut x = 0.0;
        for _ in 0..200 {
            let next = approach(x, 1.0, 0.15);
            assert!(next >= x);
            x = next;
        }
        assert_eq!(x, 1.0);
    }
}
