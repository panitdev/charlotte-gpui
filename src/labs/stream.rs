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
                chunk.split_inclusive("\n\n").collect::<Vec<_>>(),
                o.burst_fade,
                o.burst_stagger as f32,
            )
        } else {
            let words = chunk
                .split_inclusive(char::is_whitespace)
                .collect::<Vec<_>>();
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

type TextRenderer = Box<dyn FnOnce(SharedString) -> AnyElement>;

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
        self.renderer = Some(Box::new(move |s| render(s).into_any_element()));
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
            if p.shown < p.source.len() || (!p.fades.is_empty() && self.renderer.is_none()) {
                window.request_animation_frame();
            }
            let shown = if p.shown == p.source.len() {
                p.source.clone()
            } else {
                SharedString::from(p.source[..p.shown].to_owned())
            };
            if let Some(render) = self.renderer {
                return render(shown);
            }
            StyledText::new(shown)
                .with_highlights(p.fades.iter().map(|f| {
                    (
                        f.bytes.clone(),
                        HighlightStyle {
                            fade_out: Some(1. - motion::ease((now - f.start) / f.duration)),
                            ..Default::default()
                        },
                    )
                }))
                .into_any_element()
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

impl RenderOnce for AgentStep {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state("mode", cx, |_, _| AgentThinkingMode::Collapsed);
        let mode = self.mode.unwrap_or(*state.read(cx));
        let expanded = mode != AgentThinkingMode::Collapsed;
        let toggle = Button::new("disclosure")
            .theme(self.theme)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Xs)
            .label(format!(
                "{}  {}",
                if expanded { "⌄" } else { "›" },
                self.title
            ))
            .on_click(move |_, window, cx| {
                let next = mode.toggle();
                if self.mode.is_none() {
                    state.update(cx, |mode, cx| {
                        *mode = next;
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
            .child(toggle)
            .when(expanded, |el| {
                let body = div()
                    .w_full()
                    .pl(px(22.))
                    .line_height(px(22.))
                    .text_color(self.theme.muted_foreground)
                    .child(div().w_full().flex_none().child(self.body));
                if mode == AgentThinkingMode::Peek {
                    let handle = ScrollHandle::new();
                    handle.scroll_to_bottom();
                    el.child(
                        body.max_h(px(22. * self.lines as f32))
                            .id("peek")
                            .overflow_hidden()
                            .track_scroll(&handle),
                    )
                } else {
                    el.child(body)
                }
            })
    }
}

/// A timeline. Each row gets its own ID scope so inserts and tool resolutions
/// preserve independent folds and ongoing text reveals.
#[derive(IntoElement)]
pub struct AgentRun {
    id: ElementId,
    theme: Theme,
    rows: Vec<(ElementId, Option<AgentStepState>, AnyElement)>,
    tail: Option<AnyElement>,
}

impl AgentRun {
    pub fn new(id: impl Into<ElementId>, theme: Theme) -> Self {
        Self {
            id: id.into(),
            theme,
            rows: Vec::new(),
            tail: None,
        }
    }
    pub fn message(mut self, id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        self.rows
            .push((id.into(), None, content.into_any_element()));
        self
    }
    pub fn thinking(self, id: impl Into<ElementId>, mut step: AgentStep) -> Self {
        step.theme = self.theme;
        self.message(id, step)
    }
    pub fn tool(
        mut self,
        id: impl Into<ElementId>,
        status: AgentStepState,
        mut step: AgentStep,
    ) -> Self {
        step.theme = self.theme;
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
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let t = self.theme;
        let len = self.rows.len();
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
                        let line = i + 1 < len || self.tail.is_some();
                        let rail = div()
                            .w(px(32.))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .items_center()
                            .when_some(status, |el, status| {
                                let (symbol, label, color) = match status {
                                    AgentStepState::Pending => ("○", "Pending", t.muted_foreground),
                                    AgentStepState::Running => ("…", "Running", t.foreground),
                                    AgentStepState::Success => ("✓", "Success", t.foreground),
                                    AgentStepState::Error => ("!", "Error", t.destructive),
                                };
                                el.child(
                                    div()
                                        .size(px(32.))
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_full()
                                        .border_1()
                                        .border_color(color)
                                        .text_color(color)
                                        .id("status")
                                        .aria_label(label)
                                        .child(symbol),
                                )
                            })
                            .when(line || status.is_none(), |el| {
                                el.child(div().flex_1().w(px(2.)).bg(t.border))
                            });
                        div().id(id).flex().gap_4().child(rail).child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .when(line, |el| el.pb_6())
                                .child(content),
                        )
                    }),
            )
            .children(self.tail)
    }
}

