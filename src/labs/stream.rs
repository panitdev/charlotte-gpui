//! Streaming is presentation only. The app owns the source strings, queue and
//! cancellation. Rebuild with the same IDs as chunks arrive.
use crate::{Button, ButtonSize, ButtonVariant, TextState, Textarea, Theme, motion};
use gpui::{
    AnyElement, App, ElementId, Entity, HighlightStyle, ScrollHandle, SharedString, StyledText,
    Window, div, point, prelude::*, px, relative, rgb,
};
use std::{collections::VecDeque, ops::Range, rc::Rc, time::Instant};

/// Durations in milliseconds. Set `burst_threshold` to None to always trickle.
#[derive(Clone, Copy, Debug)]
pub struct StreamOptions {
    pub tick: u32,
    pub max_lag: u32,
    pub finish_lag: u32,
    pub min_rate: u32,
    pub burst_threshold: Option<u32>,
    pub fade: u32,
    pub stagger: u32,
    pub burst_fade: u32,
    pub burst_stagger: u32,
}

impl Default for StreamOptions {
    fn default() -> Self {
        Self {
            tick: 40,
            max_lag: 300,
            finish_lag: 100,
            min_rate: 40,
            burst_threshold: Some(300),
            fade: 260,
            stagger: 14,
            burst_fade: 220,
            burst_stagger: 40,
        }
    }
}

struct Fade {
    bytes: Range<usize>,
    start: f32,
    duration: f32,
}

struct Pacer {
    start: Instant,
    source: SharedString,
    shown: usize,
    arrivals: VecDeque<(f32, usize)>,
    last: f32,
    fades: Vec<Fade>,
}

impl Pacer {
    fn new(source: SharedString) -> Self {
        Self {
            start: Instant::now(),
            shown: source.len(),
            source,
            arrivals: VecDeque::new(),
            last: 0.,
            fades: Vec::new(),
        }
    }

    fn update(
        &mut self,
        source: SharedString,
        now: f32,
        streaming: bool,
        instant: bool,
        o: StreamOptions,
    ) {
        if instant || !source.starts_with(self.source.as_ref()) {
            self.shown = source.len();
            self.source = source;
            self.arrivals.clear();
            self.fades.clear();
            return;
        }
        if source.len() > self.source.len() {
            self.arrivals
                .push_back((now, source[self.source.len()..].chars().count()));
            if self.shown == self.source.len() {
                self.last = now;
            }
            self.source = source;
        }
        self.fades.retain(|f| f.start + f.duration > now);
        let tick = o.tick.max(8) as f32;
        let dt = now - self.last;
        if self.shown == self.source.len() || dt < tick {
            return;
        }
        self.last = now;
        while self
            .arrivals
            .front()
            .is_some_and(|(at, _)| *at < now - 1000.)
        {
            self.arrivals.pop_front();
        }
        let floor = o.min_rate.max(1) as f32 / 1000.;
        let incoming =
            self.arrivals.iter().map(|(_, n)| n).sum::<usize>() as f32 / now.min(1000.).max(tick);
        let rest = &self.source[self.shown..];
        let backlog = rest.chars().count() as f32;
        let burst = o
            .burst_threshold
            .is_some_and(|ms| backlog > incoming.max(floor) * ms as f32);
        let lag = if streaming { o.max_lag } else { o.finish_lag };
        let n = ((backlog / lag.max(16) as f32).max(floor) * dt)
            .round()
            .max(1.) as usize;
        let chunk = if burst {
            rest
        } else {
            &rest[..word_end(rest, n, streaming)]
        };
        let (pieces, duration, step) = if burst {
            (
                stream_pieces(chunk, true),
                o.burst_fade,
                o.burst_stagger as f32,
            )
        } else {
            let words = stream_pieces(chunk, false);
            let step = (o.stagger as f32).min(tick / words.len() as f32);
            (words, o.fade, step)
        };
        for (i, piece) in pieces.into_iter().enumerate() {
            let start = self.shown;
            self.shown += piece.len();
            if duration > 0 {
                self.fades.push(Fade {
                    bytes: start..self.shown,
                    start: now + step * i as f32,
                    duration: duration as f32,
                });
            }
        }
    }
}

// Keep trailing whitespace in the preceding span so spaces never consume
// their own stagger. A blank line may include spaces or carriage returns.
fn stream_pieces(text: &str, burst: bool) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut whitespace = false;
    let mut newlines = 0;
    let mut last_break = 0;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            whitespace = true;
            if c == '\n' {
                newlines += 1;
                last_break = i + 1;
            }
        } else {
            if whitespace && (!burst || newlines >= 2) {
                let end = if burst { last_break } else { i };
                pieces.push(&text[start..end]);
                start = end;
            }
            whitespace = false;
            newlines = 0;
        }
    }
    if start < text.len() {
        pieces.push(&text[start..]);
    }
    pieces
}

fn word_end(text: &str, n: usize, streaming: bool) -> usize {
    let Some((end, _)) = text.char_indices().nth(n) else {
        return text.len();
    };
    if let Some((i, c)) = text[end..]
        .char_indices()
        .take(24)
        .find(|(_, c)| c.is_whitespace())
    {
        return end + i + c.len_utf8();
    }
    if streaming
        && let Some((i, c)) = text[..end]
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
        && i > 0
    {
        return i + c.len_utf8();
    }
    end
}

type WordHighlights = Vec<(Range<usize>, HighlightStyle)>;

enum TextRenderer {
    Prefix(Box<dyn FnOnce(SharedString) -> AnyElement>),
    Fading(Box<dyn FnOnce(SharedString, WordHighlights) -> AnyElement>),
}

/// Shows history and edits immediately, pacing only appended text. Call
/// `streaming(false)` on completion to accelerate the last few words.
#[derive(IntoElement)]
pub struct StreamText {
    id: ElementId,
    text: SharedString,
    streaming: bool,
    instant: bool,
    options: StreamOptions,
    renderer: Option<TextRenderer>,
}

impl StreamText {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            streaming: true,
            instant: false,
            options: StreamOptions::default(),
            renderer: None,
        }
    }
    pub fn streaming(mut self, value: bool) -> Self {
        self.streaming = value;
        self
    }
    pub fn instant(mut self, value: bool) -> Self {
        self.instant = value;
        self
    }
    pub fn options(mut self, options: StreamOptions) -> Self {
        self.options = options;
        self
    }
    /// Render the paced prefix yourself, for example through a Markdown renderer.
    pub fn render_text<E: IntoElement>(
        mut self,
        render: impl FnOnce(SharedString) -> E + 'static,
    ) -> Self {
        self.renderer = Some(TextRenderer::Prefix(Box::new(move |s| {
            render(s).into_any_element()
        })));
        self
    }

    /// Render the paced prefix with live byte ranges for GPUI StyledText.
    /// A renderer that rewrites the text must remap these ranges itself.
    pub fn render_with_fades<E: IntoElement>(
        mut self,
        render: impl FnOnce(SharedString, Vec<(Range<usize>, HighlightStyle)>) -> E + 'static,
    ) -> Self {
        self.renderer = Some(TextRenderer::Fading(Box::new(move |s, ranges| {
            render(s, ranges).into_any_element()
        })));
        self
    }
}

