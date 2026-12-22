use std::{ffi::OsString, path::PathBuf, process::ExitCode};

use clap::{Args, Parser, Subcommand};

use crate::usecases::agent::{AgentError, ChatListChoice, DEFAULT_CHATS_LIMIT, MAX_CHATS_LIMIT};

#[derive(Debug, Parser)]
#[command(name = "rtg", version, about = "RTG — Telegram TUI client")]
pub struct Cli {
    /// Path to config file (default: ~/.config/rtg/config.toml)
    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum Command {
    /// Start TUI shell
    Run,
    /// Logout/disconnect and reset local auth/session state
    Logout,
    /// Update rtg to the latest release (installs made by the release installer)
    Update,
    /// Commands for an AI agent: they answer in JSON and never open the TUI
    Agent {
        #[command(subcommand)]
        command: AgentCommand,
    },
}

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
        /// Keep the chats whose title or username matches; `@name` looks up
        /// exactly that username, also outside the chat lists
        #[arg(long, value_name = "TEXT")]
        query: Option<String>,
        /// The most chats to return
        #[arg(long, value_name = "N", default_value_t = DEFAULT_CHATS_LIMIT,
            value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_CHATS_LIMIT)))]
        limit: u32,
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

impl Cli {
    /// Parses the process arguments. A mistake in an agent command is
    /// reported the way agent commands report errors; any other mistake, and
    /// `--help`, the way clap does.
    pub fn parse_or_exit() -> Result<Self, ExitCode> {
        let args: Vec<OsString> = std::env::args_os().collect();
        Self::try_parse_from(&args).map_err(|error| match agent_usage_error(&args, &error) {
            Some(usage) => {
                eprintln!("{}", usage.to_json());
                ExitCode::from(usage.code.exit_code())
            }
            None => error.exit(),
        })
    }

    pub fn command_or_default(&self) -> Command {
        self.command.clone().unwrap_or(Command::Run)
    }
}

/// The usage error of an agent command; `None` when the arguments are not an
/// agent command, or clap is only showing help.
fn agent_usage_error(args: &[OsString], error: &clap::Error) -> Option<AgentError> {
    if !error.use_stderr() || !is_agent_invocation(args) {
        return None;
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

    use super::{agent_usage_error, AgentCommand, ChatListChoice, Cli, Command};

    fn usage_error(args: &[&str]) -> Option<String> {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        let error = Cli::try_parse_from(&args).expect_err("arguments should be rejected");
        agent_usage_error(&args, &error).map(|usage| usage.to_json())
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
            let usage = usage_error(args).expect("a usage error");

            assert!(usage.starts_with(r#"{"error":{"code":"usage","#), "{usage}");
        }
    }

    #[test]
    fn a_mistake_in_an_agent_command_is_a_usage_error_in_json() {
        assert_eq!(
            usage_error(&["rtg", "agent", "bogus"]).as_deref(),
            Some(
                r#"{"error":{"code":"usage","message":"unrecognized subcommand 'bogus'","hint":"Run `rtg agent --help` for the commands and their arguments."}}"#
            )
        );
        assert!(usage_error(&[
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
        assert_eq!(usage_error(&["rtg", "agent", "--help"]), None);
        assert_eq!(usage_error(&["rtg", "bogus"]), None);
        assert_eq!(usage_error(&["rtg", "--config", "agent", "bogus"]), None);
    }

    #[test]
    fn defaults_to_run_when_command_is_missing() {
        let cli = Cli::parse_from(["rtg"]);

        assert!(matches!(cli.command_or_default(), Command::Run));
    }

    #[test]
    fn parses_explicit_run_command() {
        let cli = Cli::parse_from(["rtg", "run", "--config", "custom.toml"]);

        assert!(matches!(cli.command_or_default(), Command::Run));
        assert_eq!(
            cli.config
                .as_deref()
                .map(|p| p.to_string_lossy().to_string()),
            Some("custom.toml".to_owned())
        );
    }

    #[test]
    fn parses_logout_command() {
        let cli = Cli::parse_from(["rtg", "logout"]);

        assert!(matches!(cli.command_or_default(), Command::Logout));
    }

    #[test]
    fn parses_update_command() {
        let cli = Cli::parse_from(["rtg", "update"]);

        assert!(matches!(cli.command_or_default(), Command::Update));
    }

    #[test]
    fn cli_exposes_version_from_cargo_pkg_version() {
        use clap::CommandFactory;

        let cmd = Cli::command();

        assert_eq!(cmd.get_version(), Some(env!("CARGO_PKG_VERSION")));
    }
}
