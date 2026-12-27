//! Supported CSS timing curves shared by Charlotte controls.

/// Control points from Charlotte's `packages/utils`.
pub const DEFAULT_EASE: [f32; 4] = [0.22, 1., 0.36, 1.];

/// Evaluate the CSS cubic Bézier at a normalized elapsed time.
pub fn ease(time: f32) -> f32 {
    cubic_bezier(time, DEFAULT_EASE)
}

/// CSS timing curve with x control points in the inclusive range 0..=1.
pub fn cubic_bezier(time: f32, points: [f32; 4]) -> f32 {
    if time <= 0. || time >= 1. {
        return time.clamp(0., 1.);
    }
    let [x1, y1, x2, y2] = points;
    let curve = |t: f32, a, b| {
        let u = 1. - t;
        t * (3. * u * (u * a + t * b) + t * t)
    };
    // The x coordinate increases monotonically. Solve for the parameter
    // before evaluating y, since elapsed time is not the curve parameter.
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..18 {
        let mid = (lo + hi) / 2.;
        if curve(mid, x1, x2) < time {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve((lo + hi) / 2., y1, y2)
}

#[derive(Default, Debug, Clone, Copy)]
pub(crate) struct Spring {
    pub value: f32,
    pub velocity: f32,
}

impl Spring {
    /// Advance by `dt` seconds. Returns whether another frame is needed.
    pub fn step(&mut self, target: f32, dt: f32, stiffness: f32, damping: f32, mass: f32) -> bool {
        // Bound integration steps even if the compositor misses a frame.
        let steps = (dt * 240.).ceil().max(1.);
        let h = dt / steps;
        for _ in 0..steps as usize {
            let force = stiffness * (target - self.value) - damping * self.velocity;
            self.velocity += force * h / mass;
            self.value += self.velocity * h;
        }
        // Near large coordinates a substep can round back to the same f32.
        let tolerance = (target.abs() * f32::EPSILON * 10.).max(0.001);
        if (self.value - target).abs() < tolerance
            && self.velocity.abs() < 0.02_f32.max(10. * tolerance)
        {
            self.set(target);
            return false;
        }
        true
    }

    /// Set a value immediately, discarding any momentum.
    pub fn set(&mut self, value: f32) {
        self.value = value;
        self.velocity = 0.;
    }

    /// Normalized lens growth on press and return on release. Reduced
    /// motion removes the effect even when enabled partway through a press.
    pub fn press(&mut self, pressed: bool, dt: f32, reduced: bool) -> bool {
        if reduced {
            self.set(0.);
            return false;
        }
        self.step(f32::from(pressed), dt, 420., 22., 0.7)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_follows_time_axis() {
        assert_eq!(ease(0.), 0.);
        assert_eq!(ease(1.), 1.);
        // At t = 1/2, (x,y) = (0.3425, 0.875).
        assert!((ease(0.3425) - 0.875).abs() < 0.00001);
    }

    #[test]
    fn press_and_release_stop_requesting_frames() {
        let mut spring = Spring::default();
        for pressed in [true, false] {
            let mut frames = 0;
            while spring.press(pressed, 1. / 60., false) {
                frames += 1;
                assert!(frames < 120);
            }
            assert!(frames > 0);
            assert_eq!(spring.value, f32::from(pressed));
            assert_eq!(spring.velocity, 0.);
        }
    }

    #[test]
    fn reducing_motion_cancels_an_active_press() {
        let mut spring = Spring::default();
        assert!(spring.press(true, 0.016, false));
        assert!(spring.value > 0.);
        assert!(!spring.press(true, 0.016, true));
        assert_eq!((spring.value, spring.velocity), (0., 0.));
        assert!(!spring.press(false, 0.016, false));
    }

    #[test]
    fn settles_at_large_pixel_coordinates() {
        let mut spring = Spring {
            value: 2100. - 1. / 512.,
            velocity: 0.,
        };
        for _ in 0..300 {
            if !spring.step(2100., 0.016, 350., 35., 1.) {
                break;
            }
        }
        assert_eq!(spring.value, 2100.);
        assert_eq!(spring.velocity, 0.);
    }
}