impl RenderOnce for StreamText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id, cx, |_, _| Pacer::new(self.text.clone()));
        let instant = self.instant || cx.reduce_motion();
        state.update(cx, |p, _| {
            let now = p.start.elapsed().as_secs_f32() * 1000.;
            p.update(self.text, now, self.streaming, instant, self.options);
            if p.shown < p.source.len()
                || (!p.fades.is_empty() && !matches!(self.renderer, Some(TextRenderer::Prefix(_))))
            {
                window.request_animation_frame();
            }
            let shown = if p.shown == p.source.len() {
                p.source.clone()
            } else {
                SharedString::from(p.source[..p.shown].to_owned())
            };
            let highlights = p.fades.iter().map(|f| {
                (
                    f.bytes.clone(),
                    HighlightStyle {
                        fade_out: Some(
                            1. - motion::cubic_bezier(
                                (now - f.start) / f.duration,
                                [0.2, 0.6, 0.3, 1.],
                            ),
                        ),
                        ..Default::default()
                    },
                )
            });
            match self.renderer {
                Some(TextRenderer::Prefix(render)) => render(shown),
                Some(TextRenderer::Fading(render)) => render(shown, highlights.collect()),
                None => StyledText::new(shown)
                    .with_highlights(highlights)
                    .into_any_element(),
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentStepState {
    Pending,
    Running,
    Success,
    Error,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum AgentThinkingMode {
    #[default]
    Collapsed,
    Peek,
    Expanded,
}

impl AgentThinkingMode {
    fn toggle(self) -> Self {
        if self == Self::Expanded {
            Self::Collapsed
        } else {
            Self::Expanded
        }
    }
}

type ModeChange = Box<dyn Fn(AgentThinkingMode, &mut Window, &mut App)>;

/// A tool or thinking disclosure. Use a custom body for arguments and results,
/// or pass a StreamText to pace reasoning. Peek follows the last six lines.
#[derive(IntoElement)]
pub struct AgentStep {
    title: SharedString,
    body: AnyElement,
    theme: Theme,
    mode: Option<AgentThinkingMode>,
    change: Option<ModeChange>,
    lines: usize,
    header_height: f32,
}

impl AgentStep {
    pub fn new(title: impl Into<SharedString>, body: impl IntoElement) -> Self {
        Self {
            title: title.into(),
            body: body.into_any_element(),
            theme: Theme::default(),
            mode: None,
            change: None,
            lines: 6,
            header_height: 0.,
        }
    }
    pub fn mode(mut self, mode: AgentThinkingMode) -> Self {
        self.mode = Some(mode);
        self
    }
    pub fn peek_lines(mut self, lines: usize) -> Self {
        self.lines = lines.max(1);
        self
    }
    pub fn on_mode_change(
        mut self,
        change: impl Fn(AgentThinkingMode, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Box::new(change));
        self
    }
}

const SETTLE: f32 = 0.3;
const HALF_END: f32 = 0.45;

fn phase(value: f32, start: f32, end: f32) -> f32 {
    ((value - start) / (end - start)).clamp(0., 1.)
}

fn draw_ease(time: f32) -> f32 {
    motion::cubic_bezier(time, [0.4, 0., 0.2, 1.])
}

#[derive(Default, Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    start: f32,
    end: f32,
}

impl Tween {
    fn fixed(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            ..Default::default()
        }
    }

    fn at(self, now: f32) -> f32 {
        if now >= self.end {
            return self.to;
        }
        self.from + (self.to - self.from) * draw_ease(phase(now, self.start, self.end))
    }

    fn aim(&mut self, now: f32, target: f32, duration: f32, instant: bool) {
        if instant {
            *self = Self::fixed(target);
        } else if self.to != target {
            *self = Self {
                from: self.at(now),
                to: target,
                start: now,
                end: now + duration,
            };
        }
    }
}

struct Fold {
    own: AgentThinkingMode,
    mode: AgentThinkingMode,
    full: f32,
    height: Tween,
    chevron: Tween,
    mask: Tween,
    until: f32,
    start: Instant,
}

impl Fold {
    fn new(mode: AgentThinkingMode) -> Self {
        Self {
            own: mode,
            mode,
            full: 0.,
            height: Tween::default(),
            mask: Tween::default(),
            chevron: Tween::fixed(f32::from(mode != AgentThinkingMode::Collapsed)),
            until: 0.,
            start: Instant::now(),
        }
    }

    fn update(&mut self, now: f32, mode: AgentThinkingMode, cap: f32, reduced: bool) {
        if mode != self.mode {
            self.mode = mode;
            self.until = now + SETTLE;
        }
        if reduced {
            self.until = now;
        }
        let height = match mode {
            AgentThinkingMode::Collapsed => 0.,
            AgentThinkingMode::Peek => self.full.min(cap),
            AgentThinkingMode::Expanded => self.full,
        };
        let fade = mode == AgentThinkingMode::Peek && self.full > cap + 1.;
        // Retarget a wrap during a fold within the original 300 ms budget.
        let left = self.until - now;
        self.height.aim(now, height, left, left <= 0.);
        self.mask.aim(now, f32::from(fade), left, left <= 0.);
        self.chevron.aim(
            now,
            f32::from(mode != AgentThinkingMode::Collapsed),
            SETTLE,
            reduced,
        );
    }
}

fn disclosure_arrow(progress: f32, color: gpui::Hsla) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let (sin, cos) = (progress * std::f32::consts::FRAC_PI_2).sin_cos();
            let at = |x: f32, y: f32| {
                bounds.center() + point(px(x * cos - y * sin), px(y * cos + x * sin))
            };
            let mut path = gpui::PathBuilder::stroke(px(1.6));
            path.move_to(at(-2., -4.));
            path.line_to(at(2., 0.));
            path.line_to(at(-2., 4.));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(14.))
}

