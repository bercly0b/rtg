mod attachments;
mod button_picker;
mod chat_archive;
mod chat_folders;
mod chat_info;
mod chat_info_open;
mod chat_list;
mod chat_open;
mod chat_updates;
mod dispatcher;
mod external_editor;
mod factories;
mod fixtures;
mod forum;
mod forwarding;
mod global_search;
mod help_popup;
mod in_chat_search;
mod info_picker;
mod jump_to_reply_or_forward;
mod layout;
mod lifecycle;
mod links;
mod message_actions;
mod message_cache;
mod message_info;
mod message_input;
mod message_jump;
mod message_pagination;
mod pinned_messages;
mod playback;
mod reaction_picker;
mod self_update;
mod unsent_messages;
mod voice;

use std::cell::RefCell;

use super::*;
use crate::{
    domain::{
        chat::ChatSummary,
        chat_folder::ChatListKind,
        chat_list_state::ChatListUiState,
        events::{ConnectivityStatus, KeyInput},
        message::Message,
        message_input_state::{OutgoingMessage, ReplyContext},
        open_chat_state::OpenChatUiState,
        shell_state::{ActivePane, ShellState},
    },
    infra::{contracts::ExternalOpener, stubs::StubStorageAdapter},
    usecases::{
        background::{BackgroundError, BackgroundTaskResult},
        contracts::AppEvent,
    },
};

use dispatcher::*;
use factories::*;
use fixtures::*;
