//! Fixed light mesh from Charlotte's AmbientBackground.

use gpui::{
    App, Bounds, ContentMask, ElementId, Pixels, RenderImage, Window, canvas, fill, outline, point,
    prelude::*, px, rgb, size, white,
};
use image::{Frame, Rgba, RgbaImage};
use std::{
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

type Drift = [[f32; 3]; 3];
// Translation in percent of the diameter and scale at 25%, 50% and 75%.
// Rotation has no effect on a circular gradient.
const A: Drift = [[14., -10., 1.15], [-8., 16., 0.85], [10., 6., 1.08]];
const B: Drift = [[-16., 8., 0.9], [10., -14., 1.22], [-8., -4., 1.03]];
const C: Drift = [[8., 14., 1.1], [-14., -8., 0.88], [4., -10., 1.12]];
const D: Drift = [[-10., -8., 1.18], [8., 10., 0.82], [-4., 4., 1.1]];

struct Blob {
    color: u32,
    width: i32,
    top: i32,
    left: i32,
    drift: Drift,
    period: f32,
    offset: f32,
}

const BLOBS: [Blob; 5] = [
    Blob {
        color: 0xf8fbff,
        width: 68,
        top: -8,
        left: -6,
        drift: A,
        period: 22.,
        offset: 0.,
    },
    Blob {
        color: 0xf3f8ff,
        width: 60,
        top: 20,
        left: 55,
        drift: B,
        period: 28.,
        offset: 6.,
    },
    Blob {
        color: 0xedf4ff,
        width: 56,
        top: 50,
        left: 8,
        drift: C,
        period: 25.,
        offset: 12.,
    },
    Blob {
        color: 0xe4efff,
        width: 50,
        top: 55,
        left: 60,
        drift: D,
        period: 31.,
        offset: 3.,
    },
    Blob {
        color: 0xdbeaff,
        width: 48,
        top: 10,
        left: 28,
        drift: C,
        period: 34.,
        offset: 18.,
    },
];

// Five immutable BGRA sprites stay in the atlas across animation frames.
// Paint only changes their destination rectangles, even on resize.
static SPRITES: LazyLock<[Arc<RenderImage>; 5]> = LazyLock::new(|| {
    BLOBS.map(|blob| {
        let [_, r, g, b] = blob.color.to_be_bytes();
        let image = RgbaImage::from_fn(128, 128, |x, y| {
            let radius = (x as f32 - 63.5).hypot(y as f32 - 63.5) / 64.;
            Rgba([b, g, r, opacity(radius)])
        });
        Arc::new(RenderImage::new([Frame::new(image)]))
    })
});

fn opacity(radius: f32) -> u8 {
    let stops = [255., 179., 102., 26., 0.];
    let t = radius.min(1.) * 4.;
    let i = (t as usize).min(3);
    (stops[i] + (stops[i + 1] - stops[i]) * (t - i as f32)).round() as u8
}

fn ease(time: f32) -> f32 {
    crate::motion::cubic_bezier(time, [0.45, 0., 0.55, 1.])
}

impl Blob {
    fn phase(&self, seconds: f32) -> (usize, f32) {
        let cycle = ((seconds + self.offset) / self.period) % 2.;
        let t = (1. - (cycle - 1.).abs()) * 4.;
        let i = (t as usize).min(3);
        (i, ease(t - i as f32))
    }

    fn transform(&self, seconds: f32) -> [f32; 3] {
        let (i, k) = self.phase(seconds);
        let rest = [0., 0., 1.];
        let [a, b, c] = self.drift;
        let keys = [rest, a, b, c, rest];
        std::array::from_fn(|j| keys[i][j] + k * (keys[i + 1][j] - keys[i][j]))
    }

    // A circular gradient is rotationally symmetric, but its debug label
    // follows the rotating lower-left corner of the fourth CSS layer.
    fn label_origin(&self, rect: Bounds<Pixels>, seconds: f32) -> gpui::Point<Pixels> {
        let (i, k) = self.phase(seconds);
        let angles = [0_f32, 6., -5., 4., 0.];
        let angle = if self.drift == D {
            angles[i] + (angles[i + 1] - angles[i]) * k
        } else {
            0.
        };
        let (sin, cos) = angle.to_radians().sin_cos();
        let r = rect.size.width / 2.;
        rect.origin + point(r * (1. - cos - sin), r * (1. + cos - sin))
    }

    fn bounds(&self, area: Bounds<Pixels>, viewport: Pixels, seconds: f32) -> Bounds<Pixels> {
        let [x, y, scale] = self.transform(seconds);
        let diameter = viewport * (self.width as f32 / 100.);
        let side = diameter * scale;
        let shift = |p: f32| diameter * (p / 100. + (1. - scale) / 2.);
        Bounds::new(
            area.origin
                + point(
                    area.size.width * (self.left as f32 / 100.) + shift(x),
                    area.size.height * (self.top as f32 / 100.) + shift(y),
                ),
            size(side, side),
        )
    }
}

struct Clock {
    last: Option<Instant>,
    elapsed: Duration,
    rate: f32,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            last: None,
            elapsed: Duration::ZERO,
            rate: 1.,
        }
    }
}
impl Clock {
    // Freeze in place. Resuming skips the entire paused interval.
    fn advance(&mut self, now: Instant, animate: bool) -> f32 {
        if let Some(last) = self.last.filter(|_| animate) {
            self.elapsed += now.duration_since(last).mul_f32(self.rate);
        }
        self.last = animate.then_some(now);
        self.elapsed.as_secs_f32()
    }
}

