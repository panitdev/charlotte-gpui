//! Phase 0 experiment. Only the surface drawn by the control can be refracted.

use gpui::{
    Bounds, BoxShadow, ClickEvent, MouseButton, MouseMoveEvent, Pixels, Point, RenderImage, Role,
    Window, canvas, div, fill, point, prelude::*, px, rgb, size,
};
use image::{Frame, Rgba, RgbaImage};
use std::{sync::Arc, time::Instant};

// Default geometry in packages/switch/src/index.tsx. The button has a fixed
// sample width so neither the pointer nor the lens changes its hit target.
const TRACK: (f32, f32) = (46., 20.);
const BUTTON: (f32, f32) = (116., 40.);
const TRAVEL: f32 = 17.;
const GRID_SIZE: usize = 100;
const BUTTON_ID: usize = GRID_SIZE;

#[derive(Default, Clone, Copy)]
struct Spring {
    value: f32,
    velocity: f32,
}

impl Spring {
    fn step(&mut self, target: f32, dt: f32, stiffness: f32, damping: f32, mass: f32) -> bool {
        // Bound integration steps even if the compositor misses a frame.
        let steps = (dt * 240.).ceil().max(1.);
        let h = dt / steps;
        for _ in 0..steps as usize {
            let force = stiffness * (target - self.value) - damping * self.velocity;
            self.velocity += force * h / mass;
            self.value += self.velocity * h;
        }
        if (self.value - target).abs() < 0.001 && self.velocity.abs() < 0.02 {
            self.value = target;
            self.velocity = 0.;
            return false;
        }
        true
    }

    fn set(&mut self, value: f32) {
        self.value = value;
        self.velocity = 0.;
    }
}

struct Press {
    start: Point<Pixels>,
    origin: f32,
    dragged: bool,
}

#[derive(Default)]
struct Motion {
    checked: bool,
    press: Option<Press>,
    x: Spring,
    y: Spring,
    previous: (f32, f32),
    stretch_x: Spring,
    stretch_y: Spring,
    bloom: Spring,
    flash: f32,
}

impl Motion {
    fn press(&mut self, start: Point<Pixels>) {
        self.press = Some(Press {
            start,
            origin: self.x.value,
            dragged: false,
        });
    }

    fn drag(&mut self, position: Point<Pixels>, button: bool) {
        let Some(press) = &mut self.press else { return };
        let delta = position - press.start;
        let dx = f32::from(delta.x);
        if button {
            self.x.set(6. * (dx / 30.).tanh());
            self.y.set(6. * (f32::from(delta.y) / 30.).tanh());
        } else if press.dragged || dx.abs() >= 3. {
            press.dragged = true;
            let raw = press.origin + dx;
            let limit = raw.clamp(0., TRAVEL);
            self.x.set(limit + 4. * ((raw - limit) / 16.).tanh());
        }
    }

    fn release(&mut self, button: bool, inside: bool) -> bool {
        let Some(press) = self.press.take() else {
            return false;
        };
        if button {
            return inside;
        }
        if press.dragged {
            self.checked = self.x.value > TRAVEL / 2.;
            self.flash = 0.09;
        } else {
            self.checked = !self.checked;
            self.flash = 0.2;
        }
        false
    }

    fn advance(&mut self, dt: f32, button: bool, glass: bool, reduced: bool) -> bool {
        let target = if self.checked { TRAVEL } else { 0. };
        if reduced {
            if button || self.press.is_none() {
                self.x.set(target);
            }
            self.y.set(0.);
            self.bloom.set(0.);
            self.stretch_x.set(0.);
            self.stretch_y.set(0.);
            self.flash = 0.;
            self.previous = (self.x.value, 0.);
            return false;
        }
        let mut moving = false;
        if self.press.is_none() {
            moving |= self.x.step(target, dt, 520., 34., 0.9);
            moving |= self.y.step(0., dt, 520., 34., 0.9);
        }
        let active = glass && (self.press.is_some() || self.flash > 0.);
        self.flash = (self.flash - dt).max(0.);
        let speed = |delta: f32| (delta.abs() / dt.max(0.001) / 240.).min(1.);
        let sx = speed(self.x.value - self.previous.0);
        let sy = speed(self.y.value - self.previous.1);
        self.previous = (self.x.value, self.y.value);
        if !glass {
            self.bloom.set(0.);
            self.stretch_x.set(0.);
            self.stretch_y.set(0.);
            return moving;
        }
        moving |= self.bloom.step(f32::from(active), dt, 420., 22., 0.7);
        moving |= self
            .stretch_x
            .step(sx * if button { 0.08 } else { 0.2 }, dt, 600., 30., 1.);
        moving |= self.stretch_y.step(sy * 0.12, dt, 600., 30., 1.);
        moving || self.flash > 0. || (active && self.press.is_none())
    }
}

