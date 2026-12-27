use charlotte_gpui::{
    Card, OverlayStack, Switch, Theme, ToggleSize, labs::AmbientBackground, theme,
};
use gpui::{Context, FontWeight, SharedString, Window, div, prelude::*, px};
use std::time::Instant;

#[derive(Default)]
struct Intervals {
    last: Option<Instant>,
    samples: Vec<u128>,
    summary: Option<SharedString>,
}

impl Intervals {
    // Sample successive view renders without scheduling extra frames.
    fn observe(&mut self, paused: bool) -> SharedString {
        if paused {
            *self = Self::default();
            return "Motion reduced · no animation requests".into();
        }
        let now = Instant::now();
        if let Some(last) = self.last.replace(now) {
            let dt = now.duration_since(last);
            if dt.as_secs() > 0 {
                // The user may have left the tab between renders.
                self.samples.clear();
                self.summary = None;
            } else {
                self.samples.push(dt.as_micros());
                if self.samples.len() == 60 {
                    self.samples.sort_unstable();
                    let p95 = self.samples[56] as f64 / 1000.;
                    self.summary =
                        Some(format!("Frame interval · p95 {p95:.1} ms over 60 frames").into());
                    self.samples.clear();
                }
            }
        }
        self.summary
            .clone()
            .unwrap_or_else(|| "Sampling frame intervals…".into())
    }
}

pub struct Ambient {
    pub theme: Theme,
    debug: bool,
    contained: bool,
    overlay: bool,
    reduced: bool,
    fast: bool,
    intervals: Intervals,
}

impl Ambient {
    pub fn new(_: OverlayStack, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            theme: Theme::light(),
            debug: false,
            contained: false,
            overlay: true,
            reduced: false,
            fast: false,
            intervals: Intervals::default(),
        }
    }
}

impl Render for Ambient {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let paused = self.reduced || cx.reduce_motion();
        let stats = self.intervals.observe(paused);
        let controls = div().flex().flex_wrap().items_center().gap_4().children(
            [
                ("Contained", self.contained),
                ("Overlay", self.overlay),
                ("Debug", self.debug),
                ("Reduce motion", paused),
                ("4× speed", self.fast),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (label, checked))| {
                Switch::new(("ambient-option", index))
                    .theme(t)
                    .size(ToggleSize::Small)
                    .label(label)
                    .checked(checked)
                    .disabled(index == 3 && cx.reduce_motion())
                    .on_change(cx.processor(move |this, value, _, cx| {
                        match index {
                            0 => this.contained = value,
                            1 => this.overlay = value,
                            2 => this.debug = value,
                            3 => this.reduced = value,
                            _ => this.fast = value,
                        }
                        this.intervals = Intervals::default();
                        cx.notify();
                    }))
            }),
        );
        let title = if self.contained {
            "Constrained container"
        } else {
            "Content overlay"
        };
        let preview = div()
            .relative()
            .w_full()
            .h(px(416.))
            .flex()
            .items_center()
            .justify_center()
            .when(self.contained, |el| el.max_w(px(672.)).h(px(320.)))
            .child(
                AmbientBackground::new("ambient-preview")
                    .corner_radius(px(theme::RADIUS_XL))
                    .debug(self.debug)
                    .speed(if self.fast { 4. } else { 1. })
                    .reduced_motion(self.reduced),
            )
            .when(self.overlay, |el| {
                el.child(
                    div()
                        .rounded(px(theme::RADIUS_XL))
                        .border_1()
                        .border_color(t.border)
                        .bg(t.background.opacity(if t.is_dark { 0.88 } else { 0.6 }))
                        .shadow_lg()
                        .p_8()
                        .text_center()
                        .child(div().font_weight(FontWeight::MEDIUM).text_lg().child(title))
                        .child(
                            div()
                                .mt_1()
                                .text_sm()
                                .text_color(t.muted_foreground)
                                .child("The ambient background sits behind this card."),
                        ),
                )
            });
        Card::new()
            .mt_6()
            .theme(t)
            .child(
                Card::header("Ambient background")
                    .theme(t)
                    .description("Five light gradients drift independently in both themes."),
            )
            .child(Card::content().child(controls))
            .child(Card::content().flex().justify_center().child(preview))
            .child(
                Card::footer()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(stats),
            )
    }
}
