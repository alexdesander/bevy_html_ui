//! The pseudo-elements, and which of them belong together.

/// A part of an element that a selector can style apart from the element.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PseudoElement {
    /// `::before`: a box before the element's children, which holds its
    /// `content`.
    Before,
    /// `::after`: a box after the element's children, which holds its
    /// `content`.
    After,
    /// `::-webkit-scrollbar`: each scrollbar of a scroll container. Its
    /// `width` is that of the vertical one, and its `height` that of the
    /// horizontal one.
    Scrollbar,
    /// `::-webkit-scrollbar-track`: the part of a scrollbar that the
    /// thumb moves along.
    ScrollbarTrack,
    /// `::-webkit-scrollbar-thumb`: the part of a scrollbar that shows the
    /// visible fraction and the scroll offset.
    ScrollbarThumb,
    /// `::-webkit-scrollbar-corner`: the square between two scrollbars.
    ScrollbarCorner,
    /// `::-webkit-progress-bar`: the bar of a `<progress>` without its
    /// default look.
    ProgressBar,
    /// `::-webkit-progress-value`: the filled part of a progress bar.
    ProgressValue,
    /// `::placeholder`: the `placeholder` text of a text field while its
    /// value is empty.
    Placeholder,
    /// `::-webkit-slider-runnable-track`: the track of a range without its
    /// default look, along which the thumb moves.
    SliderTrack,
    /// `::-webkit-slider-thumb`: the thumb of a range without its default
    /// look. The value says where on the track it is.
    SliderThumb,
    /// `::selection`: the selected text of a focused text field. Its `color`
    /// and `background-color` are those that the text is painted in.
    Selection,
    /// `::picker(select)`: the drop-down of an open `<select>`, which holds
    /// its options. It is in the top layer.
    Picker,
    /// `::picker-icon`: the arrow of a `<select>`.
    PickerIcon,
    /// `::checkmark`: the mark of the selected option of a `<select>`.
    Checkmark,
}

impl PseudoElement {
    /// Every pseudo-element.
    pub const ALL: [PseudoElement; 15] = [
        PseudoElement::Before,
        PseudoElement::After,
        PseudoElement::Scrollbar,
        PseudoElement::ScrollbarTrack,
        PseudoElement::ScrollbarThumb,
        PseudoElement::ScrollbarCorner,
        PseudoElement::ProgressBar,
        PseudoElement::ProgressValue,
        PseudoElement::Placeholder,
        PseudoElement::SliderTrack,
        PseudoElement::SliderThumb,
        PseudoElement::Selection,
        PseudoElement::Picker,
        PseudoElement::PickerIcon,
        PseudoElement::Checkmark,
    ];

    /// The parts of controls.
    pub const CONTROL_PARTS: [PseudoElement; 9] = [
        PseudoElement::ProgressBar,
        PseudoElement::ProgressValue,
        PseudoElement::Placeholder,
        PseudoElement::SliderTrack,
        PseudoElement::SliderThumb,
        PseudoElement::Selection,
        PseudoElement::Picker,
        PseudoElement::PickerIcon,
        PseudoElement::Checkmark,
    ];

    /// The pseudo-elements that generate boxes with their `content`.
    pub const GENERATED: [PseudoElement; 2] = [PseudoElement::Before, PseudoElement::After];

    /// The parts of scrollbars.
    pub const SCROLLBAR: [PseudoElement; 4] = [
        PseudoElement::Scrollbar,
        PseudoElement::ScrollbarTrack,
        PseudoElement::ScrollbarThumb,
        PseudoElement::ScrollbarCorner,
    ];

    /// Its selector, such as `::before`.
    pub fn as_str(self) -> &'static str {
        match self {
            PseudoElement::Before => "::before",
            PseudoElement::After => "::after",
            PseudoElement::Scrollbar => "::-webkit-scrollbar",
            PseudoElement::ScrollbarTrack => "::-webkit-scrollbar-track",
            PseudoElement::ScrollbarThumb => "::-webkit-scrollbar-thumb",
            PseudoElement::ScrollbarCorner => "::-webkit-scrollbar-corner",
            PseudoElement::ProgressBar => "::-webkit-progress-bar",
            PseudoElement::ProgressValue => "::-webkit-progress-value",
            PseudoElement::Placeholder => "::placeholder",
            PseudoElement::SliderTrack => "::-webkit-slider-runnable-track",
            PseudoElement::SliderThumb => "::-webkit-slider-thumb",
            PseudoElement::Selection => "::selection",
            PseudoElement::Picker => "::picker(select)",
            PseudoElement::PickerIcon => "::picker-icon",
            PseudoElement::Checkmark => "::checkmark",
        }
    }

    /// Whether it is a part of scrollbars.
    pub fn is_scrollbar(self) -> bool {
        matches!(
            self,
            PseudoElement::Scrollbar
                | PseudoElement::ScrollbarTrack
                | PseudoElement::ScrollbarThumb
                | PseudoElement::ScrollbarCorner
        )
    }

    /// Whether it is a part of a range slider.
    pub fn is_slider_part(self) -> bool {
        matches!(
            self,
            PseudoElement::SliderTrack | PseudoElement::SliderThumb
        )
    }

    /// Whether it is a part of a control.
    pub fn is_control_part(self) -> bool {
        matches!(
            self,
            PseudoElement::ProgressBar
                | PseudoElement::ProgressValue
                | PseudoElement::Placeholder
                | PseudoElement::SliderTrack
                | PseudoElement::SliderThumb
                | PseudoElement::Selection
                | PseudoElement::Picker
                | PseudoElement::PickerIcon
                | PseudoElement::Checkmark
        )
    }

    /// Whether it is a part of a select.
    pub fn is_select_part(self) -> bool {
        matches!(
            self,
            PseudoElement::Picker | PseudoElement::PickerIcon | PseudoElement::Checkmark
        )
    }
}
