//! Local sample data based on Charlotte's SortAndSelect story.
use charlotte_gpui::{
    AlertDialog, Button, ButtonSize, ButtonVariant, CellAlign, CheckState, Checkbox, ControlSize,
    Dialog, DialogHandle, DialogStyle, DropdownMenu, Input, InputState, Label, MenuRow, MenuStyle,
    OverlayStack, Select, SortDirection, Switch, Table, TableColumn, TableRow, Theme,
};
use gpui::{
    Context, Entity, FocusHandle, Focusable, FontWeight, SharedString, Window, div, prelude::*, px,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Agent,
    Tokens,
}

struct Run {
    id: usize,
    agent: SharedString,
    status: SharedString,
    tokens: usize,
    selected: bool,
    menu: FocusHandle,
}

pub struct Overlays {
    pub theme: Theme,
    stack: OverlayStack,
    add: FocusHandle,
    rows: Vec<Run>,
    next_id: usize,
    order: (Column, SortDirection),
    loading: bool,
}

// The dialog owns this entity for its entire lifetime, including sheet changes.
struct RunForm {
    stack: OverlayStack,
    theme: Theme,
    agent: Entity<InputState>,
    status: SharedString,
    status_focus: FocusHandle,
}

impl Render for RunForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.status.clone();
        let muted = self.theme.muted;
        let glyph = match self.status.as_ref() {
            "Done" => "✓",
            "Failed" => "!",
            _ => "◷",
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Input::new("agent", &self.agent)
                    .theme(self.theme)
                    .label("Agent"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        Label::new("status-label")
                            .for_control(&self.status_focus)
                            .child("Status"),
                    )
                    .child(
                        Select::new("status", self.stack.clone())
                            .theme(self.theme)
                            .track_focus(&self.status_focus)
                            .aria_label("Status")
                            .style(MenuStyle {
                                row_height: Some(px(40.)),
                                text_weight: Some(FontWeight::MEDIUM),
                                indicator_size: Some(px(16.)),
                                ..Default::default()
                            })
                            .trigger_with(move |open| {
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .p_2()
                                    .rounded_md()
                                    .bg(muted)
                                    .child(glyph)
                                    .child(status)
                                    .child(div().ml_auto().child(if open { "▴" } else { "▾" }))
                            })
                            .option_row("Running", MenuRow::new("Running").leading(|| "◷"))
                            .option_row("Done", MenuRow::new("Done").leading(|| "✓"))
                            .option_row("Failed", MenuRow::new("Failed").leading(|| "!"))
                            .value(self.status.clone())
                            .on_change(cx.processor(|this, status, _, cx| {
                                this.status = status;
                                cx.notify();
                            })),
                    ),
            )
    }
}

fn after_removal(index: usize, remaining: usize) -> Option<usize> {
    remaining.checked_sub(1).map(|last| last.min(index))
}

impl Overlays {
    pub fn new(stack: OverlayStack, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let rows: Vec<_> = [
            ("planner", "Done", 18_204),
            ("coder", "Done", 96_512),
            ("reviewer", "Failed", 7_340),
            ("coder", "Running", 41_009),
            ("tester", "Done", 12_880),
        ]
        .into_iter()
        .enumerate()
        .map(|(id, (agent, status, tokens))| Run {
            id,
            agent: agent.into(),
            status: status.into(),
            tokens,
            selected: id == 1,
            menu: cx.focus_handle().tab_stop(true),
        })
        .collect();
        let mut this = Self {
            theme: Theme::light(),
            stack,
            add: cx.focus_handle().tab_stop(true),
            next_id: rows.len(),
            rows,
            order: (Column::Tokens, SortDirection::Descending),
            loading: false,
        };
        this.sort();
        this
    }

    fn sort(&mut self) {
        let (column, direction) = self.order;
        self.rows.sort_by(|a, b| {
            let cmp = match column {
                Column::Agent => a.agent.as_ref().cmp(b.agent.as_ref()),
                Column::Tokens => a.tokens.cmp(&b.tokens),
            };
            match direction {
                SortDirection::Descending => cmp.reverse(),
                SortDirection::Ascending => cmp,
            }
        });
    }