/// Place first in a relative, sized parent. The canvas fills the parent
/// without participating in layout or hit testing. Diameters follow the
/// window width, including in a constrained parent.
#[derive(IntoElement)]
pub struct AmbientBackground {
    id: ElementId,
    debug: bool,
    reduced: bool,
    radius: Pixels,
    rate: f32,
}

impl AmbientBackground {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            debug: false,
            reduced: false,
            radius: px(0.),
            rate: 1.,
        }
    }

    /// Show each gradient's extent and original CSS dimensions.
    pub fn debug(mut self, debug: bool) -> Self {
        self.debug = debug;
        self
    }

    /// Pause motion locally. The application preference always takes precedence.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }

    /// Playback multiplier for inspecting the slow mesh motion. The default
    /// follows the original 22–34 second cycles. Zero pauses in place.
    pub fn speed(mut self, rate: f32) -> Self {
        self.rate = if rate.is_finite() {
            rate.clamp(0., 10.)
        } else {
            1.
        };
        self
    }

    pub fn corner_radius(mut self, radius: Pixels) -> Self {
        self.radius = radius;
        self
    }
}

impl RenderOnce for AmbientBackground {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let clock = window.use_keyed_state(self.id, cx, |_, _| Clock::default());
        canvas(
            |_, _, _| (),
            move |area, _, window, cx| {
                let visible = !area.intersect(&window.content_mask().bounds).is_empty();
                let animate = visible && self.rate > 0. && !self.reduced && !cx.reduce_motion();
                let seconds = clock.update(cx, |clock, _| {
                    let time = clock.advance(Instant::now(), animate);
                    clock.rate = self.rate;
                    time
                });
                if !visible {
                    return;
                }
                if animate {
                    window.request_animation_frame();
                }
                let viewport = window.viewport_size().width;
                window.paint_quad(fill(area, rgb(0xf7faff)).corner_radii(self.radius));
                let rects = BLOBS.map(|blob| blob.bounds(area, viewport, seconds));
                // Cropping a 128px atlas tile rounds its UV origin to a whole
                // texel (several screen pixels). Clip in window coordinates
                // instead, except when the sprite reaches a rounded corner.
                window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                    for (rect, image) in rects.into_iter().zip(SPRITES.iter()) {
                        let r = self.radius;
                        let corner = r > px(0.)
                            && (rect.left() < area.left() + r || rect.right() > area.right() - r)
                            && (rect.top() < area.top() + r || rect.bottom() > area.bottom() - r);
                        let (clip, radius) = if corner { (area, r) } else { (rect, px(0.)) };
                        let _ =
                            window.paint_image(clip, rect, radius.into(), image.clone(), 0, false);
                    }
                });
                if self.debug {
                    window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                        for (i, rect) in rects.into_iter().enumerate() {
                            window.paint_quad(
                                outline(rect, rgb(0xff0000), Default::default())
                                    .border_widths(px(2.))
                                    .corner_radii(rect.size.width / 2.),
                            );
                            let blob = &BLOBS[i];
                            let label = format!(
                                "blob #{i} ({}vw / {}% / {}%)",
                                blob.width, blob.top, blob.left
                            );
                            let mut run = window.text_style().to_run(label.len());
                            run.color = white();
                            let text = window.text_system().shape_line(
                                label.into(),
                                px(10.),
                                &[run],
                                None,
                            );
                            let anchor = blob.label_origin(rect, seconds);
                            let origin = point(
                                anchor
                                    .x
                                    .min(area.right() - text.width - px(8.))
                                    .max(area.left()),
                                anchor.y.min(area.bottom() - px(18. * i as f32)) - px(16.),
                            );
                            let tag = Bounds::new(origin, size(text.width + px(8.), px(16.)));
                            window.paint_quad(fill(tag, rgb(0xdc2626)).corner_radii(px(3.)));
                            let _ = text.paint(
                                origin + point(px(4.), px(0.)),
                                px(16.),
                                Default::default(),
                                None,
                                window,
                                cx,
                            );
                        }
                    });
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_budget_and_viewport_relative_diameter() {
        let area = Bounds::new(point(px(20.), px(40.)), size(px(672.), px(320.)));
        assert_eq!(
            SPRITES
                .iter()
                .map(|s| s.as_bytes(0).unwrap().len())
                .sum::<usize>(),
            320 * 1024
        );
        for width in [800., 1200.] {
            let rect = BLOBS[0].bounds(area, px(width), 0.);
            assert_eq!(rect.size.width, px(width * 0.68));
            assert_eq!(
                rect.origin,
                point(px(20. - 672. * 0.06), px(40. - 320. * 0.08))
            );
        }
    }

    #[test]
    fn motion_freezes_and_resumes_without_catching_up() {
        let mut clock = Clock::default();
        let start = Instant::now();
        for (second, play, expected) in [
            (0, true, 0.),
            (1, true, 1.),
            (2, false, 1.),
            (15, false, 1.),
            (16, true, 1.),
            (17, true, 2.),
        ] {
            assert_eq!(
                clock.advance(start + Duration::from_secs(second), play),
                expected
            );
            assert_eq!(clock.last.is_some(), play);
        }
    }

    #[test]
    fn speed_changes_keep_the_existing_phase() {
        let mut clock = Clock::default();
        let now = Instant::now();
        clock.advance(now, true);
        clock.rate = 4.;
        assert_eq!(clock.advance(now + Duration::from_secs(1), true), 4.);
        clock.rate = 1.;
        assert_eq!(clock.advance(now + Duration::from_secs(2), true), 5.);
    }

    #[test]
    fn css_stops_and_alternating_keyframes() {
        assert_eq!(
            [0., 0.25, 0.5, 0.75, 1., 1.5].map(opacity),
            [255, 179, 102, 26, 0, 0]
        );
        assert_eq!(BLOBS[0].transform(5.5), A[0]);
        assert_eq!(BLOBS[0].transform(27.5), A[2]);
        assert_eq!(BLOBS[1].transform(1.), B[0]);
        assert!((ease(0.5) - 0.5).abs() < 0.0001);
    }
}
