use std::{ffi::OsString, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};

use crate::usecases::agent::AgentError;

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

    use super::{agent_usage_error, AgentCommand, Cli, Command};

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