impl RenderOnce for AgentStep {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state("mode", cx, |_, _| Fold::new(self.mode.unwrap_or_default()));
        let mode = self.mode.unwrap_or(state.read(cx).own);
        let expanded = mode != AgentThinkingMode::Collapsed;
        let cap = 22. * self.lines as f32 + 4.;
        let reduced = cx.reduce_motion();
        let (height, angle, fade, moving) = state.update(cx, |s, _| {
            let now = s.start.elapsed().as_secs_f32();
            s.update(now, mode, cap, reduced);
            (
                s.height.at(now),
                s.chevron.at(now),
                s.mask.at(now),
                now < s.until,
            )
        });
        if moving {
            window.request_animation_frame();
        }
        let measure = state.clone();
        let toggle = Button::new("disclosure")
            .theme(self.theme)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Xs)
            .icon(disclosure_arrow(angle, self.theme.muted_foreground))
            .label(self.title)
            .on_click(move |_, window, cx| {
                let next = mode.toggle();
                if self.mode.is_none() {
                    state.update(cx, |fold, cx| {
                        fold.own = next;
                        cx.notify();
                    });
                }
                if let Some(change) = &self.change {
                    change(next, window, cx);
                }
            });
        div()
            .flex()
            .flex_col()
            .items_start()
            .w_full()
            .child(
                div()
                    .id("header")
                    .aria_expanded(expanded)
                    .flex()
                    .items_center()
                    .min_h(px(self.header_height))
                    .child(toggle),
            )
            .when(expanded || moving, |el| {
                let clip = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .when(moving, |d| d.h(px(height)))
                    .when(!moving && mode == AgentThinkingMode::Peek, |d| {
                        d.max_h(px(cap))
                    })
                    .on_children_prepainted(move |bounds, window, cx| {
                        let full = f32::from(bounds[0].size.height);
                        if full != measure.read(cx).full {
                            measure.update(cx, |fold, _| fold.full = full);
                            window.request_animation_frame();
                        }
                    })
                    .id("clip")
                    .when(mode == AgentThinkingMode::Peek, |d| {
                        let handle = ScrollHandle::new();
                        handle.scroll_to_bottom();
                        d.track_scroll(&handle)
                    })
                    .child(
                        div()
                            .w_full()
                            .flex_none()
                            .pl(px(22.))
                            .pt_1()
                            .line_height(px(22.))
                            .text_color(self.theme.muted_foreground)
                            .child(self.body),
                    );
                el.child(
                    div()
                        .relative()
                        .w_full()
                        .overflow_hidden()
                        .child(clip)
                        .when(fade > 0., |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .w_full()
                                    .h(px(40. * fade))
                                    .bg(gpui::linear_gradient(
                                        180.,
                                        gpui::linear_color_stop(
                                            self.theme.background.opacity(fade),
                                            0.,
                                        ),
                                        gpui::linear_color_stop(
                                            self.theme.background.opacity(0.),
                                            1.,
                                        ),
                                    )),
                            )
                        }),
                )
            })
    }
}

#[derive(Default)]
struct DrawChain {
    from: f32,
    total: f32,
    start: f32,
    end: f32,
    linear: bool,
}

impl DrawChain {
    fn tip(&self, now: f32) -> f32 {
        if now >= self.end {
            return self.total;
        }
        let t = phase(now, self.start, self.end);
        self.from + (self.total - self.from) * if self.linear { t } else { draw_ease(t) }
    }

    // Absorb arrivals at the moving tip. Do not ease from rest a second time.
    fn append(&mut self, now: f32, duration: f32, pushed: bool) -> f32 {
        let live = now < self.end;
        let tip = self.tip(now);
        let speed = ((self.total + duration - tip) / 1.2).max(1.);
        let start = if live {
            self.start.max(now)
        } else if pushed {
            now + SETTLE
        } else {
            now
        };
        let at = if pushed {
            self.total.max(tip + (now + SETTLE - start) * speed)
        } else {
            self.total
        };
        let total = at + duration;
        *self = Self {
            from: tip,
            total,
            start,
            end: start + (total - tip) / speed,
            linear: live,
        };
        at
    }
}

struct RowMotion {
    start: f32,
    duration: f32,
    close: Tween,
    padding: Tween,
    push: Tween,
    height: Rc<std::cell::Cell<Option<Tween>>>,
    status: Option<AgentStepState>,
    previous: Option<AgentStepState>,
    changed: f32,
}

impl RowMotion {
    fn progress(&self, tip: f32) -> f32 {
        phase(tip, self.start, self.start + self.duration)
    }

    fn resolve(&mut self, status: Option<AgentStepState>, now: f32, progress: f32, instant: bool) {
        if status != self.status {
            self.previous = self.status;
            self.status = status;
            self.changed = now;
        }
        if instant {
            self.previous = None;
        }
        let terminal = matches!(
            status,
            Some(AgentStepState::Error | AgentStepState::Success)
        );
        self.close.aim(
            now,
            f32::from(terminal && progress >= HALF_END),
            0.5,
            instant,
        );
    }
}

struct Timeline {
    start: Instant,
    chain: DrawChain,
    rows: std::collections::HashMap<ElementId, RowMotion>,
    initial: bool,
}

type RunRow = (ElementId, Option<AgentStepState>, AnyElement);

impl Timeline {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            chain: DrawChain::default(),
            rows: Default::default(),
            initial: true,
        }
    }

    fn update(&mut self, rows: &[RunRow], now: f32, reveal: bool, reduced: bool) -> bool {
        let pushed = !self.rows.is_empty();
        let instant = reduced || (self.initial && !reveal);
        self.initial = false;
        let duration = |status: Option<AgentStepState>| if status.is_some() { 0.9 } else { 0.55 };
        let added = rows
            .iter()
            .filter(|(id, _, _)| !self.rows.contains_key(id))
            .map(|(_, status, _)| duration(*status))
            .sum::<f32>();
        let mut at = if added > 0. {
            self.chain.append(now, added, pushed)
        } else {
            self.chain.total
        };
        if instant || rows.is_empty() {
            self.chain.end = now;
        }
        let tip = self.chain.tip(now);
        let mut moving = now < self.chain.end;
        let mut old = std::mem::take(&mut self.rows);
        for (i, (id, status, _)) in rows.iter().enumerate() {
            let padding = if i + 1 < rows.len() { 24. } else { 0. };
            let mut row = old.remove(id).unwrap_or_else(|| {
                let start = at;
                let duration = duration(*status);
                at += duration;
                RowMotion {
                    start,
                    duration,
                    close: Tween::default(),
                    padding: Tween::fixed(padding),
                    push: Tween::fixed(f32::from(!pushed)),
                    height: Default::default(),
                    status: *status,
                    previous: None,
                    changed: 0.,
                }
            });
            row.padding.aim(now, padding, SETTLE, instant);
            row.push.aim(now, 1., SETTLE, instant);
            row.resolve(*status, now, row.progress(tip), instant);
            moving |= now < row.close.end.max(row.padding.end).max(row.push.end)
                || (row.previous.is_some() && now - row.changed < 0.4);
            self.rows.insert(id.clone(), row);
        }
        moving
    }
}

