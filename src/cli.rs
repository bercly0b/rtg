use std::{ffi::OsString, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};

mod agent;

pub use agent::AgentCommand;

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

impl Cli {
    /// Parses the process arguments. A mistake in an agent command is
    /// reported the way agent commands report errors; any other mistake, and
    /// `--help`, the way clap does.
    pub fn parse_or_exit() -> Result<Self, ExitCode> {
        let args: Vec<OsString> = std::env::args_os().collect();
        Self::try_parse_from(&args).map_err(|error| match agent::usage_error(&args, &error) {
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

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::{Cli, Command};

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