#[derive(Clone, Copy)]
struct Surface {
    dimensions: (f32, f32),
    gray: u8,
    stripes: bool,
}

impl Surface {
    fn sample(self, x: f32, y: f32) -> f32 {
        let (w, h) = self.dimensions;
        let (dx, dy) = normal(x - w * 0.5, y - h * 0.5, w, h);
        let coverage = (h * 0.5 + 0.5 - dx.hypot(dy)).clamp(0., 1.);
        let mut color = self.gray as f32;
        if self.stripes && (10. ..36.).contains(&x) && (x - 10.) % 6. < 2. {
            color = 80.;
        }
        255. + coverage * (color - 255.)
    }
}

// Vector from the nearest point on a capsule's centre segment.
fn normal(x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    let extent = (w - h) * 0.5;
    (x - x.clamp(-extent, extent), y)
}

#[derive(Clone, Copy)]
struct Lens {
    center: (f32, f32),
    width: f32,
    height: f32,
    mix: f32,
}

impl Lens {
    fn new(state: &Motion, button: bool) -> Self {
        let bloom = state.bloom.value.max(0.);
        let (w, h, center) = if button {
            (
                BUTTON.0 + 10. * bloom,
                BUTTON.1 + 10. * bloom,
                (BUTTON.0 / 2., BUTTON.1 / 2.),
            )
        } else {
            let scale = 1. + 0.45 * bloom;
            (25. * scale, 16. * scale, (14.5, 10.))
        };
        let sx = 1. + state.stretch_x.value;
        let sy = 1. + state.stretch_y.value;
        Self {
            center: (center.0 + state.x.value, center.1 + state.y.value),
            width: w * sx / sy.sqrt(),
            height: h * sy / sx.sqrt(),
            mix: bloom.min(1.),
        }
    }

    fn pixel(self, surface: Surface, x: f32, y: f32, scale: f32) -> Rgba<u8> {
        let (nx, ny) = normal(x, y, self.width, self.height);
        let radius = self.height * 0.5;
        let distance = nx.hypot(ny);
        let inset = radius - distance;
        let coverage = (inset * scale + 0.5).clamp(0., 1.);
        if coverage == 0. {
            return Rgba([0; 4]);
        }
        // Trace back towards the centre. A cubic displacement leaves the
        // middle sharp and magnifies the track boundary near either cap.
        let curvature = (distance / radius).min(1.);
        let bend = 0.29 * curvature * curvature * self.mix;
        let mut gray = surface.sample(self.center.0 + x - bend * nx, self.center.1 + y - bend * ny);
        // Highlights follow the stretched capsule, with a weaker lower rim.
        let light = ((-0.55 * nx - 0.84 * ny) / radius).clamp(-1., 1.);
        let rim = (1.4 - inset).clamp(0., 1.);
        let gleam = 0.04 + light.max(0.).powi(3) * 0.32 + rim * (0.57 + light * 0.25);
        gray *= 1. - 0.16 * curvature.powi(3);
        gray += (255. - gray) * gleam.min(1.);
        let c = gray as u8;
        // RenderImage uses straight BGRA. This test surface is monochrome.
        Rgba([c, c, c, (255. * self.mix * coverage) as u8])
    }

    fn paint(self, surface: Surface, bounds: Bounds<Pixels>, window: &mut Window) {
        let radius = px(surface.dimensions.1 / 2.);
        let gray = |v: u8| rgb(u32::from(v) * 0x010101);
        window.paint_quad(fill(bounds, gray(surface.gray)).corner_radii(radius));
        if surface.stripes {
            for x in (10..36).step_by(6) {
                let stripe = Bounds::new(
                    bounds.origin + point(px(x as f32), px(0.)),
                    size(px(2.), bounds.size.height),
                );
                window.paint_quad(fill(stripe, gray(80)));
            }
        }
        let thumb = Bounds::new(
            bounds.origin
                + point(
                    px(self.center.0 - self.width / 2.),
                    px(self.center.1 - self.height / 2.),
                ),
            size(px(self.width), px(self.height)),
        );
        let corners = px(self.height / 2.);
        let button = surface.dimensions == BUTTON;
        if button && self.mix == 0. {
            return;
        }
        window.paint_drop_shadows(
            thumb,
            corners.into(),
            &[
                BoxShadow::new(px(0.), px(0.75 + self.mix), rgb(0).opacity(0.2).into())
                    .blur_radius(px(1.25 + self.mix * 3.)),
            ],
        );
        if self.mix > 0. {
            let scale = window.scale_factor();
            let w = (self.width * scale).ceil() as u32;
            let h = (self.height * scale).ceil() as u32;
            let image = RgbaImage::from_fn(w, h, |i, j| {
                let x = ((i as f32 + 0.5) / w as f32 - 0.5) * self.width;
                let y = ((j as f32 + 0.5) / h as f32 - 0.5) * self.height;
                self.pixel(surface, x, y, scale)
            });
            let image = Arc::new(RenderImage::new([Frame::new(image)]));
            let result =
                window.paint_image(thumb, thumb, Default::default(), image.clone(), 0, false);
            // GPUI defers removal until this frame is no longer referenced.
            let _ = window.drop_image(image);
            if result.is_ok() {
                return self.paint_solid(button, thumb, 1. - self.mix, window);
            }
        }
        self.paint_solid(button, thumb, 1., window);
    }

