//! Domain layer: core entities and business rules.

pub mod attach_defaults;
pub mod attach_path;
pub mod attachment;
pub mod button_picker_state;
pub mod chat;
pub mod chat_folder;
pub mod chat_info_state;
pub mod chat_list_state;
pub mod chat_search_state;
pub mod chat_subtitle;
pub mod command_popup_state;
pub mod command_template;
pub mod download_speed;
pub mod events;
pub mod file_picker_state;
pub mod forum_topic;
pub mod forum_topic_list_state;
pub mod global_search_state;
pub mod info_picker_state;
pub mod keymap;
pub mod layout;
pub mod link_picker_state;
pub mod local_time;
pub mod message;
pub mod message_cache;
pub mod message_info_state;
pub mod message_input_state;
pub mod open_chat_state;
pub mod open_defaults;
pub mod open_handler;
pub mod pinned_messages_state;
pub mod popup_scroll;
pub mod reaction_picker_state;
pub mod registration_estimate;
pub mod selectable_list;
pub mod shell_state;
pub mod status;
pub mod typing_state;
pub mod update_check;
pub mod voice_defaults;

/// Returns the domain module name for smoke checks.
pub fn module_name() -> &'static str {
    "domain"
}