impl AgentStepState {
    fn stroke(self, t: Theme) -> gpui::Hsla {
        match self {
            Self::Pending => t.border,
            Self::Running | Self::Success => t.primary,
            Self::Error => t.destructive,
        }
    }
}

fn rail(row: &RowMotion, t: Theme, size: f32, progress: f32, now: f32) -> gpui::Div {
    let close = row.close.at(now);
    let status = row.status;
    let width = 2.;
    let (offset, trail) = if status.is_some() {
        (size - width, phase(progress, HALF_END, 1.))
    } else {
        (0., progress)
    };
    let mut gutter = div().relative().w(px(size)).flex_none().child(
        div()
            .absolute()
            .top(px(offset))
            .bottom_0()
            .left(px((size - width) * 0.5))
            .w(px(width))
            .child(div().h(relative(trail)).w_full().bg(t.border)),
    );
    if let Some(status) = status {
        let label = match status {
            AgentStepState::Pending => "Pending",
            AgentStepState::Running => "Running",
            AgentStepState::Success => "Success",
            AgentStepState::Error => "Error",
        };
        let elapsed = now - row.changed;
        let stroke = status.stroke(t);
        let color = row.previous.map_or(stroke, |old| {
            old.stroke(t)
                .blend(stroke.opacity(draw_ease(elapsed / SETTLE)))
        });
        let ring = phase(progress, 0.05, HALF_END) + close;
        let node = gpui::canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let center = bounds.center();
                let radius = size / 2. - width;
                let at = |angle: f32| {
                    center + point(px(radius * angle.sin()), px(-radius * angle.cos()))
                };
                let mut lead = gpui::PathBuilder::stroke(px(width));
                lead.move_to(center - point(px(0.), px(size / 2.)));
                lead.line_to(
                    center - point(px(0.), px(size / 2. - width * phase(progress, 0., 0.05))),
                );
                if let Ok(path) = lead.build() {
                    window.paint_path(path, t.border);
                }
                if ring > 0. {
                    let mut path = gpui::PathBuilder::stroke(px(width));
                    path.move_to(at(0.));
                    for half in 0..2 {
                        let sweep = (ring - half as f32).clamp(0., 1.);
                        if sweep > 0. {
                            path.arc_to(
                                point(px(radius), px(radius)),
                                px(0.),
                                false,
                                true,
                                at((half as f32 + sweep) * std::f32::consts::PI),
                            );
                        }
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                }
            },
        )
        .size(px(size));
        let enter = if row.previous.is_some() {
            motion::ease((elapsed - 0.2) / 0.2)
        } else {
            1.
        };
        let (glyph, opacity) = match row.previous {
            Some(old) if elapsed < 0.2 => (old, 1. - motion::ease(elapsed / 0.2)),
            _ => (
                status,
                enter
                    * if status == AgentStepState::Pending {
                        phase(progress, HALF_END, 0.6)
                    } else {
                        phase(close, 0.55, 1.)
                    },
            ),
        };
        let scale = size * (0.4 + opacity * 0.6);
        gutter = gutter.child(
            div()
                .absolute()
                .top_0()
                .id("status")
                .aria_label(label)
                .child(node)
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(opacity)
                        .text_color(glyph.stroke(t))
                        .text_size(px(scale * 0.38))
                        .when(glyph == AgentStepState::Pending, |d| {
                            d.child(
                                div()
                                    .rounded_full()
                                    .size(px(scale * 0.15))
                                    .bg(t.muted_foreground.opacity(0.45)),
                            )
                        })
                        .when(glyph == AgentStepState::Success, |d| d.child("✓"))
                        .when(glyph == AgentStepState::Error, |d| d.child("×")),
                ),
        );
    }
    gutter
}

/// A timeline. Each row gets its own ID scope so inserts and tool resolutions
/// preserve independent folds and ongoing text reveals.
#[derive(IntoElement)]
pub struct AgentRun {
    id: ElementId,
    theme: Theme,
    rows: Vec<RunRow>,
    node_size: f32,
    reveal: bool,
    last_is_prose: bool,
    tail: Option<AnyElement>,
}

impl AgentRun {
    pub fn new(id: impl Into<ElementId>, theme: Theme) -> Self {
        Self {
            id: id.into(),
            theme,
            rows: Vec::new(),
            node_size: 64.,
            reveal: true,
            last_is_prose: false,
            tail: None,
        }
    }
    /// Skip the opening stroke when restoring an existing transcript.
    pub fn reveal_on_mount(mut self, reveal: bool) -> Self {
        self.reveal = reveal;
        self
    }

    pub fn node_size(mut self, size: f32) -> Self {
        self.node_size = size.max(12.);
        self
    }

    pub fn message(mut self, id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        self.last_is_prose = true;
        self.rows
            .push((id.into(), None, content.into_any_element()));
        self
    }
    pub fn thinking(mut self, id: impl Into<ElementId>, mut step: AgentStep) -> Self {
        step.theme = self.theme;
        self.last_is_prose = false;
        self.rows.push((id.into(), None, step.into_any_element()));
        self
    }
    pub fn tool(
        mut self,
        id: impl Into<ElementId>,
        status: AgentStepState,
        mut step: AgentStep,
    ) -> Self {
        step.theme = self.theme;
        step.header_height = self.node_size;
        self.last_is_prose = false;
        self.rows
            .push((id.into(), Some(status), step.into_any_element()));
        self
    }
    pub fn tail(mut self, content: impl IntoElement) -> Self {
        self.tail = Some(content.into_any_element());
        self
    }
}

impl RenderOnce for AgentRun {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Timeline::new());
        let reduced = cx.reduce_motion();
        let now = state.read(cx).start.elapsed().as_secs_f32();
        if state.update(cx, |s, _| s.update(&self.rows, now, self.reveal, reduced)) {
            window.request_animation_frame();
        }
        let t = self.theme;
        let timeline = state.read(cx);
        let tip = timeline.chain.tip(now);
        let count = self.rows.len();
        div()
            .id(self.id)
            .w_full()
            .text_sm()
            .line_height(px(22.))
            .text_color(t.foreground)
            .children(
                self.rows
                    .into_iter()
                    .enumerate()
                    .map(|(i, (id, status, content))| {
                        let row = &timeline.rows[&id];
                        let progress = row.progress(tip);
                        let opacity = if status.is_some() {
                            phase(progress, HALF_END, 0.9)
                        } else {
                            phase(progress, 0.1, 0.8)
                        };
                        let height = row.height.clone();
                        let push = row.push.at(now);
                        // Only a last prose row can trail a wrap. Folds and intermediate
                        // rows must stay attached to the next node on every frame.
                        let lag = !reduced && self.last_is_prose && i + 1 == count && push == 1.;
                        let measured = height.get();
                        let extent = measured.map(|h| h.at(now) * push);
                        if lag && measured.is_some_and(|h| now < h.end) {
                            window.request_animation_frame();
                        }
                        let gutter = rail(row, t, self.node_size, progress, now)
                            .absolute()
                            .top_0()
                            .left_0()
                            .bottom_0();
                        let body = div()
                            .w_full()
                            .flex_none()
                            .relative()
                            .opacity(opacity)
                            .pl(px(self.node_size + 16.))
                            .top(px(6. * (1. - opacity)))
                            .pb(px(row.padding.at(now)))
                            .child(content);
                        // The text keeps its intrinsic height. Move the end of the rail
                        // and the tail together, without holding back the wrapped line.
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .when(push < 1., |d| {
                                d.h(px(extent.unwrap_or(0.))).overflow_hidden()
                            })
                            .when_some(extent.filter(|_| lag), |d, h| d.h(px(h)))
                            .on_children_prepainted(move |bounds, window, _| {
                                let full = f32::from(bounds[1].size.height);
                                let mut track = measured.unwrap_or_else(|| Tween::fixed(full));
                                if lag && track.to != full {
                                    window.request_animation_frame();
                                }
                                track.aim(now, full, SETTLE, !lag);
                                height.set(Some(track));
                            })
                            .id(id)
                            .child(gutter)
                            .child(body)
                    }),
            )
            .children(self.tail)
    }
}