    fn paint_solid(self, button: bool, thumb: Bounds<Pixels>, opacity: f32, window: &mut Window) {
        if !button && opacity > 0. {
            window.paint_quad(
                fill(thumb, rgb(0xffffff).opacity(opacity)).corner_radii(px(self.height / 2.)),
            );
        }
    }
}

/// Interactive Switch and Button samples used by the gallery.
pub struct GlassDemo {
    controls: Vec<Motion>,
    previous_frame: Option<Instant>,
    glass: bool,
    stripes: bool,
    reduced: bool,
    grid: bool,
    clicks: usize,
}

impl GlassDemo {
    /// Start with the default-size Switch and a wide Button.
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            controls: (0..=GRID_SIZE).map(|_| Motion::default()).collect(),
            previous_frame: None,
            glass: true,
            stripes: false,
            reduced: false,
            grid: false,
            clicks: 0,
        }
    }

    fn control(&self, index: usize, disabled: bool, cx: &Context<Self>) -> impl IntoElement {
        let button = index == BUTTON_ID;
        let state = &self.controls[index];
        let lens = Lens::new(state, button);
        let surface = Surface {
            dimensions: if button { BUTTON } else { TRACK },
            gray: if button {
                23
            } else {
                (229. - 206. * (state.x.value / TRAVEL).clamp(0., 1.)) as u8
            },
            stripes: self.stripes && !button,
        };
        let (w, h) = surface.dimensions;
        let control = div()
            .id(("glass", index))
            .flex_none()
            .w(px(w))
            .h(px(h))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| lens.paint(surface, bounds, window),
                )
                .absolute()
                .inset_0(),
            )
            .when(button, |el| {
                el.text_sm().text_color(rgb(0xfafafa)).child("Press me")
            });

        if disabled {
            return control.opacity(0.5).cursor_not_allowed();
        }
        control
            .tab_index(0)
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), rgb(0x999999).opacity(0.5).into())
                        .spread_radius(px(3.)),
                ])
            })
            .when_else(
                button,
                |el| el.role(Role::Button).aria_label("Press me"),
                |el| {
                    el.role(Role::Switch)
                        .aria_label(format!("Switch {}", index + 1))
                        .aria_toggled(state.checked.into())
                },
            )
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    this.controls[index].press(event.position);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if this.controls[index].release(button, true) {
                        this.clicks += 1;
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if this.controls[index].press.is_some() {
                        this.controls[index].release(button, false);
                        cx.notify();
                    }
                }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                // Pointer release above decides taps and drags exactly once.
                if matches!(event, ClickEvent::Mouse(_)) {
                    return;
                }
                let state = &mut this.controls[index];
                if button {
                    this.clicks += 1;
                } else {
                    state.checked = !state.checked;
                }
                state.flash = 0.22;
                cx.notify();
            }))
    }

    fn option(
        &self,
        label: &'static str,
        field: fn(&mut Self) -> &mut bool,
        enabled: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(label)
            .tab_index(0)
            .role(Role::Button)
            .aria_label(label)
            .aria_toggled(enabled.into())
            .rounded_full()
            .px_3()
            .py_1()
            .text_sm()
            .cursor_pointer()
            .bg(rgb(if enabled { 0x27272a } else { 0xf0f0f2 }))
            .text_color(rgb(if enabled { 0xffffff } else { 0x3f3f46 }))
            .focus_visible(|s| s.bg(rgb(0x475569)).text_color(rgb(0xffffff)))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                let value = field(this);
                *value = !*value;
                cx.notify();
            }))
    }
}

