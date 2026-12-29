#![doc = include_str!("../README.md")]

pub mod components;
mod glass;
mod measurement;
use measurement::measured;
pub use measurement::{BoundsObserver, Part};

mod labels;
pub use labels::{LabelKey, set_labels};
pub mod motion;
pub mod overlay;
pub mod text;
pub mod theme;

pub use components::{
    AlertDialog, Button, ButtonSize, ButtonStyle, ButtonVariant, Card, CardHeader, CellAlign,
    CheckState, Checkbox, ControlSize, Dialog, DialogHandle, DialogStyle, DropdownMenu, Input,
    Label, MenuRow, MenuStyle, Select, SortDirection, Switch, Table, TableColumn, TableDensity,
    TableRow, TableVariant, Textarea, dialog_picture, dialog_preview,
};
pub use overlay::{OverlayHost, OverlayStack};
pub use text::{InputState, TextEvent, TextareaState};
pub use theme::Theme;

fn padded<E: gpui::Styled>(element: E, edges: gpui::Edges<gpui::Pixels>) -> E {
    element
        .pt(edges.top)
        .pr(edges.right)
        .pb(edges.bottom)
        .pl(edges.left)
}

#[cfg(feature = "labs")]
fn rounded<E: gpui::Styled>(element: E, corners: gpui::Corners<gpui::Pixels>) -> E {
    element
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_bl(corners.bottom_left)
        .rounded_br(corners.bottom_right)
}

/// Experimental components available with the `labs` feature.
#[cfg(feature = "labs")]
pub mod labs;

/// The `gpui-component` 1.1.0 Root is part of the public integration contract.
/// Wrap each window once for keyboard navigation and editor services. An
/// existing gpui-component root can be reused without nesting another root.
pub use gpui_component::Root;

/// Call once at startup before constructing text fields. Apps already initializing
/// gpui-component can skip this and call `Theme::apply` directly.
pub fn init(cx: &mut gpui::App) {
    gpui_component::init(cx);
    Theme::light().apply(cx);
}

#[cfg(all(test, target_os = "linux"))]
mod window_tests;
