//! UI layer: rendering and interaction entry points (CLI/TUI).

mod button_picker_popup;
mod chat_folder_picker_popup;
mod chat_info_popup;
pub(crate) mod chat_message_list;
mod chat_search_popup;
mod command_popup;
mod event_source;
mod file_picker_popup;
mod global_search_popup;
mod help_popup;
mod info_picker_popup;
mod link_picker_popup;
mod message_info_popup;
mod message_input;
mod message_rendering;
mod pinned_messages_popup;
mod popup_utils;
mod reaction_picker_popup;
pub mod shell;
mod styles;
mod terminal;
mod view;

pub(crate) use event_source::{
    ChannelBackgroundResultSource, ChannelChatUpdatesSignalSource, ChannelConnectivityStatusSource,
    CrosstermEventSource,
};

/// Returns the UI module name for smoke checks.
pub fn module_name() -> &'static str {
    "ui"
}
