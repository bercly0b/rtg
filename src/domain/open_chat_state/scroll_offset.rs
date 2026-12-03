/// Scroll offset with line-level precision.
///
/// `(item, line)` — the index of the first visible item and how many of its
/// top lines are clipped (hidden above the viewport).
///
/// Defined in the domain layer because it is part of `OpenChatState` and must
/// be independent of any specific UI widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollOffset {
    pub item: usize,
    pub line: usize,
}

impl ScrollOffset {
    pub const ZERO: Self = Self { item: 0, line: 0 };

    /// Sentinel value meaning "compute bottom-aligned offset on first render".
    pub const BOTTOM: Self = Self {
        item: usize::MAX,
        line: 0,
    };

    /// Sentinel value meaning "centre the selected item on first render".
    pub const CENTER_SELECTED: Self = Self {
        item: usize::MAX - 1,
        line: 0,
    };

    pub fn is_bottom_sentinel(self) -> bool {
        self.item == usize::MAX
    }

    pub fn is_center_sentinel(self) -> bool {
        self == Self::CENTER_SELECTED
    }

    pub(super) fn is_sentinel(self) -> bool {
        self.is_bottom_sentinel() || self.is_center_sentinel()
    }
}
