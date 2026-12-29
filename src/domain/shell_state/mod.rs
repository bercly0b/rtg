use std::collections::HashMap;

use super::{
    button_picker_state::ButtonPickerState,
    chat::ChatSummary,
    chat_folder::{ChatFolderPickerState, ChatFolders, ChatListKind, ARCHIVE_CHAT_LIST_TITLE},
    chat_info_state::{ChatInfoPopupState, ChatInfoSubject},
    chat_list_state::ChatListState,
    chat_search_state::ChatSearchState,
    command_popup_state::CommandPopupState,
    download_speed::DownloadSpeedMeter,
    events::ConnectivityStatus,
    file_picker_state::FilePickerState,
    forum_topic_list_state::ForumTopicListState,
    global_search_state::{GlobalSearchState, SearchedChat},
    info_picker_state::{InfoPickerEntry, InfoPickerState},
    keymap::KeyContext,
    layout::{ColumnLayout, LayoutColumns},
    link_picker_state::LinkPickerState,
    message::LinkTarget,
    message_cache::MessageCache,
    message_info_state::MessageInfoPopupState,
    message_input_state::MessageInputState,
    open_chat_state::OpenChatState,
    pinned_messages_state::PinnedMessagesState,
    popup_scroll::PopupScroll,
    reaction_picker_state::ReactionPickerState,
    update_check::{AvailableUpdate, SelfUpdateProgress},
};

mod chat_folders;
mod notification;
mod overlays;
mod update;

use notification::Notification;
use update::Shown;

/// Represents which panel currently has focus for keyboard navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivePane {
    /// The left panel showing the list of chats.
    #[default]
    ChatList,
    /// The right panel showing messages for the selected chat.
    Messages,
    /// The message input field for composing messages.
    MessageInput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellState {
    running: bool,
    connectivity_status: ConnectivityStatus,
    chat_list: ChatListState,
    /// Topic list for the forum chat the user is currently browsing.
    ///
    /// `None` means the root chat list is shown in the left panel. When
    /// `Some`, the root `chat_list` stays intact (selection, pagination,
    /// chats) — leaving the forum (`leave_forum`) simply drops this field
    /// and the root list reappears unchanged.
    forum_topic_list: Option<ForumTopicListState>,
    open_chat: OpenChatState,
    message_cache: MessageCache,
    message_input: MessageInputState,
    active_pane: ActivePane,
    layout_columns: LayoutColumns,
    /// Width of the last drawn frame, in terminal columns.
    window_width: u16,
    help_visible: bool,
    help_scroll: PopupScroll,
    command_popup: Option<CommandPopupState>,
    notification: Option<Notification>,
    chat_info_popup: Option<ChatInfoPopupState>,
    chat_info_scroll: PopupScroll,
    message_info_popup: Option<MessageInfoPopupState>,
    message_info_scroll: PopupScroll,
    reaction_picker: Option<ReactionPickerState>,
    button_picker: Option<ButtonPickerState>,
    chat_search: Option<ChatSearchState>,
    global_search: Option<GlobalSearchState>,
    pinned_messages: Option<PinnedMessagesState>,
    chat_folders: ChatFolders,
    unread_chat_counts: HashMap<ChatListKind, u32>,
    chat_folder_picker: Option<ChatFolderPickerState>,
    link_picker: Option<LinkPickerState>,
    info_picker: Option<InfoPickerState>,
    file_picker: Option<FilePickerState>,
    download_speed: DownloadSpeedMeter,
    available_update: Option<Shown<AvailableUpdate>>,
    self_update: Option<Shown<SelfUpdateProgress>>,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            running: true,
            connectivity_status: ConnectivityStatus::Connecting,
            chat_list: ChatListState::default(),
            forum_topic_list: None,
            open_chat: OpenChatState::default(),
            message_cache: MessageCache::default(),
            message_input: MessageInputState::default(),
            active_pane: ActivePane::default(),
            layout_columns: LayoutColumns::default(),
            window_width: 0,
            help_visible: false,
            help_scroll: PopupScroll::default(),
            command_popup: None,
            notification: None,
            chat_info_popup: None,
            chat_info_scroll: PopupScroll::default(),
            message_info_popup: None,
            message_info_scroll: PopupScroll::default(),
            reaction_picker: None,
            button_picker: None,
            chat_search: None,
            global_search: None,
            pinned_messages: None,
            chat_folders: ChatFolders::default(),
            unread_chat_counts: HashMap::new(),
            chat_folder_picker: None,
            link_picker: None,
            info_picker: None,
            file_picker: None,
            download_speed: DownloadSpeedMeter::default(),
            available_update: None,
            self_update: None,
        }
    }
}

impl ShellState {
    /// Creates a state pre-populated with cached chat list data.
    ///
    /// If `chats` is non-empty, `ChatListState` starts as `Ready` immediately,
    /// allowing the TUI to display cached chats on the very first frame.
    #[cfg_attr(not(test), allow(dead_code, reason = "used only by tests"))]
    pub fn with_initial_chat_list(chats: Vec<ChatSummary>) -> Self {
        Self {
            chat_list: ChatListState::with_initial_chats(chats),
            ..Default::default()
        }
    }