impl Render for GlassDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let dt = self.previous_frame.map_or(1. / 60., |last| {
            now.duration_since(last).as_secs_f32().min(0.1)
        });
        let reduced = self.reduced || cx.reduce_motion();
        let mut moving = false;
        for (index, control) in self.controls.iter_mut().enumerate() {
            if !window.is_window_active() {
                control.press = None;
            }
            moving |= control.advance(dt, index == BUTTON_ID, self.glass, reduced);
        }
        self.previous_frame = moving.then_some(now);
        if moving {
            window.request_animation_frame();
        }

        let drag = cx.listener(|this, event: &MouseMoveEvent, _, cx| {
            if let Some((index, state)) = this
                .controls
                .iter_mut()
                .enumerate()
                .find(|(_, state)| state.press.is_some())
            {
                if event.dragging() {
                    state.drag(event.position, index == BUTTON_ID);
                } else {
                    state.press = None;
                }
                cx.notify();
            }
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .tab_group()
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        // Capture movement anywhere in the window, including beyond
                        // the fixed control rect, without adding a second hitbox.
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if phase.capture() {
                                drag(event, window, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(self.option("Glass", |s| &mut s.glass, self.glass, cx))
                    .child(self.option("Stripes", |s| &mut s.stripes, self.stripes, cx))
                    .child(self.option("Reduce motion", |s| &mut s.reduced, self.reduced, cx))
                    .child(self.option("100 switches", |s| &mut s.grid, self.grid, cx)),
            )
            .when_else(
                self.grid,
                |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_4()
                            .max_w(px(610.))
                            .children((0..GRID_SIZE).map(|index| self.control(index, false, cx))),
                    )
                },
                |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_5()
                            .text_sm()
                            .child("Notifications")
                            .child(self.control(0, false, cx))
                            .child("Disabled")
                            .child(self.control(1, true, cx))
                            .child(self.control(BUTTON_ID, false, cx))
                            .child(format!("Clicks  {}", self.clicks)),
                    )
                },
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Point<Pixels> {
        point(px(x), px(0.))
    }

    #[test]
    fn switch_distinguishes_taps_drags_and_reversals() {
        let mut state = Motion::default();
        state.press(at(0.));
        state.drag(at(2.99), false);
        state.release(false, true);
        assert!(state.checked);
        assert!(!state.advance(1. / 60., false, true, true));
        assert_eq!(state.x.value, TRAVEL);
        assert_eq!(state.bloom.value, 0.);

        state.press(at(10.));
        state.drag(at(14.), false);
        assert!((TRAVEL..=TRAVEL + 1.).contains(&state.x.value));
        state.drag(at(10.), false);
        state.release(false, true);
        assert!(state.checked, "a drag back to its origin is not a tap");

        state.press(at(10.));
        state.drag(at(10. - TRAVEL / 2.), false);
        state.release(false, false);
        assert!(
            !state.checked,
            "a tie settles to off even outside the hitbox"
        );
    }

    #[test]
    fn only_button_releases_inside_count_once() {
        let mut state = Motion::default();
        state.press(at(0.));
        state.drag(at(120.), true);
        assert!((5. ..=6.).contains(&state.x.value));
        assert!(!state.release(true, false));
        state.press(at(0.));
        assert!(state.release(true, true));
        assert!(!state.release(true, true));
    }

    #[test]
    fn velocity_stretches_the_lens_then_frame_requests_stop() {
        let mut state = Motion::default();
        state.press(at(0.));
        state.drag(at(TRAVEL), false);
        assert!(state.advance(1. / 60., false, true, false));
        assert!(state.stretch_x.value > 0.);
        assert!(Lens::new(&state, false).width > 25.);
        state.release(false, true);
        for _ in 0..120 {
            if !state.advance(1. / 60., false, true, false) {
                assert_eq!(state.x.value, TRAVEL);
                assert_eq!(state.bloom.value, 0.);
                assert_eq!(state.stretch_x.value, 0.);
                return;
            }
        }
        panic!("the switch did not settle in two seconds");
    }

    #[test]
    fn capsule_refracts_a_stripe_and_clips_its_corners() {
        let surface = Surface {
            dimensions: TRACK,
            gray: 229,
            stripes: true,
        };
        let lens = Lens {
            center: (20., 10.),
            width: 36.,
            height: 24.,
            mix: 1.,
        };
        assert_eq!(lens.pixel(surface, 17., 10., 1.)[3], 0);
        assert!(lens.pixel(surface, 0., 0., 1.)[0] > 220);
        // x=36.5 lies outside the final stripe [34,36). At this point
        // the right cap bends the sample left by about two pixels.
        assert_eq!(surface.sample(36.5, 10.), 229.);
        assert!(lens.pixel(surface, 16.5, 0., 1.)[0] < 130);
    }
}
