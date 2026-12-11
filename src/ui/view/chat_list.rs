use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, List, ListItem, ListState, Padding, Paragraph},
    Frame,
};

use crate::domain::{
    chat::ChatSummary,
    chat_folder::MAIN_CHAT_LIST_TITLE,
    chat_list_state::ChatListUiState,
    forum_topic_list_state::ForumTopicListUiState,
    shell_state::{ActivePane, ShellState},
};

use super::chat_list_item::chat_list_item_line;
use super::forum_topic_list_item::forum_topic_list_item_line;
use super::panel_header::{render_panel_header, unread_label, PanelHeader};
use super::{panel_title_style, styles};

pub(super) fn render_chat_list_panel(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &ShellState,
    active_pane: ActivePane,
) {
    let is_active = active_pane == ActivePane::ChatList;
    let title_style = panel_title_style(is_active);

    if let Some(forum_list) = state.forum_topic_list() {
        render_forum_topic_list_panel(frame, area, forum_list, is_active, title_style);
        return;
    }

    let chat_list = state.chat_list();
    let list_title = state
        .active_chat_list_title()
        .unwrap_or(MAIN_CHAT_LIST_TITLE);
    let unread = state
        .unread_chat_counts()
        .get(&chat_list.kind())
        .map(|count| unread_label(*count as usize, "chat"))
        .unwrap_or_default();
    let header = PanelHeader {
        title: Span::styled(list_title.to_owned(), title_style),
        subtitle: Span::styled(unread, styles::panel_subtitle_style()),
        indicator: None,
    };
    let area = render_panel_header(frame, area, header);

    match chat_list.ui_state() {
        ChatListUiState::Loading => render_chat_list_message(frame, area, "Loading chats..."),
        ChatListUiState::Empty => {
            render_chat_list_message(frame, area, "No chats yet. Press refresh to try again.")
        }
        ChatListUiState::Error => render_chat_list_message(
            frame,
            area,
            "Failed to load chats. Check connection and retry.",
        ),
        ChatListUiState::Ready => {
            let chats = chat_list.chats();
            let inner_width = area.width.saturating_sub(2) as usize;
            let layout = ChatListLayout::new(chats);
            let items = layout.build_items(chats, inner_width);
            let highlight = if is_active {
                styles::highlight_style()
            } else {
                Style::default()
            };

            let list = List::new(items)
                .block(Block::new().padding(Padding::horizontal(1)))
                .highlight_style(highlight);

            // Keep the selection while inactive (with an unstyled highlight) so
            // the list stays scrolled to it instead of jumping to the top.
            let visual_index = chat_list
                .selected_index()
                .and_then(|idx| layout.visual_index(chats, idx));

            let mut list_state = ListState::default();
            list_state.select(visual_index);
            frame.render_stateful_widget(list, area, &mut list_state);
        }
    }
}

fn render_chat_list_message(frame: &mut Frame<'_>, area: Rect, message: &str) {
    let message = Paragraph::new(message).block(Block::new().padding(Padding::horizontal(1)));
    frame.render_widget(message, area);
}

pub(super) struct ChatListLayout {
    pub pinned_count: usize,
}

impl ChatListLayout {
    pub fn new(chats: &[ChatSummary]) -> Self {
        let pinned_count = chats.iter().filter(|c| c.is_pinned).count();
        Self { pinned_count }
    }

    pub fn has_pinned(&self) -> bool {
        self.pinned_count > 0
    }

    pub fn build_items(&self, chats: &[ChatSummary], width: usize) -> Vec<ListItem<'static>> {
        let (pinned, regular): (Vec<_>, Vec<_>) = chats.iter().partition(|c| c.is_pinned);

        let mut items = Vec::new();

        if self.has_pinned() {
            items.push(section_header_item("Pinned"));
            for chat in &pinned {
                items.push(ListItem::new(chat_list_item_line(chat, width)));
            }
            if !regular.is_empty() {
                items.push(section_header_item("All Chats"));
            }
        }

        for chat in &regular {
            items.push(ListItem::new(chat_list_item_line(chat, width)));
        }

        items
    }

    /// Maps an index into `chats` to its row in [`Self::build_items`], which
    /// renders pinned and regular chats as separate groups whatever their
    /// order in `chats`.
    pub fn visual_index(&self, chats: &[ChatSummary], chat_index: usize) -> Option<usize> {
        let is_pinned = chats.get(chat_index)?.is_pinned;
        let position_in_group = chats[..chat_index]
            .iter()
            .filter(|c| c.is_pinned == is_pinned)
            .count();
        let group_start = match (self.has_pinned(), is_pinned) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => self.pinned_count + 2,
        };
        Some(group_start + position_in_group)
    }
}

fn section_header_item(title: &str) -> ListItem<'static> {
    let line = Line::from(vec![Span::styled(
        format!("-- {} --", title),
        styles::section_header_style(),
    )]);
    ListItem::new(line)
}

pub(super) fn render_forum_topic_list_panel(
    frame: &mut Frame<'_>,
    area: Rect,
    forum_list: &crate::domain::forum_topic_list_state::ForumTopicListState,
    is_active: bool,
    title_style: Style,
) {
    let unread = match forum_list.ui_state() {
        ForumTopicListUiState::Ready | ForumTopicListUiState::Empty => {
            unread_label(forum_list.unread_topic_count(), "topic")
        }
        ForumTopicListUiState::Loading | ForumTopicListUiState::Error => String::new(),
    };
    let header = PanelHeader {
        title: Span::styled(forum_list.parent_chat_title().to_owned(), title_style),
        subtitle: Span::styled(unread, styles::panel_subtitle_style()),
        indicator: None,
    };
    let area = render_panel_header(frame, area, header);

    match forum_list.ui_state() {
        ForumTopicListUiState::Loading => {
            render_chat_list_message(frame, area, "Loading topics...")
        }
        ForumTopicListUiState::Empty => render_chat_list_message(frame, area, "No topics yet."),
        ForumTopicListUiState::Error => {
            render_chat_list_message(frame, area, "Failed to load topics. Press h to go back.")
        }
        ForumTopicListUiState::Ready => {
            let topics = forum_list.topics();
            let inner_width = area.width.saturating_sub(2) as usize;
            let mut items: Vec<ListItem<'static>> = Vec::with_capacity(topics.len());
            for topic in topics {
                items.push(ListItem::new(forum_topic_list_item_line(
                    topic,
                    inner_width,
                )));
            }

            let highlight = if is_active {
                styles::highlight_style()
            } else {
                Style::default()
            };

            let list = List::new(items)
                .block(Block::new().padding(Padding::horizontal(1)))
                .highlight_style(highlight);

            let mut list_state = ListState::default();
            list_state.select(forum_list.selected_index());
            frame.render_stateful_widget(list, area, &mut list_state);
        }
    }
}