#[cfg(test)]
mod run_motion_tests {
    use super::*;

    fn row(id: &'static str, status: Option<AgentStepState>) -> RunRow {
        (id.into(), status, div().into_any_element())
    }

    #[test]
    fn stroke_crosses_rows_in_order_and_absorbs_new_arrivals() {
        let mut chain = DrawChain::default();
        let mut end = chain.append(0., 0.55, false) + 0.55;
        let before = chain.tip(0.25);
        assert!(before > 0. && before < end);
        let next = chain.append(0.25, 9., true);
        assert_eq!(chain.tip(0.25), before);
        assert!(chain.tip(0.54) < next);
        assert!(next >= end);
        end = next + 9.;
        assert_eq!(chain.tip(1.76), end);
    }

    #[test]
    fn restored_history_settles_and_resolution_waits_for_half_ring() {
        let mut timeline = Timeline::new();
        let mut rows = vec![row("old", None)];
        assert!(!timeline.update(&rows, 0., false, false));
        rows.push(row("tool", Some(AgentStepState::Success)));
        assert!(timeline.update(&rows, 1., false, false));
        let id = ElementId::from("tool");
        assert_eq!(timeline.rows[&id].close.to, 0.);
        timeline.update(&rows, 2., false, false);
        assert_eq!(timeline.rows[&id].close.to, 1.);
        assert!(!timeline.update(&rows, 2.1, false, true));
        assert_eq!(timeline.rows[&id].close.at(2.1), 1.);
        assert!(!timeline.update(&rows, 2.2, false, false));
    }

    #[test]
    fn fold_retargets_wrap_without_restarting_and_reduced_motion_snaps() {
        let mut fold = Fold::new(AgentThinkingMode::Collapsed);
        fold.full = 132.;
        fold.update(0., AgentThinkingMode::Expanded, 44., false);
        let mid = fold.height.at(0.15);
        assert!(mid > 0. && mid < fold.full);
        fold.full += 22.;
        fold.update(0.15, AgentThinkingMode::Expanded, 44., false);
        assert_eq!(fold.height.at(0.15), mid);
        assert_eq!(fold.height.at(SETTLE), fold.full);
        fold.update(0.18, AgentThinkingMode::Peek, 44., true);
        assert_eq!(fold.height.at(0.18), 44.);
        assert_eq!(fold.mask.at(0.18), 1.);
    }

    #[test]
    fn whitespace_stays_with_its_word_or_paragraph() {
        assert_eq!(stream_pieces("a  b\n c", false), ["a  ", "b\n ", "c"]);
        assert_eq!(stream_pieces("a\n \n\n두", true), ["a\n \n\n", "두"]);
    }
}

#[derive(Default)]
struct Follow {
    scroll: ScrollHandle,
    rows: Vec<(ElementId, bool)>,
    last_read: Option<ElementId>,
    jump: bool,
    initialized: bool,
    returning: Option<(Instant, f32)>,
    composer: Option<ChatBounds>,
    pending: Option<(SharedString, ChatBounds)>,
    flight: Option<Flight>,
}

type ChatBounds = gpui::Bounds<gpui::Pixels>;

const LANDING: f32 = 350.;
fn lift(ms: f32) -> f32 {
    motion::cubic_bezier(ms / LANDING, [0.2, 0.78, 0.24, 1.])
}

#[derive(Clone)]
struct Flight {
    id: ElementId,
    start: Instant,
    from: ChatBounds,
    destination: Rc<std::cell::Cell<Option<ChatBounds>>>,
}

fn prompt(text: SharedString, queued: bool) -> gpui::Div {
    div()
        .rounded(px(24.))
        .px_4()
        .py_3()
        .bg(gpui::Hsla::from(rgb(0x4098ef)).opacity(0.32))
        .when(queued, |el| el.opacity(0.55))
        .child(text)
}

impl Flight {
    // Keep the real bubble in layout while its copy travels above the scroll clip.
    fn overlay(&self, viewport: ChatBounds, text: SharedString, queued: bool) -> Option<gpui::Div> {
        let to = self.destination.get()?;
        let run = f32::from(to.left() - self.from.left());
        let rise = f32::from(self.from.top() - to.top());
        let bend = ((run / rise.max(1.) - 1.) / 3.).clamp(0., 1.);
        let progress = lift(self.start.elapsed().as_secs_f32() * 1000.);
        let x = self.from.left() - viewport.left() + px(run * progress);
        let y = self.from.top() - viewport.top() - px(rise * progress.powf(1. + 2.5 * bend));
        Some(
            prompt(text, queued)
                .absolute()
                .left(x)
                .top(y)
                .w(to.size.width),
        )
    }
}

enum ChatBody {
    Prompt(SharedString, bool),
    Custom(AnyElement),
    Reply(Option<SharedString>, bool),
}

// Only new rows after the previous tail enter. Rebuilding, replacing or
// prepending history must never restart an entry or delay an existing answer.
fn fresh_start(initialized: bool, old: &[(ElementId, bool)], next: &[(ElementId, bool)]) -> usize {
    match old.last() {
        Some((tail, _)) => next
            .iter()
            .position(|(id, _)| id == tail)
            .map_or(next.len(), |i| i + 1),
        None if initialized => 0,
        None => next.len(),
    }
}

#[derive(IntoElement)]
struct ChatTurn {
    start: Option<Instant>,
    body: ChatBody,
    theme: Theme,
}

struct TurnMotion {
    start: Option<Instant>,
    height: f32,
    typing: Option<(f32, f32)>,
    pending_since: Option<Instant>,
}

