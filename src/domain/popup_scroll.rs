//! Scroll position of a popup whose content may not fit on the screen.

/// How many lines of a popup's content are scrolled off its top.
///
/// It does not know how many lines are visible, so scrolling down is
/// unbounded here: rendering clamps the offset with [`PopupScroll::clamp`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PopupScroll {
    offset: u16,
}

impl PopupScroll {
    pub fn offset(&self) -> u16 {
        self.offset
    }

    pub fn scroll_down(&mut self) {
        self.offset = self.offset.saturating_add(1);
    }

    pub fn scroll_up(&mut self) {
        self.offset = self.offset.saturating_sub(1);
    }

    pub fn reset(&mut self) {
        self.offset = 0;
    }

    pub fn clamp(&mut self, max_offset: u16) {
        self.offset = self.offset.min(max_offset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_the_top() {
        assert_eq!(PopupScroll::default().offset(), 0);
    }

    #[test]
    fn scrolls_down_and_up_by_one_line() {
        let mut scroll = PopupScroll::default();
        scroll.scroll_down();
        scroll.scroll_down();
        scroll.scroll_up();
        assert_eq!(scroll.offset(), 1);
    }

    #[test]
    fn scrolling_up_stops_at_the_top() {
        let mut scroll = PopupScroll::default();
        scroll.scroll_up();
        assert_eq!(scroll.offset(), 0);
    }

    #[test]
    fn clamp_drops_the_scrolling_past_the_end() {
        let mut scroll = PopupScroll::default();
        for _ in 0..10 {
            scroll.scroll_down();
        }
        scroll.clamp(3);
        assert_eq!(scroll.offset(), 3);
    }

    #[test]
    fn clamp_keeps_an_offset_within_the_limit() {
        let mut scroll = PopupScroll::default();
        scroll.scroll_down();
        scroll.clamp(3);
        assert_eq!(scroll.offset(), 1);
    }

    #[test]
    fn reset_returns_to_the_top() {
        let mut scroll = PopupScroll::default();
        scroll.scroll_down();
        scroll.reset();
        assert_eq!(scroll.offset(), 0);
    }
}
