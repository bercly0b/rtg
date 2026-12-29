//! Type mappers from TDLib types to RTG domain types.
//!
//! This module provides conversion functions that map TDLib's rich type system
//! to RTG's simplified domain types for UI rendering.

mod buttons;
mod chat;
mod chat_folder;
mod file_info;
mod forum_topic;
mod message;
mod message_content;
mod text_links;
mod user;

// Re-exports consumed by sibling modules (`tdlib_auth`, `tdlib_client`, `chat_updates`)
// via `super::tdlib_mappers::*` paths.
pub use buttons::map_message_buttons;
pub use chat::{chat_display_title, map_chat_to_summary, map_chat_type, map_warning_mark};
pub use chat_folder::{map_chat_folders, map_chat_list_kind, map_td_chat_list};
#[allow(unused_imports, reason = "some re-exports are used only by tests")]
pub use file_info::extract_file_info;
pub use file_info::{effective_file_size, map_download_state, map_upload_progress};
pub use forum_topic::map_forum_topic_to_summary;
#[allow(unused_imports, reason = "some re-exports are used only by tests")]
pub use message::{
    extract_forward_info, extract_reply_info, map_tdlib_message_to_domain, sum_reaction_counts,
};
#[allow(unused_imports, reason = "some re-exports are used only by tests")]
pub use message_content::{extract_message_media, extract_message_preview, extract_message_text};
pub use user::{
    format_user_name, get_private_chat_user_id, get_sender_user_id, is_user_online,
    map_user_status_to_subtitle,
};

#[cfg(test)]
mod tests;
