//! How boxes are laid out: `display`, positioning, flexbox and scrolling.

use super::{keywords::keywords, length::LengthPercentage};

keywords!(
    /// `display`.
    Display {
        Block = "block",
        Inline = "inline",
        InlineBlock = "inline-block",
        Flex = "flex",
        InlineFlex = "inline-flex",
        None = "none",
    }
    unsupported [
        "grid", "inline-grid", "table", "inline-table", "table-row", "table-cell",
        "table-row-group", "table-header-group", "table-footer-group", "table-column",
        "table-column-group", "table-caption", "list-item", "contents", "flow-root", "flow",
        "run-in", "ruby", "ruby-text", "math",
    ]
);

keywords!(
    /// `position`.
    Position {
        Static = "static",
        Relative = "relative",
        Absolute = "absolute",
        Fixed = "fixed",
    }
    unsupported ["sticky"]
);

keywords!(
    /// `box-sizing`.
    BoxSizing {
        ContentBox = "content-box",
        BorderBox = "border-box",
    }
);

keywords!(
    /// `flex-direction`.
    FlexDirection {
        Row = "row",
        RowReverse = "row-reverse",
        Column = "column",
        ColumnReverse = "column-reverse",
    }
);

keywords!(
    /// `flex-wrap`.
    FlexWrap {
        Nowrap = "nowrap",
        Wrap = "wrap",
        WrapReverse = "wrap-reverse",
    }
);

// Chromium 158 computes `flex-start` and `flex-end` to `flow-start` and
// `flow-end` in the four alignment properties, and takes those names too.
keywords!(
    /// `justify-content`.
    JustifyContent {
        Normal = "normal",
        Start = "start",
        End = "end",
        FlexStart = "flow-start" | "flex-start",
        FlexEnd = "flow-end" | "flex-end",
        Center = "center",
        Stretch = "stretch",
        SpaceBetween = "space-between",
        SpaceAround = "space-around",
        SpaceEvenly = "space-evenly",
    }
    unsupported ["left", "right", "safe", "unsafe"]
);

keywords!(
    /// `align-items`.
    AlignItems {
        Normal = "normal",
        Stretch = "stretch",
        Start = "start",
        End = "end",
        FlexStart = "flow-start" | "flex-start",
        FlexEnd = "flow-end" | "flex-end",
        Center = "center",
        Baseline = "baseline",
    }
    unsupported ["self-start", "self-end", "first", "last", "safe", "unsafe", "anchor-center"]
);

keywords!(
    /// `align-self`.
    AlignSelf {
        Auto = "auto",
        Normal = "normal",
        Stretch = "stretch",
        Start = "start",
        End = "end",
        FlexStart = "flow-start" | "flex-start",
        FlexEnd = "flow-end" | "flex-end",
        Center = "center",
        Baseline = "baseline",
    }
    unsupported ["self-start", "self-end", "first", "last", "safe", "unsafe", "anchor-center"]
);

keywords!(
    /// `align-content`.
    AlignContent {
        Normal = "normal",
        Start = "start",
        End = "end",
        FlexStart = "flow-start" | "flex-start",
        FlexEnd = "flow-end" | "flex-end",
        Center = "center",
        Stretch = "stretch",
        SpaceBetween = "space-between",
        SpaceAround = "space-around",
        SpaceEvenly = "space-evenly",
    }
    unsupported ["baseline", "first", "last", "safe", "unsafe"]
);

/// `row-gap` and `column-gap`.
#[derive(Clone, PartialEq, Debug)]
pub enum Gap {
    /// `normal`: no gap.
    Normal,
    /// A length or percentage.
    LengthPercentage(LengthPercentage),
}

/// `z-index`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ZIndex {
    /// `auto`: no stacking context of its own.
    Auto,
    /// A stacking context at this level.
    Integer(i32),
}

keywords!(
    /// `vertical-align`.
    VerticalAlign {
        Baseline = "baseline",
        Top = "top",
        Middle = "middle",
        Bottom = "bottom",
    }
    unsupported ["sub", "super", "text-top", "text-bottom"]
);

keywords!(
    /// `visibility`.
    Visibility {
        Visible = "visible",
        Hidden = "hidden",
        Collapse = "collapse",
    }
);

keywords!(
    /// `overflow-x` and `overflow-y`.
    Overflow {
        Visible = "visible",
        Hidden = "hidden",
        Clip = "clip",
        Auto = "auto",
        Scroll = "scroll",
    }
    unsupported ["overlay"]
);

keywords!(
    /// `scrollbar-width`: how wide the scrollbars of a scroll container are.
    ScrollbarWidth {
        Auto = "auto",
        Thin = "thin",
        None = "none",
    }
);

keywords!(
    /// `scroll-behavior`.
    ScrollBehavior { Auto = "auto", Smooth = "smooth" }
);