    /// Creates a state with cached chat list data and custom cache limits.
    pub fn with_cache_limits(
        chats: Vec<ChatSummary>,
        max_cached_chats: usize,
        max_messages_per_chat: usize,
    ) -> Self {
        Self {
            chat_list: ChatListState::with_initial_chats(chats),
            message_cache: MessageCache::new(max_cached_chats, max_messages_per_chat),
            ..Default::default()
        }
    }

    pub fn with_layout_columns(mut self, columns: LayoutColumns) -> Self {
        self.layout_columns = columns;
        self
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    pub fn connectivity_status(&self) -> ConnectivityStatus {
        self.connectivity_status
    }

    pub fn set_connectivity_status(&mut self, status: ConnectivityStatus) {
        self.connectivity_status = status;
    }

    pub fn chat_list(&self) -> &ChatListState {
        &self.chat_list
    }

    pub fn chat_list_mut(&mut self) -> &mut ChatListState {
        &mut self.chat_list
    }

    /// Returns the active forum topic list, if any. `None` means the root
    /// chat list is shown.
    pub fn forum_topic_list(&self) -> Option<&ForumTopicListState> {
        self.forum_topic_list.as_ref()
    }

    pub fn forum_topic_list_mut(&mut self) -> Option<&mut ForumTopicListState> {
        self.forum_topic_list.as_mut()
    }

    /// Installs the topic-list panel for a forum chat in `Loading` state.
    ///
    /// Does not touch `chat_list` — the root list keeps its selection and
    /// pagination so the user returns to the same view on `leave_forum`.
    pub fn enter_forum(&mut self, parent_chat_id: i64, parent_chat_title: impl Into<String>) {
        self.forum_topic_list = Some(ForumTopicListState::loading(
            parent_chat_id,
            parent_chat_title.into(),
        ));
    }

    /// Shows the chat's new title wherever a copy of the old one is kept.
    pub fn rename_chat(&mut self, chat_id: i64, title: &str) {
        if self.open_chat.chat_id() == Some(chat_id) {
            self.open_chat.rename_chat(title.to_owned());
        }
        if let Some(forum_list) = self
            .forum_topic_list
            .as_mut()
            .filter(|forum_list| forum_list.parent_chat_id() == chat_id)
        {
            forum_list.set_parent_chat_title(title.to_owned());
        }
    }

    /// Drops the topic-list panel. The root chat list is untouched.
    pub fn leave_forum(&mut self) {
        self.forum_topic_list = None;
    }

    pub fn open_chat(&self) -> &OpenChatState {
        &self.open_chat
    }

    /// True when a forum topic is open and the cached topic summary marks it
    /// as closed. Used to gate the message input — admins can still post but
    /// we don't surface that capability in the TUI yet, so any open of input
    /// is treated as read-only.
    pub fn open_topic_is_closed(&self) -> bool {
        let Some(topic_id) = self.open_chat.topic_id() else {
            return false;
        };
        self.forum_topic_list
            .as_ref()
            .and_then(|list| list.find_topic(topic_id))
            .is_some_and(|t| t.is_closed)
    }

    pub fn open_chat_mut(&mut self) -> &mut OpenChatState {
        &mut self.open_chat
    }

    pub fn message_cache(&self) -> &MessageCache {
        &self.message_cache
    }

    pub fn message_cache_mut(&mut self) -> &mut MessageCache {
        &mut self.message_cache
    }

    pub fn active_pane(&self) -> ActivePane {
        self.active_pane
    }

    /// The hotkeys in force: the forum topic list replaces the chat list in
    /// the same pane, so the pane alone does not tell them apart.
    pub fn key_context(&self) -> KeyContext {
        match self.active_pane {
            ActivePane::ChatList if self.forum_topic_list.is_some() => KeyContext::ForumTopicList,
            ActivePane::ChatList => KeyContext::ChatList,
            ActivePane::Messages | ActivePane::MessageInput => KeyContext::Messages,
        }
    }

    pub fn set_active_pane(&mut self, pane: ActivePane) {
        self.active_pane = pane;
    }

    pub fn set_window_width(&mut self, width: u16) {
        self.window_width = width;
    }

    pub fn layout(&self) -> ColumnLayout {
        self.layout_columns.layout_at(self.window_width)
    }

    /// Switches to the other layout and keeps it whatever the window width
    /// becomes: there is no way back to `LayoutColumns::Auto`.
    pub fn toggle_layout(&mut self) {
        self.layout_columns = match self.layout() {
            ColumnLayout::SingleColumn => LayoutColumns::Two,
            ColumnLayout::TwoColumn => LayoutColumns::One,
        };
    }

    pub fn message_input(&self) -> &MessageInputState {
        &self.message_input
    }

    pub fn message_input_mut(&mut self) -> &mut MessageInputState {
        &mut self.message_input
    }

    pub fn download_speed(&self) -> &DownloadSpeedMeter {
        &self.download_speed
    }

    pub fn download_speed_mut(&mut self) -> &mut DownloadSpeedMeter {
        &mut self.download_speed
    }
}

#[cfg(test)]
mod tests;
