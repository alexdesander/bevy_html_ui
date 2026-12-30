//! How the user interface looks and reacts: controls and the pointer.

use super::keywords::keywords;

keywords!(
    /// `appearance` and its alias `-webkit-appearance`: whether a control has
    /// its default look. Every keyword but `none` and `base-select` behaves as
    /// `auto`.
    Appearance {
        None = "none",
        Auto = "auto",
        BaseSelect = "base-select",
        Button = "button",
        Checkbox = "checkbox",
        Listbox = "listbox",
        Menulist = "menulist",
        MenulistButton = "menulist-button",
        Meter = "meter",
        ProgressBar = "progress-bar",
        Radio = "radio",
        Searchfield = "searchfield",
        Textarea = "textarea",
        Textfield = "textfield",
    }
);

impl Appearance {
    /// Whether it gives a control its default look, as `auto` does.
    pub fn is_auto(self) -> bool {
        !matches!(self, Appearance::None | Appearance::BaseSelect)
    }
}

keywords!(
    /// `pointer-events`: whether hit testing finds the element.
    PointerEvents {
        Auto = "auto",
        None = "none",
    }
    unsupported [
        "visiblePainted", "visibleFill", "visibleStroke", "visible", "painted", "fill",
        "stroke", "all", "bounding-box",
    ]
);

// Chromium 158 takes the `-webkit-` names of four cursors for the standard ones.
keywords!(
    /// `cursor`: the shape of the pointer over the element.
    Cursor {
        Auto = "auto",
        Default = "default",
        None = "none",
        ContextMenu = "context-menu",
        Help = "help",
        Pointer = "pointer",
        Progress = "progress",
        Wait = "wait",
        Cell = "cell",
        Crosshair = "crosshair",
        Text = "text",
        VerticalText = "vertical-text",
        Alias = "alias",
        Copy = "copy",
        Move = "move",
        NoDrop = "no-drop",
        NotAllowed = "not-allowed",
        Grab = "grab" | "-webkit-grab",
        Grabbing = "grabbing" | "-webkit-grabbing",
        EResize = "e-resize",
        NResize = "n-resize",
        NeResize = "ne-resize",
        NwResize = "nw-resize",
        SResize = "s-resize",
        SeResize = "se-resize",
        SwResize = "sw-resize",
        WResize = "w-resize",
        EwResize = "ew-resize",
        NsResize = "ns-resize",
        NeswResize = "nesw-resize",
        NwseResize = "nwse-resize",
        ColResize = "col-resize",
        RowResize = "row-resize",
        AllScroll = "all-scroll",
        ZoomIn = "zoom-in" | "-webkit-zoom-in",
        ZoomOut = "zoom-out" | "-webkit-zoom-out",
    }
);
