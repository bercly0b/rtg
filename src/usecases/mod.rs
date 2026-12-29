//! Use case layer: application workflows and orchestration.

pub mod agent;
pub mod background;
pub mod bootstrap;
pub mod chat_lifecycle;
pub mod chat_subtitle;
pub mod context;
pub mod contracts;
pub mod edit_message;
pub mod external_command;
pub mod external_editor;
pub mod forward_message;
pub mod global_search;
pub mod guided_auth;
pub mod list_chats;
pub mod list_forum_topics;
pub mod load_messages;
pub mod locate_message;
pub mod logout;
pub mod media_probe;
pub mod message_buttons;
pub mod message_info;
pub mod message_reactions;
pub mod pinned_messages;
pub mod pty;
pub mod resolve_mention;
pub mod self_update;
pub mod send_attachment;
pub mod send_message;
pub mod send_voice;
pub mod shell;
pub mod startup;
pub mod update_check;
pub mod voice_recording;

/// Returns the usecases module name for smoke checks.
pub fn module_name() -> &'static str {
    "usecases"
}