impl TurnMotion {
    fn reply(
        &mut self,
        t: Theme,
        text: Option<SharedString>,
        streaming: bool,
        ms: f32,
        reduced: bool,
        window: &mut Window,
    ) -> AnyElement {
        let fresh = self.start.is_some();

        let typing = text
            .as_ref()
            .filter(|_| fresh)
            .and_then(|text| self.typing_elapsed(ms, text));
        let pending = text.is_none() || typing.is_some();
        if pending && !reduced {
            window.request_animation_frame();
        }

        let mut bubble = div().max_w(relative(0.86)).rounded(px(24.)).px_4().py_3();
        if pending {
            let indicator = if let Some(time) = typing.filter(|time| *time >= 0.) {
                bubble = bubble.bg(t.muted);
                let spread = motion::ease((time - 95.) / 220.);
                div()
                    .id("responding")
                    .aria_label("Responding")
                    .relative()
                    .w(px(30.))
                    .h(px(21.))
                    .children((0..3).map(|i| {
                        let cycle = (time - 320. - i as f32 * 80.).max(0.) / 640.;
                        let pulse = (cycle * std::f32::consts::PI).sin().powi(2);
                        div()
                            .absolute()
                            .size(px(6.))
                            .rounded_full()
                            .bg(t.muted_foreground)
                            .left(px(3. + spread * (i as f32 * 12. - 3.)))
                            .top(px(7.5 - pulse * 3.))
                            .opacity(0.45 + pulse * 0.55)
                    }))
                    .into_any_element()
            } else {
                let seed = if fresh {
                    motion::ease((ms - 65.) / 280.)
                } else {
                    1.
                };
                let label = if fresh {
                    motion::ease((ms - 310.) / 220.)
                } else {
                    1.
                };
                let age = if reduced {
                    0.
                } else if fresh {
                    (ms - 550.).max(0.)
                } else {
                    self.pending_since
                        .get_or_insert_with(Instant::now)
                        .elapsed()
                        .as_secs_f32()
                        * 1000.
                };
                let pulse = (age * std::f32::consts::PI / 800.).cos();
                bubble = bubble.border_1().border_color(t.border);
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(t.muted_foreground)
                    .child(
                        div().w(px(10.)).flex().justify_center().child(
                            div()
                                .size(px(9. * seed))
                                .rounded_full()
                                .bg(rgb(0xd97853))
                                .opacity(seed * (0.81 + pulse * 0.19)),
                        ),
                    )
                    .child(
                        div()
                            .relative()
                            .top(px(4. * (1. - label)))
                            .opacity(label)
                            .child("Thinking"),
                    )
                    .into_any_element()
            };
            bubble = bubble.child(indicator);
        } else {
            bubble = bubble.bg(t.muted);
        }
        let answer = StreamText::new(
            "answer",
            if pending {
                SharedString::default()
            } else {
                text.unwrap_or_default()
            },
        )
        .streaming(streaming)
        .options(StreamOptions {
            max_lag: 430,
            finish_lag: 340,
            fade: 320,
            ..Default::default()
        });
        div().flex().child(bubble.child(answer)).into_any_element()
    }

    // Sample the first chunk only. Streaming updates must not push back the deadline.
    fn typing_elapsed(&mut self, ms: f32, text: &str) -> Option<f32> {
        let (at, duration) = *self.typing.get_or_insert_with(|| {
            (
                ms.max(560.),
                (900. + 3. * text.encode_utf16().take(217).count() as f32).min(1550.),
            )
        });
        (ms < at + duration).then_some(ms - at)
    }
}

impl RenderOnce for ChatTurn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state("entry", cx, |_, _| TurnMotion {
            start: self.start,
            height: 0.,
            typing: None,
            pending_since: None,
        });
        let reduced = cx.reduce_motion();
        let (progress, height, body) = state.update(cx, |s, _| {
            if reduced {
                s.start = None;
            }
            let fresh = s.start.is_some();
            let ms = s
                .start
                .map_or(0., |start| start.elapsed().as_secs_f32() * 1000.);
            let progress = if fresh { lift(ms) } else { 1. };
            let body = match self.body {
                ChatBody::Custom(content) => content,
                ChatBody::Reply(text, streaming) => {
                    s.reply(self.theme, text, streaming, ms, reduced, window)
                }
                ChatBody::Prompt(..) => unreachable!(),
            };
            (progress, s.height, body)
        });
        let row = div().flex().flex_col().w_full();
        let content = div().flex_none().w_full().py_2().child(body);
        if progress < 1. {
            window.request_animation_frame();
            row.h(px(height * progress))
                .overflow_hidden()
                .justify_end()
                .on_children_prepainted(move |bounds, _, cx| {
                    state.update(cx, |s, _| s.height = bounds[0].size.height.into());
                })
                .child(content)
        } else {
            row.child(content)
        }
    }
}

fn following(remaining: f32) -> bool {
    remaining < 48.
}

fn unread(rows: &[(ElementId, bool)], last: &ElementId) -> usize {
    rows.iter()
        .rev()
        .take_while(|(id, _)| id != last)
        .filter(|(_, reply)| *reply)
        .count()
}

fn anchor_offset(top: f32, height: f32, fraction: f32, max: f32) -> f32 {
    -(top + height * fraction).clamp(0., max)
}

type SendMessage = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
struct Composer {
    draft: Entity<TextState>,
    send: SendMessage,
    stop: Option<Button>,
    sending: bool,
}

/// A bounded, bottom-following chat log. IDs must be unique across prompts and
/// turns. A turn can be any element, including an AgentRun or approval buttons.
/// Observe the composer TextState in the owner to refresh its disabled state.
#[derive(IntoElement)]
pub struct AgentChat {
    id: ElementId,
    theme: Theme,
    rows: Vec<(ElementId, bool)>,
    children: Vec<ChatBody>,
    composer: Option<Composer>,
    height: f32,
}

