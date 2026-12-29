//! Streaming is presentation only. The app owns the source strings, queue and
//! cancellation. Rebuild with the same IDs as chunks arrive.
use super::{ChatComposer, ComposerAppearance, ComposerStyle};
use crate::{
    BoundsObserver, Button, ButtonSize, ButtonVariant, Part, TextareaState, Theme, measured, motion,
};
use gpui::{
    AnyElement, App, Corners, Edges, ElementId, Entity, HighlightStyle, Pixels, ScrollHandle,
    SharedString, StyledText, Window, div, point, prelude::*, px, relative, rgb,
};
use gpui_component::ElementExt;
use std::{
    cell::{OnceCell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    ops::Range,
    rc::Rc,
    time::Instant,
};

/// Pacing for appended text. Configure with `StreamOptions::default()` and the field builders.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct StreamOptions {
    /// Minimum time between reveals in milliseconds, with an 8 ms floor.
    pub tick: u32,
    /// Streaming catch-up interval in milliseconds, with a 16 ms floor.
    pub max_lag: u32,
    /// Catch-up interval after streaming finishes in milliseconds, with a 16 ms floor.
    pub finish_lag: u32,
    /// Minimum reveal rate in Unicode scalar values per second.
    pub min_rate: u32,
    /// Backlog in milliseconds at the estimated arrival rate. None disables bursts.
    pub burst_threshold: Option<u32>,
    /// Ordinary word fade duration in milliseconds.
    pub fade: u32,
    /// Delay between consecutive word fades in milliseconds.
    pub stagger: u32,
    /// Paragraph fade duration in milliseconds during a burst.
    pub burst_fade: u32,
    /// Delay between consecutive paragraph fades in milliseconds during a burst.
    pub burst_stagger: u32,
}

