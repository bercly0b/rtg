use super::*;

impl ShellState {
    pub fn help_visible(&self) -> bool {
        self.help_visible
    }

    pub fn show_help(&mut self) {
        self.help_visible = true;
        self.help_scroll.reset();
    }

    pub fn help_scroll(&self) -> PopupScroll {
        self.help_scroll
    }

    pub fn help_scroll_mut(&mut self) -> &mut PopupScroll {
        &mut self.help_scroll
    }

    pub fn hide_help(&mut self) {
        self.help_visible = false;
    }

    pub fn command_popup(&self) -> Option<&CommandPopupState> {
        self.command_popup.as_ref()
    }

    pub fn command_popup_mut(&mut self) -> Option<&mut CommandPopupState> {
        self.command_popup.as_mut()
    }

    pub fn open_command_popup(
        &mut self,
        title: impl Into<String>,
        kind: crate::domain::command_popup_state::CommandPopupKind,
    ) {
        self.command_popup = Some(CommandPopupState::new(title, kind));
    }

    pub fn close_command_popup(&mut self) {
        self.command_popup = None;
    }

    pub fn chat_info_popup(&self) -> Option<&ChatInfoPopupState> {
        self.chat_info_popup.as_ref()
    }

    pub fn show_chat_info_loading(&mut self, subject: ChatInfoSubject, title: impl Into<String>) {
        self.chat_info_popup = Some(ChatInfoPopupState::Loading {
            subject,
            title: title.into(),
        });
        self.chat_info_scroll.reset();
    }

    pub fn set_chat_info_loaded(&mut self, state: ChatInfoPopupState) {
        self.chat_info_popup = Some(state);
        self.chat_info_scroll.reset();
    }

    pub fn chat_info_scroll(&self) -> PopupScroll {
        self.chat_info_scroll
    }

    pub fn chat_info_scroll_mut(&mut self) -> &mut PopupScroll {
        &mut self.chat_info_scroll
    }

    pub fn close_chat_info_popup(&mut self) {
        self.chat_info_popup = None;
    }

    pub fn message_info_popup(&self) -> Option<&MessageInfoPopupState> {
        self.message_info_popup.as_ref()
    }

    pub fn show_message_info_loading(&mut self, chat_id: i64, message_id: i64) {
        self.message_info_popup = Some(MessageInfoPopupState::Loading {
            chat_id,
            message_id,
        });
        self.message_info_scroll.reset();
    }

    pub fn set_message_info_loaded(&mut self, state: MessageInfoPopupState) {
        self.message_info_popup = Some(state);
        self.message_info_scroll.reset();
    }

    pub fn message_info_scroll(&self) -> PopupScroll {
        self.message_info_scroll
    }

    pub fn message_info_scroll_mut(&mut self) -> &mut PopupScroll {
        &mut self.message_info_scroll
    }

    pub fn close_message_info_popup(&mut self) {
        self.message_info_popup = None;
    }

    pub fn reaction_picker(&self) -> Option<&ReactionPickerState> {
        self.reaction_picker.as_ref()
    }

    pub fn reaction_picker_mut(&mut self) -> Option<&mut ReactionPickerState> {
        self.reaction_picker.as_mut()
    }

    pub fn show_reaction_picker_loading(&mut self, chat_id: i64, message_id: i64) {
        self.reaction_picker = Some(ReactionPickerState::Loading {
            chat_id,
            message_id,
        });
    }

    pub fn set_reaction_picker(&mut self, state: ReactionPickerState) {
        self.reaction_picker = Some(state);
    }

    pub fn close_reaction_picker(&mut self) {
        self.reaction_picker = None;
    }

    pub fn button_picker(&self) -> Option<&ButtonPickerState> {
        self.button_picker.as_ref()
    }

    pub fn button_picker_mut(&mut self) -> Option<&mut ButtonPickerState> {
        self.button_picker.as_mut()
    }

