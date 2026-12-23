//! The `rtg agent` group: its commands and how a mistake in them is reported.

use std::ffi::OsString;

use clap::{error::ErrorKind, Args, Subcommand};

use crate::usecases::agent::{
    AgentError, ChatAddress, ChatListChoice, DEFAULT_CHATS_LIMIT, DEFAULT_HISTORY_LIMIT,
    DEFAULT_SEARCH_LIMIT, DEFAULT_UNREAD_CHATS, DEFAULT_UNREAD_PER_CHAT, MAX_CHATS_LIMIT,
    MAX_HISTORY_LIMIT, MAX_SEARCH_LIMIT, MAX_UNREAD_CHATS, MAX_UNREAD_PER_CHAT,
};

#[derive(Debug, Clone, Subcommand)]
pub enum AgentCommand {
    /// The account RTG is signed in to and the current agent access
    Whoami,
    /// The chat folders, with the unread chat count of each chat list
    Folders,
    /// The chats of a chat list; also finds a chat by title or username
    Chats {
        #[command(flatten)]
        list: ChatListArgs,
        /// Keep the chats that have something unread
        #[arg(long)]
        unread: bool,
        /// Find chats by title, contact name or username: in every chat,
        /// or in the chat list chosen by `--archive` or `--folder`; `@name`
        /// looks up exactly that username, also outside the chat lists
        #[arg(long, value_name = "TEXT")]
        query: Option<String>,
        /// The most chats to return
        #[arg(long, value_name = "N", default_value_t = DEFAULT_CHATS_LIMIT,
            value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_CHATS_LIMIT)))]
        limit: u32,
    },
    /// The unread digest: the chats of a chat list that have something
    /// unread, each with its newest unread messages
    Unread {
        #[command(flatten)]
        list: ChatListArgs,
        /// The most chats to return
        #[arg(long, value_name = "N", default_value_t = DEFAULT_UNREAD_CHATS,
            value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_UNREAD_CHATS)))]
        chats: u32,
        /// The most messages to return of one chat
        #[arg(long, value_name = "N", default_value_t = DEFAULT_UNREAD_PER_CHAT,
            value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_UNREAD_PER_CHAT)))]
        per_chat: u32,
    },
    /// The messages of one chat, oldest first; the newest ones unless told
    /// otherwise
    History {
        /// The chat: its ID, `@username`, or `me` for Saved Messages
        #[arg(value_name = "CHAT", allow_negative_numbers = true)]
        chat: ChatAddress,
        /// The most messages to return
        #[arg(long, value_name = "N", default_value_t = DEFAULT_HISTORY_LIMIT,
            value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_HISTORY_LIMIT)))]
        limit: u32,
        /// Return the messages right before this one
        #[arg(long, value_name = "MSG_ID", conflicts_with = "after")]
        before: Option<i64>,
        /// Return the messages right after this one
        #[arg(long, value_name = "MSG_ID")]
        after: Option<i64>,
        /// Do not cut a long message text
        #[arg(long)]
        full_text: bool,
    },
    /// The messages that match a text, newest first: in every chat, or in
    /// one
    Search {
        /// The text to look for
        #[arg(value_name = "TEXT", allow_hyphen_values = true,
            value_parser = clap::builder::NonEmptyStringValueParser::new())]
        text: String,
        /// Search this chat only: its ID, `@username`, or `me`
        #[arg(long, value_name = "CHAT", allow_hyphen_values = true)]
        chat: Option<ChatAddress>,
        /// The most messages to return
        #[arg(long, value_name = "N", default_value_t = DEFAULT_SEARCH_LIMIT,
            value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_SEARCH_LIMIT)))]
        limit: u32,
        /// Continue a search: the cursor of the `next` command of the page
        /// before
        #[arg(long, value_name = "C", allow_hyphen_values = true)]
        cursor: Option<String>,
        /// Do not cut a long message text
        #[arg(long)]
        full_text: bool,
    },
    /// Send a plain text message; also marks the chat as read. Needs agent
    /// access "all"
    Send {
        /// The chat: its ID, `@username`, or `me` for Saved Messages
        #[arg(value_name = "CHAT", allow_negative_numbers = true)]
        chat: ChatAddress,
        /// The text, at most 4096 characters; read from stdin when left out
        #[arg(value_name = "TEXT", allow_hyphen_values = true)]
        text: Option<String>,
        /// Send as a reply to this message
        #[arg(long, value_name = "MSG_ID")]
        reply_to: Option<i64>,
    },
    /// Mark a chat as read, a forum in every topic. Needs agent access "all"
    MarkRead {
        /// The chat: its ID, `@username`, or `me` for Saved Messages
        #[arg(value_name = "CHAT", allow_negative_numbers = true)]
        chat: ChatAddress,
    },
    /// Write the agent skill where agents look for skills:
    /// `~/.claude/skills/rtg/` and `~/.agents/skills/rtg/`
    Setup,
    /// Print the agent guide: every command, its answer and the rules for
    /// using them, in Markdown
    Guide,
}

/// The chat list a command works on: the main list unless told otherwise.
#[derive(Debug, Clone, Args)]
pub struct ChatListArgs {
    /// Work on the archive
    #[arg(long, conflicts_with = "folder")]
    archive: bool,
    /// Work on a folder, given by its ID or its exact title
    #[arg(long, value_name = "F")]
    folder: Option<String>,
}

impl From<ChatListArgs> for ChatListChoice {
    fn from(args: ChatListArgs) -> Self {
        match args.folder {
            Some(folder) => Self::Folder(folder),
            None if args.archive => Self::Archive,
            None => Self::Main,
        }
    }
}

/// The usage error of an agent command; `None` when the arguments are not an
/// agent command, or clap is only showing help.
pub(super) fn usage_error(args: &[OsString], error: &clap::Error) -> Option<AgentError> {
    if !error.use_stderr() || !is_agent_invocation(args) {
        return None;
    }

    if error.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
        return Some(AgentError::usage("`rtg agent` needs a command"));
    }

    let rendered = error.to_string();
    let first_line = rendered.lines().next().unwrap_or_default();
    Some(AgentError::usage(
        first_line.strip_prefix("error: ").unwrap_or(first_line),
    ))
}

/// Whether the first argument that is not the `--config` option is `agent`.
fn is_agent_invocation(args: &[OsString]) -> bool {
    let mut args = args.iter().skip(1).map(|arg| arg.to_string_lossy());
    while let Some(arg) = args.next() {
        match arg.as_ref() {
            "-c" | "--config" => {
                args.next();
            }
            option if option.starts_with("--config=") => {}
            other => return other == "agent",
        }
    }
    false
}

#[cfg(test)]
mod tests;