    fn heading(&self, label: &'static str, column: Column, cx: &Context<Self>) -> TableColumn {
        TableColumn::new(label).sortable(
            (column == self.order.0).then_some(self.order.1),
            cx.processor(move |this, direction, _, cx| {
                this.order = (column, direction);
                this.sort();
                cx.notify();
            }),
        )
    }

    fn add_run(&self, window: &mut Window, cx: &mut Context<Self>) {
        let agent = cx.new(|cx| {
            InputState::builder()
                .placeholder("Untitled")
                .build(window, cx)
        });
        let focus = agent.read(cx).focus_handle(cx);
        let form = cx.new(|cx| {
            cx.observe(&agent, |_, _, cx| cx.notify()).detach();
            RunForm {
                stack: self.stack.clone(),
                theme: self.theme,
                agent,
                status: "Running".into(),
                status_focus: cx.focus_handle().tab_stop(true),
            }
        });
        let view = cx.weak_entity();
        let body = form.clone();
        let dialog = DialogHandle::default();
        let reveal = dialog.clone();
        Dialog::new("Add run")
            .corner_radius(px(32.))
            .squircle(true)
            .controlled(&dialog)
            .style(DialogStyle {
                width: Some(px(480.)),
                sheet_below: px(720.),
                heading_gap: Some(px(4.)),
                footer_gap: Some(px(12.)),
                ..Default::default()
            })
            .heading(|_, _| {
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Add run")
            })
            .theme(self.theme)
            .description("Add a sample record to this session.")
            .initial_focus(&focus)
            .body(move |_, _| reveal.reveal_on_focus(&focus, body.clone()))
            .confirm("Add run", move |window, cx| {
                let draft = form.read(cx);
                let agent = draft.agent.read(cx).value(cx);
                let status = draft.status.clone();
                let view = view.clone();
                dialog.set_busy(true, window);
                dialog.set_error(None, window);
                let dialog = dialog.clone();
                window
                    .spawn(cx, async move |cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(600))
                            .await;
                        let _ = cx.update(|window, cx| {
                            dialog.set_busy(false, window);
                            if agent.trim().is_empty() {
                                dialog.set_error(
                                    Some("Enter an agent name and try again.".into()),
                                    window,
                                );
                                return;
                            }
                            dialog.close(window, cx);
                            let _ = view.update(cx, |this, cx| {
                                this.rows.push(Run {
                                    id: this.next_id,
                                    agent,
                                    status,
                                    tokens: 0,
                                    selected: false,
                                    menu: cx.focus_handle().tab_stop(true),
                                });
                                this.next_id += 1;
                                this.sort();
                                cx.notify();
                            });
                        });
                    })
                    .detach();
            })
            .open(&self.stack, self.add.clone(), window, cx);
    }

    fn row(&self, run: &Run, cx: &Context<Self>) -> TableRow {
        let t = self.theme;
        let id = run.id;
        let stack = self.stack.clone();
        let view = cx.weak_entity();
        let restore = run.menu.clone();
        let agent = run.agent.clone();
        let mut menu = DropdownMenu::new(("actions", id), stack.clone())
            .track_focus(&restore)
            .theme(t)
            .style(MenuStyle {
                min_width: Some(px(200.)),
                max_width: Some(px(320.)),
                align_end: true,
                defer_pointer_highlight: true,
                indicator_color: Some(t.muted_foreground),
                ..Default::default()
            })
            .label("Actions")
            .aria_label(format!("Actions for {} run", run.agent))
            .size(ButtonSize::Xs)
            .variant(ButtonVariant::Ghost)
            .group_label("Set status");
        for status in ["Running", "Done", "Failed"] {
            let owner = view.clone();
            menu = menu.radio_item(
                MenuRow::new(status),
                run.status.as_ref() == status,
                move |_, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        if let Some(run) = this.rows.iter_mut().find(|r| r.id == id) {
                            run.status = status.into();
                            cx.notify();
                        }
                    });
                },
            );
        }
        let owner = view.clone();
        let menu = menu
            .group_label("Actions")
            .checkbox_item(
                MenuRow::new("Selected").secondary("Table"),
                run.selected,
                move |_, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        if let Some(run) = this.rows.iter_mut().find(|r| r.id == id) {
                            run.selected = !run.selected;
                            cx.notify();
                        }
                    });
                },
            )
            .item("Delete run", move |window, cx| {
                let view = view.clone();
                AlertDialog::new(format!("Delete the {agent} run?"))
                    .theme(t)
                    .description("This removes the record from this session.")
                    .destructive(true)
                    .confirm("Delete", move |window, cx| {
                        let _ = view.update(cx, |this, cx| {
                            if let Some(index) = this.rows.iter().position(|row| row.id == id) {
                                this.rows.remove(index);
                                // Cancel restores the original trigger. Only confirmation
                                // replaces it with the next row, previous row or Add button.
                                let target = after_removal(index, this.rows.len())
                                    .map(|i| &this.rows[i].menu)
                                    .unwrap_or(&this.add);
                                target.focus(window, cx);
                                cx.notify();
                            }
                        });
                    })
                    .open(&stack, restore.clone(), window, cx);
            });
        TableRow::new(id)
            .selected(run.selected)
            .cell(
                Checkbox::new(("select", id))
                    .theme(t)
                    .size(ControlSize::Sm)
                    .aria_label(format!("Select {} run", run.agent))
                    .checked(run.selected)
                    .on_change(cx.processor(move |this, checked, _, cx| {
                        if let Some(run) = this.rows.iter_mut().find(|r| r.id == id) {
                            run.selected = checked == CheckState::Checked;
                            cx.notify();
                        }
                    })),
            )
            .cell(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(run.agent.clone()),
            )
            .cell(
                div()
                    .text_color(t.muted_foreground)
                    .child(run.status.clone()),
            )
            .cell(run.tokens.to_string())
            .actions(menu)
    }
}

