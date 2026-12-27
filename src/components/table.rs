//! Controlled table for small datasets. The app orders the rows and owns
//! selection. Keep row IDs tied to records even when the order changes.
use crate::{Theme, theme};
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, Pixels, Role, SharedString, Window, div,
    prelude::*, px, relative,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum TableVariant {
    #[default]
    Framed,
    Plain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum TableDensity {
    Compact,
    #[default]
    Default,
    Comfortable,
}

impl TableDensity {
    fn heights(self) -> (f32, f32) {
        match self {
            Self::Compact => (32., 36.),
            Self::Default => (36., 44.),
            Self::Comfortable => (36., 56.),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellAlign {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

impl SortDirection {
    fn next(current: Option<Self>) -> Self {
        match current {
            Some(Self::Ascending) => Self::Descending,
            _ => Self::Ascending,
        }
    }
}

type Sort = Box<dyn Fn(SortDirection, &mut Window, &mut App)>;

/// Flexible columns share spare width. A fixed width includes the cell padding.
pub struct TableColumn {
    label: SharedString,
    header: Option<AnyElement>,
    width: Option<Pixels>,
    align: CellAlign,
    direction: Option<SortDirection>,
    sort: Option<Sort>,
}

impl TableColumn {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            header: None,
            width: None,
            align: CellAlign::Start,
            direction: None,
            sort: None,
        }
    }

    pub fn header(mut self, content: impl IntoElement) -> Self {
        self.header = Some(content.into_any_element());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn align(mut self, align: CellAlign) -> Self {
        self.align = align;
        self
    }

    /// Pass None for an inactive sortable column. Activating it starts ascending.
    pub fn sortable(
        mut self,
        current: Option<SortDirection>,
        on_sort: impl Fn(SortDirection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.direction = current;
        self.sort = Some(Box::new(on_sort));
        self
    }

    fn cell(&self, index: usize, count: usize) -> Div {
        let cell = div()
            .flex()
            .items_center()
            .whitespace_nowrap()
            .min_w_0()
            .pl(px(if index == 0 { 16. } else { 12. }))
            .pr(px(if index + 1 == count { 16. } else { 12. }));
        let cell = match self.width {
            Some(width) => cell.w(width).flex_none(),
            None => cell.flex_1(),
        };
        match self.align {
            CellAlign::Start => cell,
            CellAlign::Center => cell.justify_center(),
            CellAlign::End => cell.justify_end(),
        }
    }

    fn heading(&mut self, index: usize, count: usize, t: Theme, cx: &App) -> impl IntoElement {
        let cell = self
            .cell(index, count)
            .id(index)
            .role(Role::ColumnHeader)
            .aria_column_index(index)
            .aria_label(self.label.clone());
        let content = self
            .header
            .take()
            .unwrap_or_else(|| self.label.clone().into_any_element());
        let Some(sort) = self.sort.take() else {
            return cell.child(content);
        };
        let current = self.direction;
        let (arrow, description) = match current {
            Some(SortDirection::Ascending) => ("↑", crate::LabelKey::SortedAscending.text(cx)),
            Some(SortDirection::Descending) => ("↓", crate::LabelKey::SortedDescending.text(cx)),
            None => ("↕", crate::LabelKey::Unsorted.text(cx)),
        };
        cell.child(
            div()
                .id("sort")
                .role(Role::Button)
                .aria_label(self.label.clone())
                .aria_description(description)
                .tab_index(0)
                .cursor_pointer()
                .flex()
                .items_center()
                .when(self.align == CellAlign::End, |el| el.flex_row_reverse())
                .gap_1()
                .mx(px(-6.))
                .px(px(6.))
                .h(px(28.))
                .rounded(px(theme::RADIUS_SM))
                .when(current.is_some(), |el| el.text_color(t.foreground))
                .hover(move |el| el.bg(t.muted).text_color(t.foreground))
                .focus_visible(move |el| el.shadow(vec![t.focus_ring(false)]))
                .child(content)
                .child(div().text_sm().child(arrow))
                .on_click(move |_, window, cx| sort(SortDirection::next(current), window, cx)),
        )
    }
}

pub struct TableRow {
    id: ElementId,
    cells: Vec<AnyElement>,
    actions: Option<AnyElement>,
    selected: bool,
}

impl TableRow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            cells: vec![],
            actions: None,
            selected: false,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn cell(mut self, content: impl IntoElement) -> Self {
        self.cells.push(content.into_any_element());
        self
    }

    /// Fill the trailing column, showing its controls on hover, focus or selection.
    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }
}

#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    theme: Theme,
    variant: TableVariant,
    density: TableDensity,
    columns: Vec<TableColumn>,
    rows: Vec<TableRow>,
    empty: Option<AnyElement>,
    loading: Option<usize>,
    caption: Option<AnyElement>,
    sticky: Option<Pixels>,
}

impl Table {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            theme: Theme::default(),
            variant: TableVariant::default(),
            density: TableDensity::default(),
            columns: vec![],
            rows: vec![],
            empty: None,
            loading: None,
            caption: None,
            sticky: None,
        }
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn variant(mut self, variant: TableVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn density(mut self, density: TableDensity) -> Self {
        self.density = density;
        self
    }

    /// Cap the scrollable body height while leaving the header visible.
    pub fn sticky_header(mut self, body_height: Pixels) -> Self {
        self.sticky = Some(body_height);
        self
    }

    pub fn column(mut self, column: TableColumn) -> Self {
        self.columns.push(column);
        self
    }

    pub fn row(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub fn empty(mut self, content: impl IntoElement) -> Self {
        self.empty = Some(content.into_any_element());
        self
    }

    pub fn caption(mut self, caption: impl IntoElement) -> Self {
        self.caption = Some(caption.into_any_element());
        self
    }

    /// Replace body rows (including an empty state) with three placeholder rows.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading.then_some(3);
        self
    }

    pub fn loading_rows(mut self, count: usize) -> Self {
        self.loading = Some(count);
        self
    }
}

impl RenderOnce for Table {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = self.theme;
        let border = t.border.opacity(0.6);
        let framed = self.variant == TableVariant::Framed;
        let (head_height, row_height) = self.density.heights();
        let count = self.columns.len();
        let min_width = self
            .columns
            .iter()
            .fold(px(0.), |total, col| total + col.width.unwrap_or(px(104.)));
        let header = div()
            .id("head")
            .role(Role::Row)
            .aria_row_index(0)
            .flex()
            .h(px(head_height))
            .border_b_1()
            .border_color(border)
            .bg(if framed {
                t.card.blend(t.muted.opacity(0.55))
            } else {
                t.background
            })
            .text_xs()
            .text_color(t.muted_foreground)
            .font_weight(FontWeight::MEDIUM)
            .children(
                self.columns
                    .iter_mut()
                    .enumerate()
                    .map(|(index, col)| col.heading(index, count, t, cx)),
            );
        let body = div().id("body").when_some(self.sticky, |body, height| {
            body.max_h(height).overflow_y_scroll()
        });
        let line = |last: bool| {
            div()
                .flex()
                .h(px(row_height))
                .when(!last || !framed, |el| el.border_b_1().border_color(border))
        };
        let body = if let Some(rows) = self.loading {
            body.aria_label(crate::LabelKey::Loading.text(cx))
                .children((0..rows).map(|r| {
                    line(r + 1 == rows).children(self.columns.iter().enumerate().map(|(c, col)| {
                        let width = [0.6, 0.4, 0.8, 0.5][(r + c) % 4];
                        col.cell(c, count).child(
                            div()
                                .w(relative(width))
                                .max_w(px(160.))
                                .h(px(12.))
                                .rounded_full()
                                .bg(t.muted_foreground.opacity(0.15)),
                        )
                    }))
                }))
        } else if self.rows.is_empty() {
            body.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .py_10()
                    .px_4()
                    .child(self.empty.unwrap_or_else(|| {
                        crate::LabelKey::EmptyTable.text(cx).into_any_element()
                    })),
            )
        } else {
            let len = self.rows.len();
            window.with_id(self.id.clone(), |window| {
                body.children(self.rows.into_iter().enumerate().map(|(i, mut row)| {
                    let selected = row.selected;
                    let mut el = line(i + 1 == len)
                        .id(row.id.clone())
                        .role(Role::Row)
                        .aria_row_index(i + 1)
                        .aria_selected(selected)
                        .group("table-row")
                        .when(selected, |el| el.bg(t.muted.opacity(0.7)))
                        .hover(move |el| {
                            el.bg(if selected {
                                t.muted
                            } else {
                                t.muted.opacity(0.4)
                            })
                        });
                    if let Some(actions) = row.actions {
                        let state = window
                            .use_keyed_state((row.id, "row-focus"), cx, |_, cx| cx.focus_handle());
                        let focus = state.read(cx);
                        el = el.track_focus(focus).tab_stop(false);
                        row.cells.push(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .when(!selected && !focus.contains_focused(window, cx), |el| {
                                    el.opacity(0.).group_hover("table-row", |el| el.opacity(1.))
                                })
                                .child(actions)
                                .into_any_element(),
                        );
                    }
                    let mut cells = row.cells.into_iter();
                    el.children(self.columns.iter().enumerate().map(|(index, col)| {
                        col.cell(index, count)
                            .id(index)
                            .role(Role::Cell)
                            .aria_column_index(index)
                            .children(cells.next())
                    }))
                }))
            })
        };
        div()
            .id(self.id)
            .role(Role::Table)
            .aria_column_count(count)
            .w_full()
            .overflow_x_scroll()
            .text_sm()
            .text_color(t.foreground)
            .when(framed, |el| {
                el.bg(t.card)
                    .text_color(t.card_foreground)
                    .border_1()
                    .border_color(border)
                    .rounded(px(theme::RADIUS_XL))
            })
            .child(div().w_full().min_w(min_width).child(header).child(body))
            .when_some(self.caption, |el, caption| {
                el.child(
                    div()
                        .text_color(t.muted_foreground)
                        .when_else(
                            framed,
                            |el| {
                                el.text_xs()
                                    .border_t_1()
                                    .border_color(border)
                                    .px_4()
                                    .py(px(10.))
                            },
                            |el| el.mt_3(),
                        )
                        .child(caption),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inactive_columns_start_ascending_then_reverse() {
        let first = SortDirection::next(None);
        assert_eq!(first, SortDirection::Ascending);
        let second = SortDirection::next(Some(first));
        assert_eq!(second, SortDirection::Descending);
        assert_eq!(SortDirection::next(Some(second)), first);
    }

    #[test]
    fn density_changes_body_height_and_only_compact_shortens_header() {
        assert_eq!(TableDensity::Compact.heights(), (32., 36.));
        assert_eq!(TableDensity::default().heights(), (36., 44.));
        assert_eq!(TableDensity::Comfortable.heights(), (36., 56.));
    }
}