    pub fn open_button_picker(&mut self, picker: ButtonPickerState) {
        self.button_picker = Some(picker);
    }

    pub fn close_button_picker(&mut self) {
        self.button_picker = None;
    }

    pub fn chat_search(&self) -> Option<&ChatSearchState> {
        self.chat_search.as_ref()
    }

    pub fn chat_search_mut(&mut self) -> Option<&mut ChatSearchState> {
        self.chat_search.as_mut()
    }

    pub fn open_chat_search(&mut self) {
        self.chat_search = Some(ChatSearchState::default());
    }

    pub fn close_chat_search(&mut self) {
        self.chat_search = None;
    }

    pub fn global_search(&self) -> Option<&GlobalSearchState> {
        self.global_search.as_ref()
    }

    pub fn global_search_mut(&mut self) -> Option<&mut GlobalSearchState> {
        self.global_search.as_mut()
    }

    pub fn open_global_search(&mut self) {
        self.global_search = Some(GlobalSearchState::default());
    }

    /// Opens the in-chat search of `chat`: the one the open chat remembers,
    /// or an empty one under `title`.
    pub fn open_in_chat_search(&mut self, chat: SearchedChat, title: String) {
        let remembered = self.open_chat.take_remembered_search();
        self.global_search =
            Some(remembered.unwrap_or_else(|| GlobalSearchState::in_chat(chat, title)));
    }

    /// Closes the search popup. An in-chat search stays with the open chat.
    pub fn close_global_search(&mut self) {
        if let Some(search) = self.global_search.take() {
            self.open_chat.remember_search(search);
        }
    }

    /// Every search that may still be asking Telegram: the open popup and
    /// the in-chat search the open chat remembers.
    pub fn searches_mut(&mut self) -> impl Iterator<Item = &mut GlobalSearchState> {
        self.global_search
            .iter_mut()
            .chain(self.open_chat.remembered_search_mut())
    }

    pub fn pinned_messages(&self) -> Option<&PinnedMessagesState> {
        self.pinned_messages.as_ref()
    }

    pub fn pinned_messages_mut(&mut self) -> Option<&mut PinnedMessagesState> {
        self.pinned_messages.as_mut()
    }

    pub fn open_pinned_messages(&mut self, state: PinnedMessagesState) {
        self.pinned_messages = Some(state);
    }

    pub fn close_pinned_messages(&mut self) {
        self.pinned_messages = None;
    }

    pub fn link_picker(&self) -> Option<&LinkPickerState> {
        self.link_picker.as_ref()
    }

    pub fn link_picker_mut(&mut self) -> Option<&mut LinkPickerState> {
        self.link_picker.as_mut()
    }

    pub fn open_link_picker(&mut self, targets: Vec<LinkTarget>) {
        self.link_picker = Some(LinkPickerState::new(targets));
    }

    pub fn close_link_picker(&mut self) {
        self.link_picker = None;
    }

    pub fn info_picker(&self) -> Option<&InfoPickerState> {
        self.info_picker.as_ref()
    }

    pub fn info_picker_mut(&mut self) -> Option<&mut InfoPickerState> {
        self.info_picker.as_mut()
    }

    pub fn open_info_picker(&mut self, entries: Vec<InfoPickerEntry>) {
        self.info_picker = Some(InfoPickerState::new(entries));
    }

    pub fn close_info_picker(&mut self) {
        self.info_picker = None;
    }

    pub fn file_picker(&self) -> Option<&FilePickerState> {
        self.file_picker.as_ref()
    }

    pub fn file_picker_mut(&mut self) -> Option<&mut FilePickerState> {
        self.file_picker.as_mut()
    }

    pub fn open_file_picker(&mut self, listing_id: u64, home: Option<String>) {
        self.file_picker = Some(FilePickerState::new(listing_id, home));
    }

    pub fn close_file_picker(&mut self) {
        self.file_picker = None;
    }
}