#[derive(Default)]
struct Follow {
    scroll: ScrollHandle,
    rows: Vec<(ElementId, bool)>,
    last_read: Option<ElementId>,
    jump: bool,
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
    children: Vec<AnyElement>,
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
    fn row(mut self, id: ElementId, reply: bool, body: impl IntoElement) -> Self {
        self.rows.push((id.clone(), reply));
        self.children.push(
            div()
                .id(id)
                .flex_none()
                .w_full()
                .py_2()
                .child(body)
                .into_any_element(),
        );
        self
    }
    pub fn user(
        self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        queued: bool,
    ) -> Self {
        let bubble = div()
            .max_w(relative(0.86))
            .rounded(px(24.))
            .px_4()
            .py_3()
            .bg(gpui::Hsla::from(rgb(0x4098ef)).opacity(0.32))
            .when(queued, |el| el.opacity(0.55))
            .child(text.into());
        self.row(id.into(), false, div().flex().justify_end().child(bubble))
    }
    pub fn turn(self, id: impl Into<ElementId>, body: impl IntoElement) -> Self {
        self.row(id.into(), true, body)
    }
    /// Pass None while waiting for the first token. Leave the ID unchanged.
    pub fn reply(
        self,
        id: impl Into<ElementId>,
        text: Option<SharedString>,
        streaming: bool,
    ) -> Self {
        let t = self.theme;
        let body = div()
            .max_w(relative(0.86))
            .rounded(px(24.))
            .px_4()
            .py_3()
            .bg(t.muted)
            .when(text.is_none(), |el| {
                el.child(div().text_color(t.muted_foreground).child("•••  Thinking"))
            })
            .child(
                StreamText::new("answer", text.unwrap_or_default())
                    .streaming(streaming)
                    .options(StreamOptions {
                        max_lag: 430,
                        finish_lag: 340,
                        fade: 320,
                        ..Default::default()
                    }),
            );
        self.turn(id, div().flex().child(body))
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
        let (scroll, anchor, count) = state.update(cx, |s, _| {
            let scroll = s.scroll.clone();
            let distance = f32::from(scroll.max_offset().y + scroll.offset().y);
            let (ix, dy) = scroll.logical_scroll_top();
            let anchor = s.rows.get(ix).and_then(|(id, _)| {
                let i = self.rows.iter().position(|(next, _)| next == id)?;
                let h = f32::from(scroll.bounds_for_item(ix)?.size.height);
                Some((i, -f32::from(dy) / h.max(1.), h))
            });
            let jump = std::mem::take(&mut s.jump) || anchor.is_none();
            let follow = jump || following(distance);
            if follow {
                // Let small trackpad deltas accumulate across frames. Snapping
                // back on every wheel event would trap readers at the bottom.
                if jump || distance <= 0. {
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
            s.rows = self.rows;
            (scroll, anchor.filter(|_| !follow), count)
        });
        let t = self.theme;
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
            .children(self.children);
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
                if (max != scroll.max_offset().y || previous != scroll.bounds().size)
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
            let editor = Textarea::new("draft", &draft).theme(t);
            let submit = Rc::new(move |window: &mut Window, cx: &mut App| {
                let text = draft.read(cx).value(cx);
                if sending || text.trim().is_empty() || draft.read(cx).is_composing(cx) {
                    return;
                }
                draft.update(cx, |s, cx| s.set_value("", window, cx));
                state.update(cx, |s, cx| {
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
        panel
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
