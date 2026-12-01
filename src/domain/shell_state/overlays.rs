use super::*;

impl ShellState {
    pub fn help_visible(&self) -> bool {
        self.help_visible
    }

    pub fn show_help(&mut self) {
        self.help_visible = true;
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
    }

    pub fn set_chat_info_loaded(&mut self, state: ChatInfoPopupState) {
        self.chat_info_popup = Some(state);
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
    }

    pub fn set_message_info_loaded(&mut self, state: MessageInfoPopupState) {
        self.message_info_popup = Some(state);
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

    pub fn close_global_search(&mut self) {
        self.global_search = None;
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
