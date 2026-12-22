//! The `rtg agent` group: its commands and how a mistake in them is reported.

use std::ffi::OsString;

use clap::{error::ErrorKind, Args, Subcommand};

use crate::usecases::agent::{
    AgentError, ChatAddress, ChatListChoice, DEFAULT_CHATS_LIMIT, DEFAULT_HISTORY_LIMIT,
    MAX_CHATS_LIMIT, MAX_HISTORY_LIMIT,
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
mod tests {
    use std::ffi::OsString;

    use clap::Parser;

    use super::{usage_error, AgentCommand, ChatAddress, ChatListChoice};
    use crate::cli::{Cli, Command};

    fn usage_json(args: &[&str]) -> Option<String> {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        let error = Cli::try_parse_from(&args).expect_err("arguments should be rejected");
        usage_error(&args, &error).map(|usage| usage.to_json())
    }

    #[test]
    fn parses_agent_whoami() {
        let cli = Cli::parse_from(["rtg", "agent", "whoami"]);

        assert!(matches!(
            cli.command_or_default(),
            Command::Agent {
                command: AgentCommand::Whoami
            }
        ));
    }

    fn chats_args(args: &[&str]) -> (ChatListChoice, bool, Option<String>, u32) {
        let args = ["rtg", "agent", "chats"].iter().chain(args);
        match Cli::parse_from(args).command_or_default() {
            Command::Agent {
                command:
                    AgentCommand::Chats {
                        list,
                        unread,
                        query,
                        limit,
                    },
            } => (list.into(), unread, query, limit),
            other => panic!("expected agent chats, got {other:?}"),
        }
    }

    #[test]
    fn parses_agent_folders() {
        let cli = Cli::parse_from(["rtg", "agent", "folders"]);

        assert!(matches!(
            cli.command_or_default(),
            Command::Agent {
                command: AgentCommand::Folders
            }
        ));
    }

    #[test]
    fn agent_chats_defaults_to_the_main_list_and_fifty_chats() {
        assert_eq!(chats_args(&[]), (ChatListChoice::Main, false, None, 50));
    }

    #[test]
    fn agent_chats_takes_a_chat_list_and_filters() {
        assert_eq!(
            chats_args(&["--archive", "--unread", "--limit", "500"]),
            (ChatListChoice::Archive, true, None, 500)
        );
        assert_eq!(
            chats_args(&["--folder", "Work", "--query", "rust"]),
            (
                ChatListChoice::Folder("Work".to_owned()),
                false,
                Some("rust".to_owned()),
                50
            )
        );
    }

    #[test]
    fn agent_chats_refuses_two_chat_lists_and_a_limit_above_the_maximum() {
        for args in [
            &["rtg", "agent", "chats", "--archive", "--folder", "Work"][..],
            &["rtg", "agent", "chats", "--limit", "501"],
            &["rtg", "agent", "chats", "--limit", "0"],
        ] {
            let usage = usage_json(args).expect("a usage error");

            assert!(usage.starts_with(r#"{"error":{"code":"usage","#), "{usage}");
        }
    }

    #[test]
    fn agent_history_takes_a_chat_by_id_username_or_me() {
        let history = |args: &[&str]| {
            let args = ["rtg", "agent", "history"].iter().chain(args);
            match Cli::parse_from(args).command_or_default() {
                Command::Agent {
                    command:
                        AgentCommand::History {
                            chat,
                            limit,
                            before,
                            after,
                            full_text,
                        },
                } => (chat, limit, before, after, full_text),
                other => panic!("expected agent history, got {other:?}"),
            }
        };

        assert_eq!(
            history(&["-1001234567890"]),
            (ChatAddress::Id(-1001234567890), 20, None, None, false)
        );
        assert_eq!(
            history(&[
                "@vasya",
                "--limit",
                "200",
                "--before",
                "55512340",
                "--full-text"
            ]),
            (
                ChatAddress::Username("vasya".to_owned()),
                200,
                Some(55512340),
                None,
                true
            )
        );
        assert_eq!(
            history(&["me", "--after", "7"]),
            (ChatAddress::Me, 20, None, Some(7), false)
        );
    }

    #[test]
    fn agent_history_refuses_a_title_both_directions_and_a_limit_above_the_maximum() {
        for args in [
            &["rtg", "agent", "history"][..],
            &["rtg", "agent", "history", "Vasya"],
            &["rtg", "agent", "history", "@"],
            &[
                "rtg", "agent", "history", "1", "--before", "5", "--after", "2",
            ],
            &["rtg", "agent", "history", "1", "--limit", "201"],
        ] {
            let usage = usage_json(args).expect("a usage error");

            assert!(usage.starts_with(r#"{"error":{"code":"usage","#), "{usage}");
        }
    }

    #[test]
    fn a_title_in_place_of_a_chat_is_answered_with_how_to_name_a_chat() {
        assert_eq!(
            usage_json(&["rtg", "agent", "history", "Vasya"]).as_deref(),
            Some(
                r#"{"error":{"code":"usage","message":"invalid value 'Vasya' for '<CHAT>': a chat is named by its ID, `@username` or `me`; find the ID of a chat by its title with `rtg agent chats --query`","hint":"Run `rtg agent --help` for the commands and their arguments."}}"#
            )
        );
    }

    #[test]
    fn a_mistake_in_an_agent_command_is_a_usage_error_in_json() {
        assert_eq!(
            usage_json(&["rtg", "agent", "bogus"]).as_deref(),
            Some(
                r#"{"error":{"code":"usage","message":"unrecognized subcommand 'bogus'","hint":"Run `rtg agent --help` for the commands and their arguments."}}"#
            )
        );
        assert_eq!(
            usage_json(&["rtg", "agent"]).as_deref(),
            Some(
                r#"{"error":{"code":"usage","message":"`rtg agent` needs a command","hint":"Run `rtg agent --help` for the commands and their arguments."}}"#
            )
        );
        assert!(usage_json(&[
            "rtg",
            "--config",
            "custom.toml",
            "agent",
            "whoami",
            "--bogus"
        ])
        .is_some());
    }

    #[test]
    fn agent_help_and_mistakes_outside_agent_commands_are_left_to_clap() {
        assert_eq!(usage_json(&["rtg", "agent", "--help"]), None);
        assert_eq!(usage_json(&["rtg", "bogus"]), None);
        assert_eq!(usage_json(&["rtg", "--config", "agent", "bogus"]), None);
    }
}