impl AgentChat {
    pub fn new(id: impl Into<ElementId>, theme: Theme) -> Self {
        Self {
            id: id.into(),
            theme,
            rows: vec![],
            children: vec![],
            composer: None,
            height: 480.,
        }
    }
    pub fn height(mut self, px: f32) -> Self {
        self.height = px;
        self
    }
    fn row(mut self, id: ElementId, body: ChatBody) -> Self {
        self.rows.push((id, !matches!(body, ChatBody::Prompt(..))));
        self.children.push(body);
        self
    }
    pub fn user(
        self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        queued: bool,
    ) -> Self {
        self.row(id.into(), ChatBody::Prompt(text.into(), queued))
    }
    pub fn turn(self, id: impl Into<ElementId>, body: impl IntoElement) -> Self {
        self.row(id.into(), ChatBody::Custom(body.into_any_element()))
    }
    /// Pass None while waiting for the first token. Leave the ID unchanged.
    pub fn reply(
        self,
        id: impl Into<ElementId>,
        text: Option<SharedString>,
        streaming: bool,
    ) -> Self {
        self.row(id.into(), ChatBody::Reply(text, streaming))
    }
    /// Enter sends, Shift+Enter inserts a newline. The callback owns submission
    /// and can restore the cleared draft if the request fails.
    pub fn composer(
        mut self,
        draft: &Entity<TextState>,
        send: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.composer = Some(Composer {
            draft: draft.clone(),
            send: Rc::new(send),
            stop: None,
            sending: false,
        });
        self
    }
    /// Call after composer. Stopping and enqueueing remain independent.
    pub fn on_stop(mut self, stop: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        if let Some(c) = &mut self.composer {
            c.stop = Some(
                Button::new("stop")
                    .label("Stop")
                    .size(ButtonSize::Sm)
                    .theme(self.theme)
                    .variant(ButtonVariant::Outline)
                    .on_click(move |_, w, cx| stop(w, cx)),
            );
        }
        self
    }
    pub fn sending(mut self, sending: bool) -> Self {
        if let Some(c) = &mut self.composer {
            c.sending = sending;
        }
        self
    }
}

