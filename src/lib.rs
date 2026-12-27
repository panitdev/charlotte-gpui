#![doc = include_str!("../README.md")]

pub mod components;
mod glass;
mod labels;
pub use labels::{LabelKey, set_labels};
pub mod motion;
pub mod overlay;
pub mod text;
pub mod theme;

pub use components::{
    AlertDialog, Button, ButtonSize, ButtonVariant, Card, CardHeader, CellAlign, CheckState,
    Checkbox, ControlSize, Dialog, DropdownMenu, Input, Label, Select, SortDirection, Switch,
    Table, TableColumn, TableDensity, TableRow, TableVariant, Textarea,
};
pub use overlay::{OverlayHost, OverlayStack};
pub use text::{InputState, TextEvent, TextareaState};
pub use theme::Theme;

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
