//! Optional paint-time observations. No wrapper, allocation or callback is
//! installed on a component without an observer.
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};
use std::rc::Rc;

/// Parts are local to the observed component. Menu indices include headings.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum Part {
    MenuSurface,
    /// Separate background and scrolling content when using an overlay border.
    MenuSkin,
    MenuPanel,
    /// Viewport of a panel containing only radio choices.
    MenuRadioGroup,
    /// Shared by menus and selects. Highlight is reported before the active row.
    MenuHighlight(usize),
    MenuValue(usize),
    MenuSecondary(usize),
    MenuIndicator(usize),
    MenuItem(usize),
    MenuLabel(usize),
    SelectSurface,
    SelectValue,
    SelectItem(usize),
    DialogSurface,
    DialogTitle,
    DialogDescription,
    DialogBody,
    DialogFooter,
    DialogClose,
    #[cfg(feature = "labs")]
    Prompt(ElementId),
    #[cfg(feature = "labs")]
    Composer,
    #[cfg(feature = "labs")]
    Editor,
    #[cfg(feature = "labs")]
    Send,
    /// Row containing a user prompt, excluding the gap above it.
    #[cfg(feature = "labs")]
    PromptGroup(ElementId),
    /// Inner form, without the optional leading element or outer frame.
    #[cfg(feature = "labs")]
    ComposerForm,
    /// Text area with requested padding, excluding native overflow insets.
    #[cfg(feature = "labs")]
    EditorContent,
    #[cfg(feature = "labs")]
    SendIcon,
}

/// Receives the full border box in logical window pixels during paint, before
/// clipping. Keep callbacks read-only with respect to the view being painted.
/// A part may be painted again each frame. Unmounting sends no event.
#[derive(Clone)]
pub struct BoundsObserver(Rc<dyn Fn(Part, Bounds<Pixels>)>);

impl BoundsObserver {
    pub fn new(callback: impl Fn(Part, Bounds<Pixels>) + 'static) -> Self {
        Self(Rc::new(callback))
    }
}

pub(crate) fn measured(
    element: impl IntoElement,
    observer: Option<&BoundsObserver>,
    part: Part,
) -> AnyElement {
    let child = element.into_any_element();
    match observer {
        None => child,
        Some(observer) => Measured {
            child,
            observer: observer.clone(),
            part,
        }
        .into_any_element(),
    }
}

// Forward the child's layout ID. A wrapping div would change flex layout,
// and a canvas inside a border only reports the padding box.
struct Measured {
    child: AnyElement,
    observer: BoundsObserver,
    part: Part,
}

impl Element for Measured {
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
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        (self.observer.0)(self.part.clone(), bounds);
        self.child.paint(window, cx);
    }
}