impl RenderOnce for AgentChat {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Follow::default());
        let reduced = cx.reduce_motion();
        let now = Instant::now();
        let (scroll, anchor, count, fresh, flight, returning) = state.update(cx, |s, _| {
            let scroll = s.scroll.clone();
            let distance = f32::from(scroll.max_offset().y + scroll.offset().y);
            let (ix, dy) = scroll.logical_scroll_top();
            let anchor = s.rows.get(ix).and_then(|(id, _)| {
                let i = self.rows.iter().position(|(next, _)| next == id)?;
                let h = f32::from(scroll.bounds_for_item(ix)?.size.height);
                Some((i, -f32::from(dy) / h.max(1.), h))
            });
            let fresh = fresh_start(s.initialized, &s.rows, &self.rows);
            s.initialized = true;
            let jump = std::mem::take(&mut s.jump);
            if reduced {
                s.flight = None;
                s.pending = None;
            }
            if let Some((text, from)) = &s.pending
                && let Some(i) = (fresh..self.rows.len()).rev().find(|&i|
                    matches!(&self.children[i], ChatBody::Prompt(message, _) if message.trim() == text.trim()))
            {
                s.flight = Some(Flight {
                    id: self.rows[i].0.clone(),
                    start: now,
                    from: *from,
                    destination: Default::default(),
                });
                s.pending = None;
            }
            s.flight = s.flight.take().filter(|flight| {
                flight.start.elapsed().as_secs_f32() * 1000. < LANDING
                    && self.rows.iter().any(|(id, _)| *id == flight.id)
            });
            if jump && !following(distance) && !reduced {
                s.returning = Some((now, distance.min(f32::from(scroll.bounds().size.height)).min(1500.)));
            }
            let returning = s.returning.map(|(start, distance)| {
                let progress = start.elapsed().as_secs_f32() / 0.18;
                if reduced || progress >= 1. {
                    s.returning = None;
                    0.
                } else {
                    window.request_animation_frame();
                    distance * (1. - motion::cubic_bezier(progress, [0.5, 0.33, 0., 0.]))
                }
            });
            let jump = jump || anchor.is_none() || returning.is_some();
            let follow = jump || following(distance);
            if follow {
                // Let small trackpad deltas accumulate across frames. Snapping
                // back on every wheel event would trap readers at the bottom.
                if let Some(remaining) = returning {
                    scroll.set_offset(point(px(0.), px(remaining) - scroll.max_offset().y));
                } else if jump || distance <= 0. {
                    scroll.scroll_to_bottom();
                }
                s.last_read = None;
            } else if s.last_read.is_none() {
                s.last_read = s
                    .rows
                    .iter()
                    .rev()
                    .find(|(_, turn)| *turn)
                    .map(|(id, _)| id.clone());
            }
            let count = s.last_read.as_ref().map_or(0, |id| unread(&self.rows, id));
            s.rows.clone_from(&self.rows);
            (scroll, anchor.filter(|_| !follow), count, fresh, s.flight.clone(), returning)
        });
        let t = self.theme;
        let mut overlay = None;
        let mut start = now;
        let rows =
            self.rows
                .into_iter()
                .zip(self.children)
                .enumerate()
                .map(|(i, ((id, _), body))| {
                    let row = div().id(id.clone()).flex_none().w_full();
                    if let ChatBody::Prompt(text, queued) = body {
                        let mut message = div().flex().justify_end();
                        if let Some(flight) = flight.as_ref().filter(|f| f.id == id) {
                            window.request_animation_frame();
                            let dest = flight.destination.clone();
                            let oversized = dest
                                .get()
                                .is_some_and(|b| b.size.height > scroll.bounds().size.height);
                            let duration = if oversized { 150. } else { LANDING };
                            start =
                                flight.start + std::time::Duration::from_millis(duration as u64);
                            if oversized {
                                message = message
                                    .opacity((flight.start.elapsed().as_secs_f32() / 0.15).min(1.));
                            } else {
                                overlay = flight.overlay(scroll.bounds(), text.clone(), queued);
                                message = message.opacity(0.);
                            }
                            message = message.on_children_prepainted(move |bounds, _, _| {
                                dest.set(Some(bounds[0]))
                            });
                        }
                        row.py_2()
                            .child(message.child(prompt(text, queued).max_w(relative(0.86))))
                    } else {
                        row.child(ChatTurn {
                            start: (i >= fresh && !reduced).then_some(start),
                            body,
                            theme: t,
                        })
                    }
                });
        let interrupt = state.clone();
        let mut panel = div()
            .id(self.id)
            .h(px(self.height))
            .w_full()
            .flex()
            .flex_col()
            .text_sm()
            .line_height(px(21.))
            .text_color(t.foreground);
        let log = div()
            .id("log")
            .role(gpui::Role::Log)
            .flex()
            .flex_col()
            .size_full()
            .px_4()
            .py_2()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .on_scroll(move |_, _, cx| {
                interrupt.update(cx, |s, _| {
                    s.returning = None;
                    s.flight = None;
                    s.pending = None;
                });
            })
            .children(rows);
        let mut viewport = div().relative().flex_1().min_h_0().child(log);
        let previous = scroll.bounds().size;
        if let Some((i, fraction, old_height)) = anchor {
            let jump = state.clone();
            viewport = viewport
                .on_children_prepainted(move |_, window, _| {
                    // Use this layout's row bounds. An absolute scroll offset alone
                    // loses the reader's place after prepends and width changes.
                    if let Some(row) = scroll.bounds_for_item(i) {
                        // If text is appended to the very row being read, keep
                        // its pixel inset. Only scale the inset on a rewrap.
                        let height = if previous.width == scroll.bounds().size.width {
                            old_height
                        } else {
                            f32::from(row.size.height)
                        };
                        let y = anchor_offset(
                            f32::from(row.top() - scroll.bounds().top()),
                            height,
                            fraction,
                            f32::from(scroll.max_offset().y),
                        );
                        if (scroll.offset().y - px(y)).abs() > px(0.5) {
                            scroll.set_offset(point(px(0.), px(y)));
                            window.request_animation_frame();
                        }
                    }
                })
                .child(
                    div()
                        .absolute()
                        .bottom_2()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            Button::new("jump")
                                .theme(t)
                                .size(ButtonSize::Sm)
                                .variant(ButtonVariant::Outline)
                                .label(if count == 0 {
                                    "↓  Jump to latest".to_owned()
                                } else {
                                    format!("↓  New replies ({count})")
                                })
                                .on_click(move |_, _, cx| {
                                    jump.update(cx, |s, cx| {
                                        s.jump = true;
                                        cx.notify();
                                    })
                                }),
                        ),
                );
        } else {
            let max = scroll.max_offset().y;
            viewport = viewport.on_children_prepainted(move |_, window, _| {
                if returning.is_none()
                    && (max != scroll.max_offset().y || previous != scroll.bounds().size)
                    && scroll.offset().y != -scroll.max_offset().y
                {
                    scroll.set_offset(point(px(0.), -scroll.max_offset().y));
                    window.request_animation_frame();
                }
            });
        }
        panel = panel.child(viewport);
        if let Some(Composer {
            draft,
            send,
            stop,
            sending,
        }) = self.composer
        {
            let disabled = sending || draft.read(cx).value(cx).trim().is_empty();
            let editor = Textarea::new("draft", &draft).theme(t).resizable(false);
            let measure = state.clone();
            let submit = Rc::new(move |window: &mut Window, cx: &mut App| {
                let text = draft.read(cx).value(cx);
                if sending || text.trim().is_empty() || draft.read(cx).is_composing(cx) {
                    return;
                }
                draft.update(cx, |s, cx| s.set_value("", window, cx));
                state.update(cx, |s, cx| {
                    let distance = f32::from(s.scroll.max_offset().y + s.scroll.offset().y);
                    s.pending = s
                        .composer
                        .filter(|_| !cx.reduce_motion() && following(distance))
                        .map(|bounds| (text.clone(), bounds));
                    s.flight = None;
                    s.jump = true;
                    cx.notify();
                });
                send(text, window, cx);
            });
            let enter = submit.clone();
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .p_3()
                    .flex_none()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_children_prepainted(move |bounds, _, cx| {
                                measure.update(cx, |s, _| s.composer = bounds.first().copied());
                            })
                            .capture_action(move |a: &gpui_component::input::Enter, window, cx| {
                                if !a.shift {
                                    cx.stop_propagation();
                                    enter(window, cx);
                                }
                            })
                            .child(editor),
                    )
                    .children(stop)
                    .child(
                        Button::new("send")
                            .size(ButtonSize::Sm)
                            .label("Send")
                            .theme(t)
                            .disabled(disabled)
                            .on_click(move |_, w, cx| submit(w, cx)),
                    ),
            );
        }
        panel.children(overlay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_history_and_reduced_motion_never_replay() {
        let mut p = Pacer::new("old".into());
        assert_eq!(p.shown, 3);
        p.update(
            "old answer".into(),
            0.,
            true,
            false,
            StreamOptions::default(),
        );
        assert_eq!(p.shown, 3);
        p.update("edited".into(), 1., true, false, StreamOptions::default());
        assert_eq!(p.shown, 6);
        p.update("edited 🙂".into(), 2., true, true, StreamOptions::default());
        assert_eq!(p.shown, p.source.len());
        assert!(p.fades.is_empty());
    }
    #[test]
    fn burst_releases_paragraphs_and_settles() {
        let mut p = Pacer::new("".into());
        let text: SharedString = "A long first paragraph.\n\n두 번째 단락입니다.".into();
        for ms in [600., 640.] {
            p.update(text.clone(), ms, true, false, StreamOptions::default());
        }
        assert_eq!(p.shown, text.len());
        assert_eq!(p.fades.len(), 2);
        p.update(text, 1000., false, false, StreamOptions::default());
        assert!(p.fades.is_empty());
    }
    #[test]
    fn paced_tail_advances_at_utf8_boundaries_and_finishes_faster() {
        let text = SharedString::from("글🙂 ".repeat(100));
        let advance = |live| {
            let mut p = Pacer::new("".into());
            for ms in [0., 40.] {
                p.update(text.clone(), ms, live, false, StreamOptions::default());
            }
            assert!(text.is_char_boundary(p.shown));
            p.shown
        };
        assert!(advance(true) < advance(false));
        assert!(advance(false) < text.len());
    }
    #[test]
    fn chat_entrance_only_applies_to_appended_rows() {
        let old = [(1.into(), true)];
        let next = [
            (0.into(), true),
            (1.into(), true),
            (2.into(), false),
            (3.into(), true),
        ];
        assert_eq!(fresh_start(false, &[], &old), 1);
        assert_eq!(fresh_start(true, &old, &next), 2);
        assert_eq!(fresh_start(true, &next, &next), 4);
        assert_eq!(fresh_start(true, &next, &old), 1);
        assert_eq!(lift(0.), 0.);
        assert_eq!(lift(LANDING), 1.);
    }

    #[test]
    fn chat_typing_waits_for_entry_but_chunks_never_extend_it() {
        let mut turn = TurnMotion {
            start: Some(Instant::now()),
            height: 0.,
            typing: None,
            pending_since: None,
        };
        assert_eq!(turn.typing_elapsed(5., "🙂"), Some(-555.));
        assert_eq!(turn.typing_elapsed(560., "🙂 new chunk"), Some(0.));
        assert_eq!(turn.typing_elapsed(1466., "🙂 new chunk and more"), None);
    }

    #[test]
    fn scroll_anchor_survives_rewrap_and_unread_ignores_prompts_and_prepends() {
        assert!(following(47.));
        assert!(!following(48.));
        assert_eq!(anchor_offset(100., 80., 0.25, 250.), -120.);
        assert_eq!(anchor_offset(200., 160., 0.25, 250.), -240.);
        assert_eq!(anchor_offset(200., 160., 0.25, 100.), -100.);
        let rows = [
            (0.into(), true),
            (1.into(), true),
            (2.into(), false),
            (3.into(), true),
        ];
        assert_eq!(unread(&rows, &1.into()), 1);
        assert_eq!(unread(&rows, &3.into()), 0);
    }
}
