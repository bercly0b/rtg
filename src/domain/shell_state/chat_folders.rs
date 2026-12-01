use super::*;

impl ShellState {
    pub fn chat_folders(&self) -> &ChatFolders {
        &self.chat_folders
    }

    /// Stores the folders TDLib pushed. If the chat list shows a folder that is
    /// gone, it switches to the main list. An open picker is rebuilt so that it
    /// cannot offer a removed folder; its cursor stays on the same list, or
    /// moves to the active one if that list is gone too.
    pub fn set_chat_folders(&mut self, folders: ChatFolders) {
        self.chat_folders = folders;
        if !self.chat_folders.has_list(self.chat_list.kind()) {
            self.chat_list.switch_to(ChatListKind::Main);
        }
        if let Some(picker) = &self.chat_folder_picker {
            let cursor = picker
                .selected()
                .map(|entry| entry.list)
                .filter(|&list| self.chat_folders.has_list(list))
                .unwrap_or(self.chat_list.kind());
            self.chat_folder_picker = Some(ChatFolderPickerState::new(&self.chat_folders, cursor));
        }
    }

    /// Unread chat count of every chat list TDLib has reported one for.
    pub fn unread_chat_counts(&self) -> &HashMap<ChatListKind, u32> {
        &self.unread_chat_counts
    }

    pub fn set_unread_chat_count(&mut self, list: ChatListKind, unread_count: u32) {
        self.unread_chat_counts.insert(list, unread_count);
    }

    /// Title of the chat list the chat list panel shows; `None` for the main
    /// list or a folder TDLib no longer reports.
    pub fn active_chat_list_title(&self) -> Option<&str> {
        match self.chat_list.kind() {
            ChatListKind::Main => None,
            ChatListKind::Archive => Some(ARCHIVE_CHAT_LIST_TITLE),
            ChatListKind::Folder(folder_id) => self.chat_folders.title(folder_id),
        }
    }

    pub fn chat_folder_picker(&self) -> Option<&ChatFolderPickerState> {
        self.chat_folder_picker.as_ref()
    }

    pub fn chat_folder_picker_mut(&mut self) -> Option<&mut ChatFolderPickerState> {
        self.chat_folder_picker.as_mut()
    }

    /// Opens the folder picker with the cursor on the active chat list.
    pub fn open_chat_folder_picker(&mut self) {
        self.chat_folder_picker = Some(ChatFolderPickerState::new(
            &self.chat_folders,
            self.chat_list.kind(),
        ));
    }

    pub fn close_chat_folder_picker(&mut self) {
        self.chat_folder_picker = None;
    }
}