impl StreamOptions {
    pub fn tick(mut self, value: u32) -> Self {
        self.tick = value;
        self
    }
    pub fn max_lag(mut self, value: u32) -> Self {
        self.max_lag = value;
        self
    }
    pub fn finish_lag(mut self, value: u32) -> Self {
        self.finish_lag = value;
        self
    }
    pub fn min_rate(mut self, value: u32) -> Self {
        self.min_rate = value;
        self
    }
    pub fn burst_threshold(mut self, value: Option<u32>) -> Self {
        self.burst_threshold = value;
        self
    }
    pub fn fade(mut self, value: u32) -> Self {
        self.fade = value;
        self
    }
    pub fn stagger(mut self, value: u32) -> Self {
        self.stagger = value;
        self
    }
    pub fn burst_fade(mut self, value: u32) -> Self {
        self.burst_fade = value;
        self
    }
    pub fn burst_stagger(mut self, value: u32) -> Self {
        self.burst_stagger = value;
        self
    }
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
    fn new(source: SharedString, start: Instant) -> Self {
        Self {
            start,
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

type RenderAnswer = Box<dyn FnOnce(SharedString, WordHighlights) -> AnyElement>;

enum TextRenderer {
    Prefix(Box<dyn FnOnce(SharedString) -> AnyElement>),
    Fading(RenderAnswer),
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
        self.render_at(Instant::now(), window, cx)
    }
}

impl StreamText {
    fn render_at(self, frame: Instant, window: &mut Window, cx: &mut App) -> AnyElement {
        let state =
            window.use_keyed_state(self.id, cx, |_, _| Pacer::new(self.text.clone(), frame));
        let instant = self.instant || cx.reduce_motion();
        state.update(cx, |p, _| {
            let now = frame.saturating_duration_since(p.start).as_secs_f32() * 1000.;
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
#[non_exhaustive]
pub enum AgentStepState {
    Pending,
    Running,
    Success,
    Error,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
    id: ElementId,
    title: SharedString,
    body: AnyElement,
    theme: Theme,
    mode: Option<AgentThinkingMode>,
    change: Option<ModeChange>,
    lines: usize,
    header_height: f32,
}

impl AgentStep {
    /// Use a stable ID, unique among siblings and among rows of the same run.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        body: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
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
    fn new(mode: AgentThinkingMode, start: Instant) -> Self {
        Self {
            own: mode,
            mode,
            full: 0.,
            height: Tween::default(),
            mask: Tween::default(),
            chevron: Tween::fixed(f32::from(mode != AgentThinkingMode::Collapsed)),
            until: 0.,
            start,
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
        self.render_at(Instant::now(), window, cx)
    }
}

impl AgentStep {
    fn render_at(
        self,
        frame: Instant,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let state = window.use_keyed_state((self.id.clone(), "mode"), cx, |_, _| {
            Fold::new(self.mode.unwrap_or_default(), frame)
        });
        let mode = self.mode.unwrap_or(state.read(cx).own);
        let expanded = mode != AgentThinkingMode::Collapsed;
        let cap = 22. * self.lines as f32 + 4.;
        let reduced = cx.reduce_motion();
        let (height, angle, fade, moving) = state.update(cx, |s, _| {
            let now = frame.saturating_duration_since(s.start).as_secs_f32();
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
            .id(self.id)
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
                            // A tracked clip passes its child bounds to ScrollHandle.
                            // Measure the entire padded body on a separate, untracked div.
                            .on_children_prepainted(move |bounds, window, cx| {
                                let full = f32::from(bounds[0].size.height);
                                if full != measure.read(cx).full {
                                    measure.update(cx, |fold, _| fold.full = full);
                                    window.request_animation_frame();
                                }
                            })
                            .child(
                                div()
                                    .w_full()
                                    .pl(px(22.))
                                    .pt_1()
                                    .line_height(px(22.))
                                    .text_color(self.theme.muted_foreground)
                                    .child(self.body),
                            ),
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

enum RunBody {
    Content(AnyElement),
    Tool(Box<AgentStep>),
}
type RunRow = (ElementId, Option<AgentStepState>, RunBody);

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

fn rail(row: &RowMotion, t: Theme, size: f32, progress: f32, now: f32, cx: &App) -> gpui::Div {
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
            AgentStepState::Pending => crate::LabelKey::Pending.text(cx),
            AgentStepState::Running => crate::LabelKey::Running.text(cx),
            AgentStepState::Success => crate::LabelKey::Success.text(cx),
            AgentStepState::Error => crate::LabelKey::Error.text(cx),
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
        self.rows.push((
            id.into(),
            None,
            RunBody::Content(content.into_any_element()),
        ));
        self
    }
    pub fn thinking(mut self, mut step: AgentStep) -> Self {
        step.theme = self.theme;
        self.last_is_prose = false;
        self.rows.push((
            step.id.clone(),
            None,
            RunBody::Content(step.into_any_element()),
        ));
        self
    }
    pub fn tool(mut self, status: AgentStepState, mut step: AgentStep) -> Self {
        step.theme = self.theme;

        self.last_is_prose = false;
        self.rows
            .push((step.id.clone(), Some(status), RunBody::Tool(Box::new(step))));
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
                        let content = match content {
                            RunBody::Content(el) => el,
                            RunBody::Tool(mut step) => {
                                step.header_height = self.node_size;
                                (*step).into_any_element()
                            }
                        };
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
                        let gutter = rail(row, t, self.node_size, progress, now, cx)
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

#[cfg(all(test, target_os = "linux"))]
mod poll_tests;

#[cfg(test)]
mod run_motion_tests {
    use super::*;

    fn row(id: &'static str, status: Option<AgentStepState>) -> RunRow {
        (
            id.into(),
            status,
            RunBody::Content(div().into_any_element()),
        )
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
        let mut fold = Fold::new(AgentThinkingMode::Collapsed, Instant::now());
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

/// Top visible turn and the fraction hidden above the viewport.
/// Keep stable IDs across reloads and prepends.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ChatPosition {
    pub turn: ElementId,
    pub fraction: f32,
    gap: Pixels,
}

impl ChatPosition {
    pub fn new(turn: impl Into<ElementId>, fraction: f32) -> Self {
        Self {
            turn: turn.into(),
            gap: px(0.),
            fraction: if fraction.is_finite() {
                fraction.clamp(0., 1.)
            } else {
                0.
            },
        }
    }
}

#[derive(Default)]
struct Bookmark {
    current: Option<ChatPosition>,
    pending: Option<ChatPosition>,
    landing: bool,
}

/// Keep one handle per conversation, outside the rendered view.
#[derive(Clone, Default)]
pub struct ChatScrollHandle(Rc<RefCell<Bookmark>>);

impl ChatScrollHandle {
    /// Whether the last render included an active send flight. While true,
    /// keep the temporary prompt at the end of the conversation. The chat
    /// requests one more frame when the flight ends or is interrupted.
    pub fn is_landing(&self) -> bool {
        self.0.borrow().landing
    }

    /// The position after the last nonempty layout, even after unmounting.
    pub fn position(&self) -> Option<ChatPosition> {
        self.position_with_gap().map(|mut position| {
            position.gap = px(0.);
            position
        })
    }

    /// Like [Self::position], retaining any free space above the first
    /// visible turn in logical pixels. Useful for expanding a turn in place.
    pub fn position_with_gap(&self) -> Option<ChatPosition> {
        self.0.borrow().current.clone()
    }

    /// Restore on the next render containing this turn. Notify the owner if
    /// already mounted. A newer request replaces a pending one.
    pub fn restore(&self, position: ChatPosition) {
        self.0.borrow_mut().pending = Some(ChatPosition {
            gap: position.gap,
            ..ChatPosition::new(position.turn, position.fraction)
        });
    }

    /// Cancel a pending restore, for example when history is exhausted.
    pub fn cancel_restore(&self) {
        self.0.borrow_mut().pending = None;
    }

    fn resolve(&self, rows: &[(ElementId, bool)]) -> Option<(usize, f32, f32, Pixels)> {
        let mut bookmark = self.0.borrow_mut();
        let saved = bookmark.pending.as_ref()?;
        let index = rows.iter().position(|(id, _)| *id == saved.turn)?;
        let (fraction, gap) = (saved.fraction, saved.gap);
        bookmark.pending = None;
        Some((index, fraction, 0., gap))
    }
}

#[derive(Default)]
struct Follow {
    scroll: ScrollHandle,
    rows: Vec<(ElementId, bool)>,
    unread: HashSet<ElementId>,
    jump: bool,
    initialized: bool,
    returning: Option<(Instant, f32)>,
    composer: Option<DraftBounds>,
    pending: Option<(SharedString, DraftBounds)>,
    flight: Option<Flight>,
    tail: Option<Tail>,
}

impl Follow {
    fn return_distance(&mut self, now: Instant, reduced: bool) -> Option<f32> {
        self.returning.and_then(|(start, distance)| {
            let progress = now.duration_since(start).as_secs_f32() / 0.18;
            if reduced || progress >= 1. {
                self.returning = None;
                None
            } else {
                Some(distance * (1. - motion::cubic_bezier(progress, [0.5, 0.33, 0., 0.])))
            }
        })
    }

    fn interrupt(&mut self, cx: &mut gpui::Context<Self>) {
        self.returning = None;
        self.flight = None;
        self.pending = None;
        self.tail = None;
        cx.notify();
    }
}

type ChatBounds = gpui::Bounds<gpui::Pixels>;

// The 280ms, zero-bounce spring reaches 0.1% remaining at the deadline.
fn tail_rest(start: Instant, now: Instant, reduced: bool) -> f32 {
    let elapsed = now.saturating_duration_since(start).as_secs_f32();
    if reduced || elapsed >= 0.28 {
        return 0.;
    }
    let x = elapsed * (9.233414 / 0.28);
    (1. + x) * (-x).exp()
}

struct Tail {
    start: Instant,
    rest: f32,
    rows: HashMap<ElementId, Rc<Slide>>,
}

// Capture the old painted top, then invert this frame's layout change once.
// Later changes in height (streaming, rewrap) do not restart the slide.
struct Slide {
    old_top: Option<gpui::Pixels>,
    distance: OnceCell<gpui::Pixels>,
    fade: f32,
}

impl Slide {
    fn offset(&self, bounds: ChatBounds, clip: ChatBounds, rest: f32) -> gpui::Pixels {
        let distance = self.distance.get_or_init(|| match self.old_top {
            Some(top) => (top - bounds.top()).clamp(px(0.), clip.size.height),
            // A short rise, limited by the room under the row so that even
            // the final line is inside the log mask from the first frame.
            None => (clip.bottom() - bounds.bottom()).clamp(px(0.), px(24.)),
        });
        *distance * rest
    }
}

impl Follow {
    fn update_tail(
        &mut self,
        rows: &[(ElementId, bool)],
        history: usize,
        now: Instant,
        enabled: bool,
        reduced: bool,
    ) {
        if !enabled {
            self.tail = None;
            return;
        }
        if !reduced && self.rows != rows && !self.rows.is_empty() {
            let old: HashMap<_, _> = self
                .rows
                .iter()
                .enumerate()
                .map(|(i, (id, _))| (id, i))
                .collect();
            // Rows loaded before the first known item are history.
            let first = rows
                .iter()
                .position(|(id, _)| old.contains_key(id))
                .unwrap_or(rows.len());
            let after = history.max(first);
            if let Some(last) = rows.iter().rposition(|(id, _)| !old.contains_key(id))
                && last >= after
            {
                let mut moves = HashMap::new();
                let mut next = self.rows.len();
                for (i, (id, _)) in rows.iter().enumerate().skip(first).rev() {
                    if self.flight.as_ref().is_some_and(|f| f.id == *id) {
                        continue;
                    }
                    let (old_top, fade) = if let Some(&ix) = old.get(id) {
                        // A saved prompt can move ahead of a pending turn.
                        // Never translate it back through that turn. Rows
                        // below the insertion only finish an existing slide.
                        if ix > next {
                            continue;
                        }
                        next = ix;
                        if i > last && self.tail.as_ref().is_none_or(|t| !t.rows.contains_key(id)) {
                            continue;
                        }
                        let Some(bounds) = self.scroll.bounds_for_item(ix) else {
                            continue;
                        };
                        let mut top = bounds.top() + self.scroll.offset().y;
                        let mut fade = 0.;
                        // Interrupt at the last painted position, even when
                        // another message arrives during this one's fade.
                        if let Some(tail) = &self.tail
                            && let Some(row) = tail.rows.get(id)
                        {
                            top += row.distance.get().copied().unwrap_or_default() * tail.rest;
                            fade = row.fade * tail.rest;
                        }
                        (Some(top), fade)
                    } else if i >= after {
                        (None, 1.)
                    } else {
                        continue;
                    };
                    moves.insert(
                        id.clone(),
                        Rc::new(Slide {
                            old_top,
                            fade,
                            distance: OnceCell::new(),
                        }),
                    );
                }
                self.tail = Some(Tail {
                    start: now,
                    rest: 1.,
                    rows: moves,
                });
            }
        }
        if let Some(tail) = &mut self.tail {
            // The space opened by a flying prompt follows its vertical
            // progress, including the delayed lift on wide, shallow paths.
            tail.rest = match &self.flight {
                Some(flight)
                    if flight.form_fill.is_some()
                        && flight.start == tail.start
                        && rows.last().is_some_and(|(id, _)| *id == flight.id) =>
                {
                    flight
                        .destination
                        .get()
                        .map_or(1., |to| 1. - flight.progress(to).1)
                }
                _ => tail_rest(tail.start, now, reduced),
            };
            if tail.rest == 0. {
                self.tail = None;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct DraftBounds {
    form: ChatBounds,
    field: ChatBounds,
}

const LANDING: f32 = 350.;
const EASE_OUT: [f32; 4] = [0., 0., 0.58, 1.];
const EASE_BOTH: [f32; 4] = [0.42, 0., 0.58, 1.];

fn lift(ms: f32) -> f32 {
    motion::cubic_bezier(ms / LANDING, [0.2, 0.78, 0.24, 1.])
}

fn mix(a: f32, b: f32, p: f32) -> f32 {
    a + (b - a) * p
}

#[derive(Clone)]
struct Flight {
    id: ElementId,
    defer_replies: bool,
    form_fill: Option<gpui::Hsla>,
    start: Instant,
    elapsed_ms: f32,
    from: DraftBounds,
    destination: Rc<std::cell::Cell<Option<ChatBounds>>>,
}

fn prompt_fill(t: Theme) -> gpui::Hsla {
    t.background
        .blend(gpui::Hsla::from(rgb(0x4098ef)).opacity(0.32))
}

/// Bubble layout for a user prompt or built-in agent reply.
#[derive(Clone, Copy, Debug)]
pub struct BubbleStyle {
    /// Final fill. None uses the theme's prompt tint or reply surface.
    pub background: Option<gpui::Hsla>,
    pub foreground: Option<gpui::Hsla>,
    /// Initial thinking dot color for agent replies.
    pub thinking: Option<gpui::Hsla>,
    pub corners: Corners<Pixels>,
    /// None keeps 1rem horizontal and 0.75rem vertical padding.
    /// The thinking and typing indicators retain their own insets.
    pub padding: Option<Edges<Pixels>>,
    /// Fraction of available width, further limited by max_width.
    pub width_fraction: f32,
    pub max_width: Option<Pixels>,
    pub line_height: Option<Pixels>,
}

impl Default for BubbleStyle {
    fn default() -> Self {
        Self {
            background: None,
            foreground: None,
            thinking: None,
            corners: px(24.).into(),
            padding: None,
            width_fraction: 0.86,
            max_width: None,
            line_height: None,
        }
    }
}

impl BubbleStyle {
    fn thinking_color(self) -> gpui::Hsla {
        self.thinking.unwrap_or_else(|| rgb(0xd97853).into())
    }

    fn content(self, el: gpui::Div) -> gpui::Div {
        el.px_4()
            .py_3()
            .when_some(self.padding, crate::padded)
            .when_some(self.foreground, |el, c| el.text_color(c))
            .when_some(self.line_height, |el, h| el.line_height(h))
    }
    fn fraction(self) -> gpui::DefiniteLength {
        relative(self.width_fraction.clamp(0., 1.))
    }
}

/// Presentation of a bounded log. Custom turns retain their own styling.
#[derive(Clone, Copy, Debug)]
pub struct ChatStyle {
    pub max_width: Pixels,
    /// Log padding, including the horizontal gutters.
    pub insets: Option<Edges<Pixels>>,
    /// Uniform spacing between rows. None preserves role-dependent spacing.
    pub row_gap: Option<Pixels>,
    pub user: BubbleStyle,
    pub agent: BubbleStyle,
    pub selectable: bool,
    /// Offset right and up from bottom center. None hides the jump button.
    pub jump: Option<gpui::Point<gpui::AbsoluteLength>>,
    pub top_fade: bool,
}

impl Default for ChatStyle {
    fn default() -> Self {
        Self {
            max_width: px(736.),
            insets: None,
            row_gap: None,
            user: Default::default(),
            agent: Default::default(),
            selectable: false,
            jump: Some(point(px(0.).into(), gpui::rems(0.5).into())),
            top_fade: true,
        }
    }
}

fn prompt(text: SharedString, t: Theme, style: ChatStyle) -> gpui::Div {
    let bubble = style.user;
    let line = bubble.line_height.unwrap_or(px(20.));
    let el = crate::rounded(bubble.content(div().line_height(line)), bubble.corners)
        .bg(bubble.background.unwrap_or_else(|| prompt_fill(t)))
        .max_w(bubble.fraction());
    if style.selectable {
        el.child(
            gpui_component::label::Label::new(text)
                .selectable(true)
                .line_height(line)
                .text_color(bubble.foreground.unwrap_or(t.foreground)),
        )
    } else {
        el.child(text)
    }
}

impl Flight {
    fn oversized(&self, viewport: ChatBounds) -> bool {
        self.destination
            .get()
            .is_some_and(|to| to.size.height > viewport.size.height)
    }

    fn progress(&self, to: ChatBounds) -> (f32, f32) {
        let run = f32::from(to.left() - self.from.form.left());
        let rise = f32::from(self.from.form.top() - to.top());
        let bend = ((run / rise.max(1.) - 1.) / 3.).clamp(0., 1.);
        let across = lift(self.elapsed_ms);
        (across, across.powf(1. + 2.5 * bend))
    }

    fn widths(&self, to: ChatBounds) -> (f32, f32) {
        let width = f32::from(to.size.width);
        let available = f32::from(self.from.field.right() - self.from.form.left())
            .max(width)
            .min(self.from.form.size.width.into());
        (available.min(width + 12.), available)
    }

    fn placeholder(&self) -> f32 {
        if let Some(to) = self.destination.get() {
            let (start, available) = self.widths(to);
            if start >= available {
                return 1.;
            }
        }
        phase(self.elapsed_ms, 40., 80.)
    }

    // Only the clip and background resize. Rewrapping the message mid-flight
    // would change line breaks and make its destination jump.
    fn overlay(
        &self,
        viewport: ChatBounds,
        text: SharedString,
        t: Theme,
        style: ChatStyle,
        composer: ComposerStyle,
        full_height: bool,
    ) -> gpui::Div {
        let bubble = style.user;
        let DraftBounds { form, field } = self.from;
        let to = self.destination.get().unwrap_or(form);
        let (across, up) = self.progress(to);
        let width = mix(self.widths(to).0, to.size.width.into(), across);
        let height = if full_height && self.form_fill.is_none() {
            to.size.height.into()
        } else {
            mix(form.size.height.into(), to.size.height.into(), across)
        };
        let x = form.left() - viewport.left() + (to.left() - form.left()) * across;
        let y = form.top() - viewport.top() + (to.top() - form.top()) * up;
        let same_line = if self.form_fill.is_some() {
            to.size.height
                <= bubble.line_height.unwrap_or(px(20.))
                    + bubble.padding.map_or(px(24.), |p| p.top + p.bottom)
                && to.size.width
                    <= field.size.width + bubble.padding.map_or(px(32.), |p| p.left + p.right)
        } else {
            self.destination.get().is_none()
                || to.size.height <= px(44.) && to.size.width <= field.size.width + px(32.)
        };
        let (dx, dy) = if same_line {
            (
                field.left() - form.left() - bubble.padding.map_or(px(16.), |p| p.left),
                field.top() - form.top() - bubble.padding.map_or(px(12.), |p| p.top),
            )
        } else if self.form_fill.is_some() && form.size.height < composer.max_height {
            (px(0.), px(0.))
        } else {
            (px(0.), (form.size.height - to.size.height).min(px(0.)))
        };
        div()
            .absolute()
            .left(x)
            .top(y)
            .w(px(width))
            .h(px(height))
            .when(!full_height || self.form_fill.is_some(), |el| {
                el.overflow_hidden()
            })
            .map(|el| {
                let a = composer.corners;
                let b = bubble.corners;
                if self.form_fill.is_some() {
                    // The web clips the moving copy uniformly. The settled
                    // bubble supplies any asymmetric corners at landing.
                    return el.rounded(px(14.) + (b.top_left - px(14.)) * across);
                }
                crate::rounded(
                    el,
                    Corners {
                        top_left: a.top_left + (b.top_left - a.top_left) * across,
                        top_right: a.top_right + (b.top_right - a.top_right) * across,
                        bottom_left: a.bottom_left + (b.bottom_left - a.bottom_left) * across,
                        bottom_right: a.bottom_right + (b.bottom_right - a.bottom_right) * across,
                    },
                )
            })
            .bg(self.form_fill.unwrap_or(t.card).blend(
                bubble
                    .background
                    .unwrap_or_else(|| prompt_fill(t))
                    .opacity(across),
            ))
            .child(
                div()
                    .absolute()
                    .left(dx * (1. - across))
                    .top(dy * (1. - across))
                    .w(to.size.width)
                    .line_height(px(20.))
                    .map(|el| bubble.content(el))
                    .child(text),
            )
    }
}

enum ChatBody {
    Prompt {
        text: SharedString,
        queued: bool,
        before: Option<AnyElement>,
        after: Option<AnyElement>,
    },
    Custom(AnyElement),
    Reply(Option<SharedString>, bool),
}

// A reply may arrive before several queued prompts. Their IDs already exist,
// so only newly mounted turns after the first unanswered prompt enter.
fn fresh_start(
    initialized: bool,
    old: &[(ElementId, bool)],
    next: &[(ElementId, bool)],
    history: usize,
) -> usize {
    let end = old.iter().rposition(|(_, turn)| *turn).map_or(0, |i| i + 1);
    match old.get(end).or_else(|| old.last()) {
        Some((tail, _)) => next
            .iter()
            .position(|(id, _)| id == tail)
            .map_or(next.len(), |i| i + 1),
        None if initialized => 0,
        None => next.len(),
    }
    .max(history.min(next.len()))
}

#[derive(IntoElement)]
struct ChatTurn {
    now: Instant,
    style: BubbleStyle,
    start: Option<Instant>,
    tail_motion: bool,
    body: ChatBody,
    gap: f32,
    theme: Theme,
}

#[derive(Clone, Copy, Default)]
struct Dimension {
    from: f32,
    target: f32,
    start: f32,
    duration: f32,
    curve: [f32; 4],
}

impl Dimension {
    fn at(self, ms: f32) -> f32 {
        if ms >= self.start + self.duration {
            self.target
        } else {
            mix(
                self.from,
                self.target,
                motion::cubic_bezier((ms - self.start) / self.duration, self.curve),
            )
        }
    }

    fn measure(&mut self, ms: f32, target: f32, duration: f32, curve: [f32; 4]) -> bool {
        if self.target == target {
            return false;
        }
        let from = if self.target == 0. {
            target
        } else {
            self.at(ms)
        };
        *self = Self {
            from,
            target,
            start: ms,
            duration,
            curve,
        };
        true
    }
}

#[derive(Clone, Copy, Default)]
struct ReplySize {
    row: f32,
    width: Dimension,
    height: Dimension,
    answered: Option<f32>,
}

#[derive(Default)]
struct TurnMotion {
    start: Option<Instant>,
    height: f32,
    typing: Option<(f32, f32)>,
    pending_since: Option<Instant>,
    size: Rc<std::cell::Cell<ReplySize>>,
}

fn fill_radius(ms: f32) -> f32 {
    let p = ms / 320.;
    if p <= 0.24 {
        mix(4., 19., phase(p, 0., 0.24))
    } else if p <= 0.50 {
        mix(19., 46., phase(p, 0.24, 0.50))
    } else if p <= 0.78 {
        mix(46., 78., phase(p, 0.50, 0.78))
    } else {
        mix(78., 100., phase(p, 0.78, 1.))
    }
}

// Intersect the sweeping circle with the shrinking pill, sampling the two
// horizontal edges of their intersection on each scanline.
fn typing_fill(bounds: ChatBounds, radius: f32, color: gpui::Hsla, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let half = f32::from(bounds.size.height) / 2.;
    let points = (0..=48).filter_map(|i| {
        let y = half * i as f32 / 24.;
        let circle = (radius.powi(2) - (y - 22.).powi(2)).sqrt();
        let inset = half - (half.powi(2) - (y - half).powi(2)).max(0.).sqrt();
        let left = (22. - circle).max(inset);
        let right = (22. + circle).min(width - inset);
        (circle.is_finite() && right >= left).then_some((y, left, right))
    });
    let mut path = gpui::PathBuilder::fill();
    for (i, (y, x, _)) in points.clone().enumerate() {
        let p = bounds.origin + point(px(x), px(y));
        if i == 0 {
            path.move_to(p);
        } else {
            path.line_to(p);
        }
    }
    for (y, _, x) in points.rev() {
        path.line_to(bounds.origin + point(px(x), px(y)));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn dots(t: Theme, initial: gpui::Hsla, typing: f32, answer: Option<f32>) -> gpui::Div {
    let spread = motion::cubic_bezier((typing - 95.) / 220., [0.35, 0., 0.25, 1.]);
    let exit = answer.unwrap_or(0.);
    let scale = 1. - 0.5 * motion::ease(exit / 140.);
    let shrink = motion::cubic_bezier(typing / 160., EASE_OUT);
    let color = initial.blend(
        t.muted_foreground
            .opacity(motion::cubic_bezier(typing / 110., EASE_OUT)),
    );
    let dots = div();
    #[cfg(all(test, target_os = "linux"))]
    let dots = dots.on_children_prepainted(|b, _, _| {
        reply_tests::FRAME.with_borrow_mut(|f| f.dots = b.to_vec())
    });
    dots.absolute()
        .inset_0()
        .opacity(1. - motion::ease(exit / 125.))
        .children((0..3).map(|i| {
            let elapsed = typing - 320. - i as f32 * 80.;
            let cycle = (elapsed.max(0.) / 640.).fract();
            let pulse = motion::cubic_bezier(
                if cycle < 0.45 {
                    cycle / 0.45
                } else {
                    (1. - cycle) / 0.55
                },
                EASE_BOTH,
            );
            let alpha = if elapsed >= 0. {
                0.45 + 0.55 * pulse
            } else if i == 0 {
                1.
            } else {
                motion::ease((typing - 100.) / 85.)
            };
            let diameter = scale * if i == 0 { mix(9., 6., shrink) } else { 6. };
            let x = mix(22., 19. + i as f32 * 12., spread);
            div()
                .absolute()
                .size(px(diameter))
                .rounded_full()
                .bg(color)
                .left(px(mix(31., x, scale) - diameter / 2.))
                .top(px(22. - diameter / 2. - 3. * pulse))
                .opacity(alpha)
        }))
}

struct ReplyFrame {
    renderer: Option<RenderAnswer>,
    style: BubbleStyle,
    thinking_label: SharedString,
    responding_label: SharedString,
    t: Theme,
    ms: f32,
    fresh: bool,
    animate: bool,
    typing: Option<f32>,
    size: Rc<std::cell::Cell<ReplySize>>,
}

impl ReplyFrame {
    fn render(self, shown: SharedString, highlights: WordHighlights) -> gpui::Div {
        let Self {
            renderer,
            style,
            thinking_label,
            responding_label,
            t,
            ms,
            fresh,
            animate,
            typing,
            size,
        } = self;
        let mut layout = size.get();
        let thinking = typing.is_none() && shown.is_empty();
        let answer = if !shown.is_empty() && fresh {
            Some(ms - *layout.answered.get_or_insert(ms))
        } else {
            None
        };
        size.set(layout);
        let typing = typing.unwrap_or_default();
        let responding = !thinking && shown.is_empty();
        let measuring = fresh && layout.row > 0.;
        let width = layout.width.at(ms);
        let height = layout.height.at(ms);
        let fill = style
            .background
            .unwrap_or_else(|| t.background.blend(t.foreground.opacity(0.06)));
        let mut shell = div()
            .relative()
            .overflow_hidden()
            .map(|el| crate::rounded(el, style.corners))
            .when(measuring, |el| el.w(px(width)).h(px(height)));
        #[cfg(all(test, target_os = "linux"))]
        {
            reply_tests::FRAME.with_borrow_mut(|f| {
                f.text = shown.clone();
                f.fades = highlights.clone();
            });
            shell =
                shell.on_prepaint(|b, _, _| reply_tests::FRAME.with_borrow_mut(|f| f.bubble = b));
        }
        // Dot and outline geometry is relative to the indicator's own
        // insets. Compact answer padding must not collapse that canvas.
        let mut content = div().max_w(style.fraction()).min_w_0();
        content = if shown.is_empty() {
            content.px_4().py_3()
        } else {
            style.content(content)
        };
        if thinking {
            let seed = if animate {
                motion::cubic_bezier((ms - 65.) / 280., EASE_OUT)
            } else {
                1.
            };
            let pulse = if animate {
                motion::cubic_bezier((((ms - 550.).max(0.) / 800.) % 2. - 1.).abs(), EASE_BOTH)
            } else {
                1.
            };
            let outline = if animate && fresh {
                motion::cubic_bezier((ms - 150.) / 360., [0.32, 0., 0.18, 1.])
            } else {
                1.
            };
            let line = div()
                .absolute()
                .inset(px(21. * (1. - outline)))
                .rounded_full()
                .when(measuring, |el| el.right(px((width - 23.) * (1. - outline))))
                .border_1()
                .border_color(t.border)
                .opacity((outline / 0.45).min(1.));
            let radius = 4.5 * mix(0.12, 1., seed);
            #[cfg(all(test, target_os = "linux"))]
            {
                shell = shell.on_children_prepainted(|b, _, _| {
                    reply_tests::FRAME.with_borrow_mut(|f| {
                        f.outline = b[1];
                        f.seed = b[2];
                    })
                });
            }
            shell = shell.child(line).child(
                div()
                    .absolute()
                    .size(px(2. * radius))
                    .rounded_full()
                    .left(px(22. - radius))
                    .top(px(22. - radius))
                    .bg(style.thinking_color())
                    .opacity(seed * (0.62 + 0.38 * pulse)),
            );
            let label = if animate {
                motion::cubic_bezier((ms - 310.) / 220., EASE_OUT)
            } else {
                1.
            };
            let uncover = if animate {
                motion::cubic_bezier((ms - 310.) / 210., EASE_OUT)
            } else {
                1.
            };
            // Keep the unmasked label in layout while its visible copy is revealed.
            content = content.child(
                div()
                    .h(px(20.))
                    .pl(px(20.))
                    .line_height(px(20.))
                    .whitespace_nowrap()
                    .opacity(0.)
                    .child(thinking_label.clone()),
            );
            shell = shell.child(
                div()
                    .absolute()
                    .top(px(12. + 4. * (1. - label)))
                    .left(px(36.))
                    .line_height(px(20.))
                    .text_color(t.muted_foreground)
                    .opacity(label)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .when(measuring, |el| {
                        el.w(px((width - 52.).max(0.) * mix(0.35, 1., uncover)))
                    })
                    .child(thinking_label.clone()),
            );
        } else {
            if responding && typing < 320. {
                shell = shell
                    .child(
                        gpui::canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                typing_fill(bounds, fill_radius(typing), fill, window);
                            },
                        )
                        .absolute()
                        .inset_0()
                        .size_full(),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .map(|el| crate::rounded(el, style.corners))
                            .border_1()
                            .border_color(t.border)
                            .opacity(1. - motion::cubic_bezier(typing / 300., EASE_OUT)),
                    );
            } else {
                shell = shell.bg(fill);
            }
            if responding || answer.is_some_and(|a| a < 140.) {
                shell = shell.child(dots(t, style.thinking_color(), typing, answer));
            }
            if responding {
                content = content.child(
                    div()
                        .id("responding")
                        .aria_label(responding_label)
                        .w(px(30.))
                        .h(px(20.)),
                );
                if typing < 125. {
                    shell = shell.child(
                        div()
                            .absolute()
                            .top(px(12.))
                            .left(px(36.))
                            .whitespace_nowrap()
                            .line_height(px(20.))
                            .text_color(t.muted_foreground)
                            .opacity(1. - motion::cubic_bezier(typing / 125., EASE_OUT))
                            .child(thinking_label.clone()),
                    );
                }
            } else {
                let fade = answer.map_or(1., |age| {
                    motion::cubic_bezier((age - 145.) / 190., EASE_OUT)
                });
                #[cfg(all(test, target_os = "linux"))]
                reply_tests::FRAME.with_borrow_mut(|f| f.answer = fade);
                content = content.child(
                    div()
                        .relative()
                        .top(px(4. * (1. - fade)))
                        .opacity(fade)
                        .child(match renderer {
                            Some(render) => render(shown, highlights),
                            None => StyledText::new(shown)
                                .with_highlights(highlights)
                                .into_any_element(),
                        }),
                );
            }
        }
        if let Some(limit) = style.max_width {
            content = div()
                .flex()
                .max_w(style.fraction())
                .child(content.max_w(limit));
        }
        if !fresh {
            return div().flex().child(
                shell
                    .max_w(style.fraction())
                    .child(content.max_w(relative(1.))),
            );
        }
        let inner = size.clone();
        // Measure a fixed-width copy of the full row inside the moving clip.
        let body = div()
            .flex()
            .when(measuring, |el| el.w(px(layout.row)))
            .child(content)
            .on_children_prepainted(move |bounds, window, _| {
                let measured = bounds[0].size;
                let mut layout = inner.get();
                let next_width = layout.width.measure(
                    ms,
                    measured.width.into(),
                    if responding { 340. } else { 280. },
                    if responding {
                        [0.42, 0., 0.2, 1.]
                    } else {
                        [0.25, 0.6, 0.25, 1.]
                    },
                );
                let next_height = layout.height.measure(
                    ms,
                    measured.height.into(),
                    if responding { 200. } else { 240. },
                    EASE_OUT,
                );
                if next_width
                    || next_height
                    || width != layout.width.target
                    || height != layout.height.target
                    || answer.is_some_and(|age| age < 335.)
                {
                    window.request_animation_frame();
                }
                inner.set(layout);
            });
        div()
            .w_full()
            .on_children_prepainted(move |bounds, window, _| {
                let mut layout = size.get();
                let row = f32::from(bounds[0].size.width);
                if layout.row != row {
                    layout.row = row;
                    size.set(layout);
                    window.request_animation_frame();
                }
            })
            .child(div().w_full().child(shell.child(body)))
    }
}

/// An animated answer for custom chat rows. Keep its ID and ancestor IDs
/// stable from the pending state through the last saved version.
#[derive(IntoElement)]
pub struct AgentReply {
    id: ElementId,
    text: Option<SharedString>,
    theme: Theme,
    style: BubbleStyle,
    fresh: bool,
    streaming: bool,
    renderer: Option<RenderAnswer>,
}

impl AgentReply {
    /// Pass None while waiting for the first token. History is shown immediately.
    pub fn new(id: impl Into<ElementId>, text: Option<SharedString>) -> Self {
        Self {
            id: id.into(),
            text,
            theme: Theme::default(),
            style: BubbleStyle::default(),
            fresh: false,
            streaming: false,
            renderer: None,
        }
    }
    /// Sampled on mount. Enable thinking, typing and growth for a new reply,
    /// including one whose first poll already contains text.
    pub fn fresh(mut self, fresh: bool) -> Self {
        self.fresh = fresh;
        self
    }
    /// Switch off when the final text arrives to finish pacing the suffix.
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
    pub fn style(mut self, style: BubbleStyle) -> Self {
        self.style = style;
        self
    }
    /// Customize the paced answer, preserving byte ranges as for [StreamText::render_with_fades].
    pub fn render_with_fades<E: IntoElement>(
        mut self,
        render: impl FnOnce(SharedString, Vec<(Range<usize>, HighlightStyle)>) -> E + 'static,
    ) -> Self {
        self.renderer = Some(Box::new(move |s, r| render(s, r).into_any_element()));
        self
    }
    fn render_at(self, now: Instant, window: &mut Window, cx: &mut App) -> AnyElement {
        window.with_id(self.id.clone(), |w| {
            let state = w.use_keyed_state("entry", cx, |_, _| TurnMotion {
                start: self.fresh.then_some(now),
                ..Default::default()
            });
            state.update(cx, |s, cx| s.reply(self, now, w, cx))
        })
    }
}

impl RenderOnce for AgentReply {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.render_at(Instant::now(), window, cx)
    }
}

impl TurnMotion {
    fn reply(
        &mut self,
        reply: AgentReply,
        now: Instant,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let reduced = cx.reduce_motion();
        if reduced {
            self.start = None;
        }
        let fresh = self.start.is_some();
        let text = reply.text;
        let start = self
            .start
            .unwrap_or_else(|| *self.pending_since.get_or_insert(now));
        let ms = now.saturating_duration_since(start).as_secs_f32() * 1000.;
        let delay = text
            .as_ref()
            .filter(|_| fresh)
            .and_then(|text| self.typing_elapsed(ms, text));
        let waiting = text.is_none() || delay.is_some();
        if waiting && !reduced {
            window.request_animation_frame();
        }
        let frame = ReplyFrame {
            renderer: reply.renderer,
            style: reply.style,
            thinking_label: crate::LabelKey::Thinking.text(cx),
            responding_label: crate::LabelKey::Responding.text(cx),
            t: reply.theme,
            ms,
            fresh,
            animate: !reduced,
            size: self.size.clone(),
            typing: self
                .typing
                .map(|(at, _)| ms - at)
                .filter(|time| *time >= 0. && fresh),
        };
        StreamText::new(
            "answer",
            if waiting {
                SharedString::default()
            } else {
                text.unwrap_or_default()
            },
        )
        .streaming(reply.streaming)
        .instant(!fresh)
        .options(StreamOptions {
            max_lag: 430,
            finish_lag: 340,
            fade: 320,
            ..Default::default()
        })
        // Descendant elements are laid out after with_id has returned.
        // Scope custom renderer state to the same reply during layout too.
        .render_with_fades(move |s, ranges| frame.render(s, ranges).id(reply.id))
        .render_at(now, window, cx)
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
            ..Default::default()
        });
        let reduced = cx.reduce_motion();
        let (progress, height, body) = state.update(cx, |s, cx| {
            if reduced {
                s.start = None;
            }
            let fresh = s.start.is_some();
            let ms = s.start.map_or(0., |start| {
                self.now.saturating_duration_since(start).as_secs_f32() * 1000.
            });
            let progress = if fresh && !self.tail_motion {
                lift(ms)
            } else {
                1.
            };
            let body = match self.body {
                ChatBody::Custom(content) => content,
                ChatBody::Reply(text, streaming) => s.reply(
                    AgentReply::new("answer", text)
                        .streaming(streaming)
                        .theme(self.theme)
                        .style(self.style),
                    self.now,
                    window,
                    cx,
                ),
                ChatBody::Prompt { .. } => unreachable!(),
            };
            (progress, s.height, body)
        });
        let row = div().flex().flex_col().w_full();
        let content = div().flex_none().w_full().pt(px(self.gap)).child(body);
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

impl Follow {
    fn update_unread(
        &mut self,
        rows: &[(ElementId, bool)],
        fresh: usize,
        following: bool,
    ) -> usize {
        if following {
            self.unread.clear();
        } else if self.rows != rows {
            // A reply can precede an already queued prompt. Count its ID once,
            // without depending on an earlier reply to serve as a sentinel.
            let mut next = HashSet::new();
            for (i, (id, reply)) in rows.iter().enumerate() {
                if *reply && (i >= fresh || self.unread.contains(id)) {
                    next.insert(id.clone());
                }
            }
            self.unread = next;
        }
        self.unread.len()
    }
}

// Forward layout unchanged. Offsets affect the entire row, including hitboxes,
// without participating in the log's overflow calculations.
struct AnchorRow {
    row: AnyElement,
    layout: Option<Rc<std::cell::Cell<Option<gpui::LayoutId>>>>,
    slide: Option<(Rc<Slide>, f32)>,
}

impl gpui::Element for AnchorRow {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        let id = self.row.request_layout(window, cx);
        if let Some(layout) = &self.layout {
            layout.set(Some(id));
        }
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: ChatBounds,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let dy = self.slide.as_ref().map_or(px(0.), |(slide, rest)| {
            slide.offset(bounds, window.content_mask().bounds, *rest)
        });
        window.with_element_offset(point(px(0.), dy), |window| self.row.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: ChatBounds,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.row.paint(window, cx);
    }
}

fn anchor_offset(top: f32, height: f32, fraction: f32, max: f32) -> f32 {
    -(top + height * fraction).clamp(0., max)
}

/// A bounded, bottom-following chat log. IDs must be unique across prompts and
/// turns. A turn can be any element, including an AgentRun or approval buttons.
/// Observe the composer TextareaState in the owner to refresh its disabled state.
#[derive(IntoElement)]
pub struct AgentChat {
    id: ElementId,
    theme: Theme,
    tail_motion: bool,
    flight_target: Option<ElementId>,
    form_fill: Option<gpui::Hsla>,
    rows: Vec<(ElementId, bool)>,
    children: Vec<ChatBody>,
    history_len: usize,
    handle: Option<ChatScrollHandle>,
    composer: Option<ChatComposer>,
    style: ChatStyle,
    composer_style: ComposerStyle,
    composer_appearance: ComposerAppearance,
    leading: Option<AnyElement>,
    before: Vec<AnyElement>,
    observer: Option<BoundsObserver>,
    stop: Option<Button>,
    sending: bool,
    height: f32,
}

impl AgentChat {
    pub fn new(id: impl Into<ElementId>, theme: Theme) -> Self {
        Self {
            id: id.into(),
            theme,
            tail_motion: false,
            flight_target: None,
            form_fill: None,
            rows: vec![],
            children: vec![],
            history_len: 0,
            handle: None,
            composer: None,
            style: Default::default(),
            composer_style: Default::default(),
            composer_appearance: Default::default(),
            leading: None,
            before: vec![],
            observer: None,
            stop: None,
            sending: false,
            height: 480.,
        }
    }
    pub fn style(mut self, style: ChatStyle) -> Self {
        self.style = style;
        self
    }
    pub fn composer_style(mut self, style: ComposerStyle) -> Self {
        self.composer_style = style;
        self
    }
    pub fn composer_appearance(mut self, appearance: ComposerAppearance) -> Self {
        self.composer_appearance = appearance;
        self
    }
    /// Place a control inside the form, before the editor.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }
    /// Append a fixed row below the log, outside the scrollable history.
    pub fn before_composer(mut self, element: impl IntoElement) -> Self {
        self.before.push(element.into_any_element());
        self
    }
    pub fn observe_bounds(mut self, observer: &BoundsObserver) -> Self {
        self.observer = Some(observer.clone());
        self
    }
    pub fn height(mut self, px: f32) -> Self {
        self.height = px;
        self
    }
    /// Treat the first `count` rows (including prompts and metadata) as loaded
    /// history. They enter without reveal, simulated typing or new unread IDs.
    pub fn history_len(mut self, count: usize) -> Self {
        self.history_len = count;
        self
    }
    pub fn scroll_handle(mut self, handle: &ChatScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }
    /// Slide previous rows up once and fade each new row in at its full
    /// height. Group an avatar, heading and bubble in one [Self::turn] to
    /// move them together. The rise uses up to 24px of available bottom
    /// inset so the new row stays inside the log mask. With no room below
    /// it the row only fades. Defaults to the original height reveal.
    pub fn tail_motion(mut self, enabled: bool) -> Self {
        self.tail_motion = enabled;
        self
    }
    /// Start the flying prompt at the inner form, excluding the leading
    /// slot and outer insets, with the supplied initial background. With
    /// [Self::tail_motion], earlier rows lift in sync with a trailing prompt.
    /// By default the entire composer is the origin.
    pub fn flight_from_form(mut self, background: gpui::Hsla) -> Self {
        self.form_fill = Some(background);
        self
    }

    /// On the render after submission, identify the [Self::user] row for
    /// the flight, even if the text changed or another turn follows it.
    /// Without a target the latest matching new prompt receives the flight.
    pub fn flight_target(mut self, id: impl Into<ElementId>) -> Self {
        self.flight_target = Some(id.into());
        self
    }
    fn landing_index(&self, fresh: usize, text: &str) -> Option<usize> {
        if let Some(target) = &self.flight_target {
            return self
                .rows
                .iter()
                .position(|(id, _)| id == target)
                .filter(|&i| matches!(self.children[i], ChatBody::Prompt { .. }));
        }
        (fresh..self.rows.len()).rev().find(|&i|
            matches!(&self.children[i], ChatBody::Prompt { text: message, .. } if message.trim() == text.trim()))
    }
    fn row(mut self, id: ElementId, body: ChatBody, reply: bool) -> Self {
        self.rows.push((id, reply));
        self.children.push(body);
        self
    }
    pub fn user(
        self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        queued: bool,
    ) -> Self {
        self.user_group(id, text, queued, None, None)
    }

    /// A user prompt with optional elements above and below its bubble.
    /// The entire group is one row for scrolling, arrival and measurement.
    /// Include any desired spacing in the extra elements. Only the bubble
    /// is the destination of a send flight.
    pub fn user_group(
        self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        queued: bool,
        before: Option<AnyElement>,
        after: Option<AnyElement>,
    ) -> Self {
        self.row(
            id.into(),
            ChatBody::Prompt {
                text: text.into(),
                queued,
                before,
                after,
            },
            false,
        )
    }
    /// A non-reply row such as an actor header, timestamp or approval.
    pub fn metadata(self, id: impl Into<ElementId>, body: impl IntoElement) -> Self {
        self.row(id.into(), ChatBody::Custom(body.into_any_element()), false)
    }

    /// A custom agent reply. Counts as one unread reply while detached.
    pub fn turn(self, id: impl Into<ElementId>, body: impl IntoElement) -> Self {
        self.row(id.into(), ChatBody::Custom(body.into_any_element()), true)
    }
    /// Pass None while waiting for the first token. Leave the ID unchanged.
    pub fn reply(
        self,
        id: impl Into<ElementId>,
        text: Option<SharedString>,
        streaming: bool,
    ) -> Self {
        self.row(id.into(), ChatBody::Reply(text, streaming), true)
    }
    /// Enter sends, Shift+Enter inserts a newline. The callback owns submission
    /// and can restore the cleared draft if the request fails. The chat handles
    /// Enter directly and never submits while the editor reports a marked range.
    ///
    /// ```compile_fail
    /// use charlotte_gpui::{InputState, labs::AgentChat};
    /// fn wrong(chat: AgentChat, editor: &gpui::Entity<InputState>) {
    ///     chat.composer(editor, |_, _, _| {});
    /// }
    /// ```
    pub fn composer(
        mut self,
        draft: &Entity<TextareaState>,
        send: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.composer = Some(ChatComposer::new("composer", draft, send).theme(self.theme));
        self
    }
    /// Stopping and enqueueing remain independent.
    pub fn on_stop(mut self, stop: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.stop = Some(ChatComposer::stop_button(stop));
        self
    }
    /// Lock both click and Enter submission independently of builder order.
    pub fn sending(mut self, sending: bool) -> Self {
        self.sending = sending;
        self
    }
}

impl RenderOnce for AgentChat {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.render_at(Instant::now(), window, cx)
    }
}

impl AgentChat {
    fn render_at(mut self, now: Instant, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Follow::default());
        let reduced = cx.reduce_motion();
        let (scroll, anchor, count, fresh, flight, returning) = state.update(cx, |s, _| {
            let scroll = s.scroll.clone();
            let distance = f32::from(scroll.max_offset().y + scroll.offset().y);
            let (ix, dy) = scroll.logical_scroll_top();
            let anchor = s.rows.get(ix).and_then(|(id, _)| {
                let i = self.rows.iter().position(|(next, _)| next == id)?;
                let h = f32::from(scroll.bounds_for_item(ix)?.size.height);
                Some((i, -f32::from(dy) / h.max(1.), h, px(0.)))
            });
            let fresh = fresh_start(s.initialized, &s.rows, &self.rows, self.history_len);
            s.initialized = true;
            let restored = self
                .handle
                .as_ref()
                .and_then(|handle| handle.resolve(&self.rows));
            let anchor = restored.or(anchor);
            let jump = std::mem::take(&mut s.jump);
            if restored.is_some() {
                s.returning = None;
                s.pending = None;
                s.flight = None;
            }
            if reduced {
                s.flight = None;
                s.pending = None;
            }
            if let Some((text, from)) = &s.pending
                && let Some(i) = self.landing_index(fresh, text)
            {
                s.flight = Some(Flight {
                    id: self.rows[i].0.clone(),
                    defer_replies: !self.tail_motion && self.flight_target.is_none(),
                    form_fill: self.form_fill,
                    start: now,
                    elapsed_ms: 0.,
                    from: *from,
                    destination: Default::default(),
                });
                s.pending = None;
            }
            // All copies of a flight, including the placeholder and the reserved
            // row, must sample the same instant even on a slow frame.
            if let Some(flight) = &mut s.flight {
                flight.elapsed_ms = now.duration_since(flight.start).as_secs_f32() * 1000.;
            }
            s.flight = s.flight.take().filter(|flight| {
                flight.elapsed_ms
                    < if flight.oversized(scroll.bounds()) {
                        150.
                    } else {
                        LANDING
                    }
                    && self.rows.iter().any(|(id, _)| *id == flight.id)
            });
            // Defer mounting the new turn, including its clocks, until landing.
            // A queued prompt never delays the reply already in progress.
            if let Some(flight) = &s.flight
                && flight.defer_replies
                && let Some(i) = self.rows.iter().position(|(id, _)| *id == flight.id)
                && matches!(&self.children[i], ChatBody::Prompt { queued: false, .. })
            {
                self.rows.truncate(i + 1);
                self.children.truncate(i + 1);
            }
            if jump && !following(distance) && !reduced {
                s.returning = Some((
                    now,
                    distance
                        .min(f32::from(scroll.bounds().size.height))
                        .min(1500.),
                ));
            }
            // Keep the jump intent for the last frame, but settle against
            // the post-layout maximum rather than the previous frame's height.
            let jump = jump || anchor.is_none() || s.returning.is_some();
            let returning = s.return_distance(now, reduced);
            if s.returning.is_some() {
                window.request_animation_frame();
            }

            let follow = restored.is_none() && (jump || following(distance));
            // Let small trackpad deltas accumulate across frames. Snapping
            // back on every wheel event would trap readers at the bottom.
            if follow && returning.is_none() && (jump || distance <= 0.) {
                scroll.scroll_to_bottom();
            }
            let count = s.update_unread(&self.rows, fresh, follow);
            s.update_tail(
                &self.rows,
                self.history_len,
                now,
                self.tail_motion && follow && returning.is_none(),
                reduced,
            );
            s.rows.clone_from(&self.rows);
            (
                scroll,
                anchor.filter(|_| !follow),
                count,
                fresh,
                s.flight.clone(),
                returning,
            )
        });
        let t = self.theme;
        let mut overlay = None;
        let mut previous = None;
        let tail = state.read(cx).tail.as_ref();
        if tail.is_some() {
            window.request_animation_frame();
        }
        // While a small trackpad delta is accumulating, inspect the bottom
        // edge before GPUI clamps the offset. Earlier rows can move it too.
        let target = anchor.map(|(i, ..)| i).or_else(|| {
            if returning.is_some() || scroll.offset().y > -scroll.max_offset().y {
                self.rows.len().checked_sub(1)
            } else {
                None
            }
        });
        let layout = target.map(|_| Rc::new(std::cell::Cell::new(None)));
        let rows =
            self.rows
                .into_iter()
                .zip(self.children)
                .enumerate()
                .map(|(i, ((id, _), body))| {
                    let turn = !matches!(&body, ChatBody::Prompt { .. });
                    let slide = tail.and_then(|t| t.rows.get(&id).map(|s| (s.clone(), t.rest)));
                    let mut row = div()
                        .id(id.clone())
                        .when_some(slide.as_ref(), |row, (slide, rest)| {
                            row.opacity(1. - slide.fade * rest)
                        })
                        .flex_none()
                        .w_full()
                        .max_w(self.style.max_width)
                        .when(i == 0, |el| el.mt(gpui::auto()));
                    let gap = match (previous.replace(turn), turn) {
                        (None, _) => 0.,
                        _ if self.style.row_gap.is_some() => self.style.row_gap.unwrap().into(),
                        (Some(true), false) => 24.,
                        (Some(false), false) => 8.,
                        (Some(true), true) => 6.,
                        _ => 16.,
                    };
                    let row = if let ChatBody::Prompt {
                        text,
                        before,
                        after,
                        ..
                    } = body
                    {
                        let mut message = div().flex().justify_end();
                        let mut observer = self.observer.as_ref();
                        if let Some(flight) = flight.as_ref().filter(|f| f.id == id) {
                            window.request_animation_frame();
                            let dest = flight.destination.clone();
                            if flight.oversized(scroll.bounds()) {
                                message = message.opacity((flight.elapsed_ms / 150.).min(1.));
                            } else {
                                // Only the flying layer is visible. Keep the landing
                                // target in layout without reporting it a second time.
                                let flight_copy = flight.clone();
                                let content = text.clone();
                                let watch = observer.take().cloned();
                                let part = Part::Prompt(id.clone());
                                let style = self.style;
                                let composer = self.composer_style;
                                let full = self.tail_motion;
                                let layer = move |viewport| {
                                    let el = flight_copy
                                        .overlay(viewport, content, t, style, composer, full);
                                    measured(el, watch.as_ref(), part)
                                };
                                overlay = Some(if flight.form_fill.is_some() {
                                    // The log has measured the hidden destination by the
                                    // time this sibling prepaints. Use that exact width
                                    // from frame one, even for a very short prompt.
                                    gpui::canvas(
                                        move |bounds, w, cx| {
                                            let mut el = div()
                                                .relative()
                                                .size_full()
                                                .child(layer(bounds))
                                                .into_any_element();
                                            el.prepaint_as_root(
                                                bounds.origin,
                                                bounds.size.map(gpui::AvailableSpace::Definite),
                                                w,
                                                cx,
                                            );
                                            el
                                        },
                                        |_, mut el, w, cx| el.paint(w, cx),
                                    )
                                    .absolute()
                                    .inset_0()
                                    .into_any_element()
                                } else {
                                    layer(scroll.bounds())
                                });
                                // Let the growing prompt row lift the previous transcript.
                                // Its invisible full-size child remains bottom anchored.
                                let reserved = dest.get().map_or(0., |to| {
                                    let height = f32::from(to.size.height) + gap;
                                    let collapse = f32::from(
                                        scroll.bounds().bottom() - flight.from.form.top(),
                                    )
                                    .max(0.);
                                    mix(collapse.min(height), height, flight.progress(to).1)
                                });
                                // The legacy height reveal measures the bubble alone.
                                // Extra content needs its full space throughout the flight.
                                if !self.tail_motion && before.is_none() && after.is_none() {
                                    row = row.flex().flex_col().justify_end().h(px(reserved));
                                }
                                message = message.flex_none().opacity(0.);
                            }
                            message = message.on_children_prepainted(move |bounds, _, _| {
                                dest.set(Some(bounds[0]))
                            });
                        }
                        let bubble = prompt(text, t, self.style);
                        let bubble = measured(bubble, observer, Part::Prompt(id.clone()));
                        let group = div()
                            .w_full()
                            .children(before)
                            .child(
                                message
                                    .when_some(self.style.user.max_width, |el, limit| {
                                        el.max_w(
                                            limit / self.style.user.width_fraction.clamp(0.001, 1.),
                                        )
                                        .ml_auto()
                                    })
                                    .child(bubble),
                            )
                            .children(after);
                        row.child(div().flex_none().pt(px(gap)).child(measured(
                            group,
                            self.observer.as_ref(),
                            Part::PromptGroup(id),
                        )))
                    } else {
                        row.child(ChatTurn {
                            now,
                            style: self.style.agent,
                            // A new row can be inserted before a live turn.
                            // Start its reply clock even outside the legacy suffix.
                            start: (!reduced
                                && (i >= fresh
                                    || slide.as_ref().is_some_and(|(s, _)| s.old_top.is_none())))
                            .then_some(now),
                            tail_motion: self.tail_motion,
                            body,
                            gap,
                            theme: t,
                        })
                    }
                    .into_any_element();
                    let layout = layout.clone().filter(|_| target == Some(i));
                    if layout.is_some() || slide.is_some() {
                        AnchorRow { row, layout, slide }.into_any_element()
                    } else {
                        row
                    }
                });
        let interrupt = state.clone();
        let pointer = state.clone();
        let key = state.clone();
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
            .items_center()
            .px(px(14.))
            .pt_4()
            .pb_3()
            .when_some(self.style.insets, crate::padded)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .on_scroll(move |_, _, cx| interrupt.update(cx, Follow::interrupt))
            .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                pointer.update(cx, Follow::interrupt)
            })
            .on_key_down(move |_, _, cx| key.update(cx, Follow::interrupt))
            .children(rows);
        let previous = scroll.bounds().size;
        let mut viewport = div().relative().flex_1().min_h_0();
        let anchored = anchor.is_some();
        if let Some(layout) = layout {
            let scroll = scroll.clone();
            let bottom = self
                .style
                .insets
                .map_or(window.rem_size() * 0.75, |p| p.bottom);
            // GPUI clamps against this frame's content size when the log
            // prepaints. Set the desired offset before it snapshots that value.
            viewport = viewport.child(
                gpui::canvas(
                    move |bounds, window, _| {
                        let Some(id) = layout.get() else { return };
                        let row = window.layout_bounds(id);
                        if let Some(remaining) = returning {
                            // Follow the current end during the 180 ms jump. The
                            // scroll handle's maximum is still from the last poll.
                            let end = row.bottom() + window.pixel_snap(bottom) - bounds.bottom();
                            scroll.set_offset(point(px(0.), px(remaining) - end));
                            return;
                        }
                        let Some((_, fraction, old_height, gap)) = anchor else {
                            let previous_bottom = target
                                .and_then(|i| scroll.bounds_for_item(i))
                                .map(|r| r.bottom() - scroll.bounds().top());
                            if previous_bottom != Some(row.bottom() - bounds.top()) {
                                scroll.scroll_to_bottom();
                            }
                            return;
                        };
                        // Preserve the pixel inset during streaming, scale on rewrap.
                        let height = if old_height > 0. && previous.width == bounds.size.width {
                            old_height
                        } else {
                            f32::from(row.size.height)
                        };
                        let y = anchor_offset(
                            f32::from(row.top() - bounds.top() - gap),
                            height,
                            fraction,
                            f32::INFINITY,
                        );
                        scroll.set_offset(point(px(0.), px(y)));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        }
        viewport = viewport.child(log).when(self.style.top_fade, |el| {
            el.child(div().absolute().top_0().left_0().w_full().h(px(16.)).bg(
                gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(t.card, 0.),
                    gpui::linear_color_stop(t.card.opacity(0.), 1.),
                ),
            ))
        });
        let viewport_bounds = scroll.bounds();
        if let Some(offset) = self.style.jump.filter(|_| anchored) {
            let jump = state.clone();
            viewport = viewport.child(
                div()
                    .absolute()
                    .bottom(offset.y)
                    .left(offset.x)
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        Button::new("jump")
                            .theme(t)
                            .size(ButtonSize::Sm)
                            .variant(ButtonVariant::Outline)
                            .label(if count == 0 {
                                format!("↓  {}", crate::LabelKey::JumpToLatest.text(cx))
                            } else {
                                format!("↓  {}", crate::LabelKey::NewReplies(count).text(cx))
                            })
                            .on_click(move |_, _, cx| {
                                jump.update(cx, |s, cx| {
                                    s.jump = true;
                                    cx.notify();
                                })
                            }),
                    ),
            );
        } else if !anchored {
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
        if let Some(handle) = self.handle {
            let saved = state.clone();
            if handle.is_landing() && flight.is_none() {
                window.request_animation_frame();
            }
            handle.0.borrow_mut().landing = flight.is_some();

            panel = panel.on_prepaint(move |_, _, cx| {
                let state = saved.read(cx);
                let (ix, dy) = state.scroll.logical_scroll_top();
                if let Some((id, _)) = state.rows.get(ix)
                    && let Some(row) = state.scroll.bounds_for_item(ix)
                {
                    let mut position = ChatPosition::new(
                        id.clone(),
                        -f32::from(dy) / f32::from(row.size.height).max(1.),
                    );
                    position.gap = dy.max(px(0.));
                    handle.0.borrow_mut().current = Some(position);
                }
            });
        }

        panel = panel.children(self.before);
        if let Some(mut composer) = self.composer {
            composer.measure_inner = self.form_fill.is_some();
            composer.stop = self.stop;
            composer.leading = self.leading;
            composer.observer = self.observer;
            let measure = state.clone();
            let submit = move |text: &SharedString, cx: &mut App| {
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
            };
            let measure_bounds = move |form: ChatBounds, field: ChatBounds, cx: &mut App| {
                measure.update(cx, |s, _| s.composer = Some(DraftBounds { form, field }));
            };
            let opacity = flight
                .as_ref()
                .filter(|f| !f.oversized(viewport_bounds))
                .map_or(1., Flight::placeholder);
            panel = panel.child(
                composer
                    .style(self.composer_style)
                    .appearance(self.composer_appearance)
                    .sending(self.sending)
                    .form(opacity, measure_bounds, submit, window, cx),
            );
        }
        panel.children(overlay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thinking_tint_is_optional() {
        let bubble = BubbleStyle::default();
        assert_eq!(bubble.thinking_color(), gpui::Hsla::from(rgb(0xd97853)));
        let muted = Theme::light().muted_foreground;
        assert_eq!(
            BubbleStyle {
                thinking: Some(muted),
                ..bubble
            }
            .thinking_color(),
            muted
        );
    }

    #[test]
    fn tail_motion_and_explicit_landing_are_opt_in() {
        let chat = AgentChat::new("chat", Theme::light())
            .user(1, "sent", false)
            .turn(2, div());
        assert!(!chat.tail_motion);
        assert!(chat.flight_target.is_none());
        assert_eq!(chat.landing_index(2, "sent"), None);
        let chat = chat.tail_motion(true).flight_target(1);
        assert!(chat.tail_motion);
        assert_eq!(chat.landing_index(2, "transformed"), Some(0));
        assert_eq!(chat.flight_target(2).landing_index(0, "sent"), None);
    }

    #[test]
    fn tail_fades_once_and_snaps_when_motion_is_reduced() {
        let start = Instant::now();
        let sample =
            |ms, reduced| tail_rest(start, start + std::time::Duration::from_millis(ms), reduced);
        assert_eq!(sample(0, false), 1.);
        // Duration spring, zero bounce, sampled at the web's frame times.
        for (ms, progress) in [
            (16, 0.09869),
            (40, 0.37991),
            (80, 0.73989),
            (160, 0.96792),
            (240, 0.99674),
        ] {
            let rest = sample(ms, false);
            assert!((1. - rest - progress).abs() < 0.00001);
            assert_eq!(sample(ms, true), 0.);
        }
        assert_eq!(sample(280, false), 0.);
    }

    #[test]
    fn tail_skips_prepends_and_history_and_never_replays_after_interrupt() {
        let mut state = Follow {
            rows: vec![(1.into(), true), (4.into(), true)],
            ..Default::default()
        };
        let now = Instant::now();
        let rows = [
            (0.into(), false),
            (1.into(), true),
            (2.into(), true),
            (3.into(), true),
            (4.into(), true),
        ];
        state.update_tail(&rows, 3, now, true, false);
        let slides = &state.tail.as_ref().unwrap().rows;
        assert!(!slides.contains_key(&0.into()));
        assert!(!slides.contains_key(&2.into()));
        assert!(slides.contains_key(&3.into()));
        state.rows = rows.to_vec();
        state.update_tail(&rows, 0, now, true, true);
        assert!(state.tail.is_none());
        state.update_tail(&rows, 0, now, true, false);
        assert!(state.tail.is_none());
        state.update_tail(&[(4.into(), true), (5.into(), true)], 0, now, false, false);
        assert!(state.tail.is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a Linux display"]
    fn earlier_growth_follows_the_first_frame_inside_the_default_follow_zone() {
        use std::cell::Cell;
        let height = Rc::new(Cell::new(320.));
        let grow = height.clone();
        let tail = Rc::new(Cell::new(None));
        let seen = tail.clone();
        crate::window_tests::run(
            move |_, _| {
                Box::new(move |_, _| {
                    let tail = tail.clone();
                    AgentChat::new("chat", Theme::light())
                        .height(240.)
                        .metadata("history", div().h(px(height.get())))
                        .turn(
                            "tail",
                            gpui::canvas(
                                move |bounds, window, _| {
                                    tail.set(Some((bounds.bottom(), window.content_mask().bounds)));
                                },
                                |_, _, _, _| {},
                            )
                            .w_full()
                            .h(px(84.)),
                        )
                        .into_any_element()
                })
            },
            move |window, cx| {
                let (bottom, viewport) = seen.get().unwrap();
                for delta in [1., 47., 48.] {
                    window.dispatch_event(
                        gpui::PlatformInput::Scroll(gpui::ScrollEvent {
                            position: viewport.center(),
                            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(delta))),
                            ..Default::default()
                        }),
                        cx,
                    );
                    window.refresh();
                    window.draw(cx).clear(cx);
                    assert_eq!(seen.get().unwrap().0, bottom + px(delta));
                    grow.set(grow.get() + 32.);
                    window.refresh();
                    window.draw(cx).clear(cx);
                    // At 48px the reading position stays fixed. The growing
                    // history pushes the tail down by precisely its growth.
                    let expected = if delta < 48. {
                        bottom
                    } else {
                        bottom + px(delta + 32.)
                    };
                    assert_eq!(seen.get().unwrap().0, expected);
                }
            },
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a Linux display"]
    fn tail_paints_whole_rows_on_every_frame_and_follows_earlier_growth() {
        use std::cell::Cell;
        let time = Rc::new(Cell::new(None));
        let clock = time.clone();
        let bounds = Rc::new([Cell::new(None), Cell::new(None)]);
        let seen = bounds.clone();
        crate::window_tests::run(
            move |_, _| {
                let start = Instant::now();
                Box::new(move |window, cx| {
                    let ms = time.get();
                    let mut chat = AgentChat::new("chat", Theme::light())
                        .height(240.)
                        .tail_motion(true)
                        .metadata("history", div().h(px(320.)));
                    for i in 0..=usize::from(ms.is_some()) {
                        let bounds = bounds.clone();
                        let height = if i == 0 && ms > Some(280) { 140. } else { 84. };
                        chat = chat.turn(
                            i,
                            gpui::canvas(
                                move |b, window, _| {
                                    bounds[i].set(Some((b, window.content_mask().bounds)));
                                },
                                |_, _, _, _| {},
                            )
                            .w_full()
                            .h(px(height)),
                        );
                    }
                    chat.render_at(
                        start + std::time::Duration::from_millis(ms.unwrap_or_default()),
                        window,
                        cx,
                    )
                    .into_any_element()
                })
            },
            move |window, cx| {
                let mut old = seen[0].get().unwrap().0;
                let mut new_top = gpui::Pixels::MAX;
                for ms in [0, 16, 40, 80, 280, 300] {
                    if ms == 300 {
                        // A small wheel delta remains in the follow zone. It
                        // must not hide a line when the penultimate row grows.
                        let viewport = seen[1].get().unwrap().1;
                        window.dispatch_event(
                            gpui::PlatformInput::Scroll(gpui::ScrollEvent {
                                position: viewport.center(),
                                delta: gpui::ScrollDelta::Pixels(point(px(0.), px(8.))),
                                ..Default::default()
                            }),
                            cx,
                        );
                        window.refresh();
                        window.draw(cx).clear(cx);
                        assert!(seen[1].get().unwrap().0.top() > new_top);
                    }
                    clock.set(Some(ms));
                    window.refresh();
                    window.draw(cx).clear(cx);
                    let current = seen[0].get().unwrap().0;
                    let (arrived, clip) = seen[1].get().unwrap();
                    assert_eq!(arrived.size.height, px(84.));
                    assert!(arrived.top() >= clip.top() && arrived.bottom() <= clip.bottom());
                    if ms == 0 {
                        assert_eq!(current.top(), old.top());
                    } else if ms < 280 {
                        assert!(current.top() < old.top() && arrived.top() < new_top);
                    } else {
                        assert_eq!(clip.bottom() - arrived.bottom(), px(12.));
                        assert_eq!(arrived.top() - current.bottom(), px(6.));
                    }
                    old = current;
                    new_top = arrived.top();
                }
            },
        );
    }
    #[test]
    fn edits_history_and_reduced_motion_never_replay() {
        let mut p = Pacer::new("old".into(), Instant::now());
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
        let mut p = Pacer::new("".into(), Instant::now());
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
            let mut p = Pacer::new("".into(), Instant::now());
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
        assert_eq!(fresh_start(false, &[], &old, 0), 1);
        assert_eq!(fresh_start(true, &old, &next, 0), 2);
        assert_eq!(fresh_start(true, &next, &next, 0), 4);
        assert_eq!(fresh_start(true, &next, &old, 0), 1);
        let queued = [(1.into(), true), (2.into(), false), (4.into(), false)];
        let activated = [
            (1.into(), true),
            (2.into(), false),
            (3.into(), true),
            (4.into(), false),
        ];
        assert_eq!(fresh_start(true, &queued, &activated, 0), 2);
        assert_eq!(lift(0.), 0.);
        assert_eq!(lift(LANDING), 1.);
    }

    #[test]
    fn chat_typing_waits_for_entry_but_chunks_never_extend_it() {
        let mut turn = TurnMotion {
            start: Some(Instant::now()),
            ..Default::default()
        };
        assert_eq!(turn.typing_elapsed(5., "🙂"), Some(-555.));
        assert_eq!(turn.typing_elapsed(560., "🙂 new chunk"), Some(0.));
        assert_eq!(turn.typing_elapsed(1466., "🙂 new chunk and more"), None);
    }

    #[test]
    fn reply_growth_retargets_from_the_current_size_and_settles() {
        let mut width = Dimension::default();
        assert!(width.measure(0., 120., 280., EASE_OUT));
        assert_eq!(width.at(0.), 120.);
        assert!(width.measure(560., 62., 340., [0.42, 0., 0.2, 1.]));
        let half = width.at(730.);
        assert!((62.0..120.0).contains(&half));
        assert!(width.measure(730., 150., 280., EASE_OUT));
        assert_eq!(width.at(730.), half);
        assert!(!width.measure(810., 150., 280., EASE_OUT));
        assert_eq!(width.at(1010.), 150.);
    }

    #[test]
    fn typing_fill_follows_seed_and_sweep_keyframes() {
        for (ms, radius) in [(0., 4.), (76.8, 19.), (160., 46.), (249.6, 78.)] {
            assert!((fill_radius(ms) - radius).abs() < 0.001);
        }
    }

    #[test]
    fn flight_excludes_controls_and_allows_for_bubble_padding() {
        let bounds = |w, h| ChatBounds::new(point(px(0.), px(0.)), gpui::size(px(w), px(h)));
        let flight = Flight {
            id: 1.into(),
            defer_replies: true,
            form_fill: None,
            elapsed_ms: 0.,
            start: Instant::now(),
            destination: Default::default(),
            from: DraftBounds {
                form: bounds(770., 50.),
                field: bounds(682., 32.),
            },
        };
        assert_eq!(flight.widths(bounds(170., 44.)), (182., 682.));
        assert_eq!(flight.widths(bounds(680., 44.)), (682., 682.));
        flight.destination.set(Some(bounds(620., 361.)));
        assert!(flight.oversized(bounds(894., 360.)));
        assert!(!flight.oversized(bounds(894., 361.)));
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
        let mut state = Follow::default();
        assert_eq!(state.update_unread(&rows, 2, false), 1);
        assert_eq!(state.update_unread(&rows, 4, true), 0);
    }

    #[test]
    fn loaded_history_skips_reveal() {
        let history = [(1.into(), true)];
        assert_eq!(fresh_start(true, &[], &history, 1), 1);
    }
    #[test]
    fn first_reply_after_a_prompt_counts() {
        let mut state = Follow {
            initialized: true,
            rows: vec![(1.into(), false)],
            ..Default::default()
        };
        let chat = AgentChat::new("chat", Theme::light())
            .user(1, "long", false)
            .metadata(2, div())
            .reply(3, None, true);
        let fresh = fresh_start(true, &state.rows, &chat.rows, 0);
        assert_eq!(state.update_unread(&chat.rows, fresh, false), 1);
        state.rows = chat.rows.clone();
        let next = chat.metadata(4, div()).turn(5, div());
        assert_eq!(state.update_unread(&next.rows, 3, false), 2);
        assert_eq!(state.update_unread(&next.rows, 5, true), 0);
    }

    #[test]
    fn finished_jump_uses_new_layout() {
        let start = Instant::now();
        for (elapsed, reduced) in [(180, false), (30, true)] {
            let mut follow = Follow {
                returning: Some((start, 240.)),
                ..Default::default()
            };
            assert_eq!(
                follow.return_distance(start + std::time::Duration::from_millis(elapsed), reduced),
                None
            );
            assert!(follow.returning.is_none());
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod flight_tests;

#[cfg(all(test, target_os = "linux"))]
mod reply_tests;
