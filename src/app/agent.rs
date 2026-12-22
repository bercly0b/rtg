//! Runs one agent command as a one-shot process: agent access, the lock,
//! TDLib on the database the TUI uses, the answer, and a clean TDLib close.

use std::{path::Path, process::ExitCode};

use crate::{
    cli::AgentCommand,
    infra::{config::FileConfigAdapter, contracts::ConfigAdapter, storage_layout::StorageLayout},
    usecases::{
        agent::{
            self, acquire_agent_command_lock, AgentError, ChatsQuery, HistoryFrom, HistoryQuery,
            AGENT_LOCK_WAIT,
        },
        bootstrap,
    },
};

use super::exclusive_telegram;

pub(super) fn run(config_path: Option<&Path>, command: AgentCommand) -> ExitCode {
    match execute(config_path, command) {
        Ok(answer) => {
            println!("{answer}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", error.to_json());
            ExitCode::from(error.code.exit_code())
        }
    }
}

fn execute(config_path: Option<&Path>, command: AgentCommand) -> Result<String, AgentError> {
    let access = FileConfigAdapter::new(config_path)
        .load()
        .map_err(AgentError::internal)?
        .agent
        .access;
    agent::ensure_reading_allowed(access)?;

    let layout = StorageLayout::resolve().map_err(AgentError::internal)?;
    layout.ensure_dirs().map_err(AgentError::internal)?;
    let _lock = acquire_agent_command_lock(&layout, AGENT_LOCK_WAIT)?;

    let mut context = bootstrap::bootstrap(config_path).map_err(AgentError::internal)?;
    let answer = exclusive_telegram(&mut context.telegram)
        .map_err(AgentError::internal)
        .and_then(|telegram| match command {
            AgentCommand::Whoami => {
                agent::answer(telegram, |telegram| agent::whoami(telegram, access))
            }
            AgentCommand::Folders => agent::answer(telegram, agent::folders),
            AgentCommand::Chats {
                list,
                unread,
                query,
                limit,
            } => {
                let query = ChatsQuery {
                    list: list.into(),
                    unread,
                    query,
                    limit,
                };
                agent::answer(telegram, |telegram| agent::chats(telegram, &query))
            }
            AgentCommand::History {
                chat,
                limit,
                before,
                after,
                full_text,
            } => {
                let query = HistoryQuery {
                    chat,
                    limit,
                    from: match (before, after) {
                        (Some(message_id), _) => HistoryFrom::Before(message_id),
                        (None, Some(message_id)) => HistoryFrom::After(message_id),
                        (None, None) => HistoryFrom::Newest,
                    },
                    full_text,
                };
                agent::answer(telegram, |telegram| agent::history(telegram, &query))
            }
        });

    // The lock is released only after TDLib has flushed its database.
    if let Err(error) = context.telegram.close() {
        tracing::warn!(error = %error, "agent command: failed to close TDLib");
    }

    answer
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use super::*;
    use crate::{
        test_support::env_lock, usecases::agent::acquire_instance_lock_after_agent_commands,
    };

    /// Runs `test` with the RTG config directory in a temporary place.
    fn with_temp_config_home(test: impl FnOnce(&Path)) {
        let _guard = env_lock();
        let root = tempfile::tempdir().expect("temp dir should be creatable");
        let old_xdg = env::var_os("XDG_CONFIG_HOME");
        // SAFETY: env is guarded by process-wide test mutex.
        unsafe { env::set_var("XDG_CONFIG_HOME", root.path()) };

        test(root.path());

        // SAFETY: restoring env while guard is held.
        unsafe {
            match old_xdg {
                Some(value) => env::set_var("XDG_CONFIG_HOME", value),
                None => env::remove_var("XDG_CONFIG_HOME"),
            }
        }
    }

    #[test]
    fn access_off_refuses_the_command_before_the_lock_and_tdlib() {
        with_temp_config_home(|root| {
            let config_path = root.join("config.toml");
            fs::write(&config_path, "[agent]\naccess = \"off\"\n").expect("config fixture");

            let error = execute(Some(&config_path), AgentCommand::Whoami).expect_err("refused");

            assert_eq!(error, AgentError::agent_access_off());
            let layout = StorageLayout::resolve().expect("layout");
            assert!(!layout.agent_lock_file().exists());
            assert!(!layout.tdlib_database_dir().exists());
        });
    }

    #[test]
    fn a_running_tui_fails_the_command_before_tdlib_starts() {
        with_temp_config_home(|root| {
            let config_path = root.join("config.toml");
            fs::write(&config_path, "").expect("config fixture");
            let layout = StorageLayout::resolve().expect("layout");
            layout.ensure_dirs().expect("layout dirs");
            let _tui = acquire_instance_lock_after_agent_commands(&layout, AGENT_LOCK_WAIT)
                .expect("free lock");

            let error = execute(Some(&config_path), AgentCommand::Whoami).expect_err("refused");

            assert_eq!(error, AgentError::tui_running());
            assert!(!layout.tdlib_database_dir().exists());
        });
    }
}