impl Render for Overlays {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let selected = self.rows.iter().filter(|r| r.selected).count();
        let all = match selected {
            0 => CheckState::Unchecked,
            n if n == self.rows.len() => CheckState::Checked,
            _ => CheckState::Indeterminate,
        };
        let header = Checkbox::new("all")
            .theme(t)
            .aria_label("Select all runs")
            .size(ControlSize::Sm)
            .checked(all)
            .disabled(self.rows.is_empty() || self.loading)
            .on_change(cx.processor(|this, state, _, cx| {
                for run in &mut this.rows {
                    run.selected = state == CheckState::Checked;
                }
                cx.notify();
            }));
        let table = Table::new("runs")
            .theme(t)
            .column(TableColumn::new("Select").width(px(54.)).header(header))
            .column(self.heading("Agent", Column::Agent, cx))
            .column(TableColumn::new("Status"))
            .column(
                self.heading("Tokens", Column::Tokens, cx)
                    .align(CellAlign::End)
                    .width(px(105.)),
            )
            .column(
                TableColumn::new("Actions")
                    .width(px(128.))
                    .align(CellAlign::End)
                    .header(div()),
            )
            .rows(self.rows.iter().map(|run| self.row(run, cx)))
            .empty("No runs yet. Add a run to get started.")
            .loading(self.loading)
            .caption(if self.loading {
                "Loading runs…".to_string()
            } else {
                format!("{} runs · {selected} selected", self.rows.len())
            });
        div()
            .mt_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .mr_auto()
                            .child("Agent runs"),
                    )
                    .child(
                        Switch::new("show-loading")
                            .theme(t)
                            .label("Loading")
                            .size(ControlSize::Sm)
                            .checked(self.loading)
                            .on_change(cx.processor(|this, loading, _, cx| {
                                this.loading = loading;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("add-run")
                            .theme(t)
                            .size(ButtonSize::Sm)
                            .label("Add run")
                            .track_focus(&self.add)
                            .disabled(self.loading)
                            .on_click(cx.listener(|this, _, window, cx| this.add_run(window, cx))),
                    ),
            )
            .child(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletion_prefers_next_row_then_previous_then_add_button() {
        assert_eq!(after_removal(1, 3), Some(1));
        assert_eq!(after_removal(3, 3), Some(2));
        assert_eq!(after_removal(0, 0), None);
    }
}
