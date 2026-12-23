//! Runs one agent command as a one-shot process: agent access, the lock,
//! TDLib on the database the TUI uses, the answer, and a clean TDLib close.

use std::{
    io::{IsTerminal, Read},
    path::Path,
    process::ExitCode,
};

use crate::{
    cli::AgentCommand,
    infra::{
        config::{AgentAccess, FileConfigAdapter},
        contracts::ConfigAdapter,
        storage_layout::StorageLayout,
    },
    telegram::TelegramAdapter,
    usecases::{
        agent::{
            self, acquire_agent_command_lock, AgentError, ChatsQuery, HistoryFrom, HistoryQuery,
            SearchQuery, SendQuery, UnreadQuery, AGENT_LOCK_WAIT,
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
    // The two commands that work without Telegram work whatever the config
    // says, even a broken one.
    let command = match command {
        AgentCommand::Guide => return Ok(agent::GUIDE.trim_end().to_owned()),
        AgentCommand::Setup => {
            let home = dirs::home_dir()
                .ok_or_else(|| AgentError::internal("the home directory is not known"))?;
            let answer = agent::install_skill(&home)?;
            return serde_json::to_string(&answer).map_err(AgentError::internal);
        }
        command => command,
    };
    let access = FileConfigAdapter::new(config_path)
        .load()
        .map_err(AgentError::internal)?
        .agent
        .access;
    let command = match command {
        AgentCommand::Send {
            chat,
            text,
            reply_to,
        } => {
            agent::ensure_writing_allowed(access)?;
            let stdin = std::io::stdin();
            let text = message_text(text, stdin.is_terminal(), stdin)?;
            Prepared::Send(SendQuery::new(chat, text, reply_to)?)
        }
        AgentCommand::MarkRead { .. } => {
            agent::ensure_writing_allowed(access)?;
            Prepared::Other(command)
        }
        command => {
            agent::ensure_reading_allowed(access)?;
            Prepared::Other(command)
        }
    };

    let layout = StorageLayout::resolve().map_err(AgentError::internal)?;
    layout.ensure_dirs().map_err(AgentError::internal)?;
    let _lock = acquire_agent_command_lock(&layout, AGENT_LOCK_WAIT)?;

    let mut context = bootstrap::bootstrap(config_path).map_err(AgentError::internal)?;
    let answer = exclusive_telegram(&mut context.telegram)
        .map_err(AgentError::internal)
        .and_then(|telegram| match command {
            Prepared::Send(query) => {
                agent::answer(telegram, |telegram| agent::send(telegram, &query))
            }
            Prepared::Other(command) => run_on(telegram, command, access),
        });

    // The lock is released only after TDLib has flushed its database.
    if let Err(error) = context.telegram.close() {
        tracing::warn!(error = %error, "agent command: failed to close TDLib");
    }

    answer
}

/// A command whose arguments are checked and complete, before the lock and
/// TDLib.
enum Prepared {
    Send(SendQuery),
    Other(AgentCommand),
}

/// The text to send: the argument, or all of stdin without one.
fn message_text(
    argument: Option<String>,
    stdin_is_terminal: bool,
    mut stdin: impl Read,
) -> Result<String, AgentError> {
    if let Some(text) = argument {
        return Ok(text);
    }
    if stdin_is_terminal {
        return Err(AgentError::usage(
            "`rtg agent send` needs the text as an argument or on stdin",
        ));
    }

    let mut text = String::new();
    stdin
        .read_to_string(&mut text)
        .map_err(|_| AgentError::usage("the text on stdin is not UTF-8 text"))?;
    // `echo` and a here-document end the text with a line break of their own.
    Ok(text.trim_end_matches(['\n', '\r']).to_owned())
}

fn run_on(
    telegram: &mut TelegramAdapter,
    command: AgentCommand,
    access: AgentAccess,
) -> Result<String, AgentError> {
    match command {
        AgentCommand::Whoami => agent::answer(telegram, |telegram| agent::whoami(telegram, access)),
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
        AgentCommand::Unread {
            list,
            chats,
            per_chat,
        } => {
            let query = UnreadQuery {
                list: list.into(),
                chats,
                per_chat,
            };
            agent::answer(telegram, |telegram| agent::unread(telegram, &query))
        }
        AgentCommand::Search {
            text,
            chat,
            limit,
            cursor,
            full_text,
        } => {
            let query = SearchQuery {
                text,
                chat,
                limit,
                cursor,
                full_text,
            };
            agent::answer(telegram, |telegram| agent::search(telegram, &query))
        }
        AgentCommand::MarkRead { chat } => {
            agent::answer(telegram, |telegram| agent::mark_read(telegram, &chat))
        }
        AgentCommand::Send { .. } | AgentCommand::Setup | AgentCommand::Guide => Err(
            AgentError::internal("the command was not prepared before Telegram started"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use super::*;
    use crate::{
        test_support::env_lock,
        usecases::agent::{acquire_instance_lock_after_agent_commands, ChatAddress},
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
    fn the_guide_is_printed_with_access_off_and_without_the_lock() {
        with_temp_config_home(|root| {
            let config_path = root.join("config.toml");
            fs::write(&config_path, "[agent]\naccess = \"off\"\n").expect("config fixture");

            let guide = execute(Some(&config_path), AgentCommand::Guide).expect("guide");

            assert!(guide.starts_with("# RTG agent guide"));
            let layout = StorageLayout::resolve().expect("layout");
            assert!(!layout.agent_lock_file().exists());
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

    #[test]
    fn write_commands_are_refused_unless_access_is_all_before_stdin_the_lock_and_tdlib() {
        let commands = || {
            [
                AgentCommand::Send {
                    chat: ChatAddress::Me,
                    text: None,
                    reply_to: None,
                },
                AgentCommand::MarkRead {
                    chat: ChatAddress::Me,
                },
            ]
        };

        for (access, expected) in [
            ("", AgentError::write_not_allowed()),
            (
                "[agent]\naccess = \"read\"\n",
                AgentError::write_not_allowed(),
            ),
            (
                "[agent]\naccess = \"off\"\n",
                AgentError::agent_access_off(),
            ),
        ] {
            with_temp_config_home(|root| {
                let config_path = root.join("config.toml");
                fs::write(&config_path, access).expect("config fixture");

                for command in commands() {
                    let error = execute(Some(&config_path), command).expect_err("refused");

                    assert_eq!(error, expected);
                }
                let layout = StorageLayout::resolve().expect("layout");
                assert!(!layout.agent_lock_file().exists());
                assert!(!layout.tdlib_database_dir().exists());
            });
        }
    }

    #[test]
    fn a_text_too_long_for_one_message_is_refused_before_the_lock_and_tdlib() {
        with_temp_config_home(|root| {
            let config_path = root.join("config.toml");
            fs::write(&config_path, "[agent]\naccess = \"all\"\n").expect("config fixture");
            let command = AgentCommand::Send {
                chat: ChatAddress::Me,
                text: Some("x".repeat(4097)),
                reply_to: None,
            };

            let error = execute(Some(&config_path), command).expect_err("refused");

            assert_eq!(error, AgentError::message_too_long(4097));
            let layout = StorageLayout::resolve().expect("layout");
            assert!(!layout.agent_lock_file().exists());
            assert!(!layout.tdlib_database_dir().exists());
        });
    }

    #[test]
    fn the_text_to_send_is_the_argument_or_all_of_stdin() {
        let stdin = || "line one\nline two\n".as_bytes();

        assert_eq!(
            message_text(Some("hi".to_owned()), false, stdin()),
            Ok("hi".to_owned())
        );
        assert_eq!(
            message_text(None, false, stdin()),
            Ok("line one\nline two".to_owned())
        );
        assert_eq!(
            message_text(None, true, stdin()).expect_err("no text"),
            AgentError::usage("`rtg agent send` needs the text as an argument or on stdin")
        );
        assert_eq!(
            message_text(None, false, &[0xff_u8, 0xfe][..]).expect_err("not text"),
            AgentError::usage("the text on stdin is not UTF-8 text")
        );
    }
}
