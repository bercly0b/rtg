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

fn agent_command(args: &[&str]) -> AgentCommand {
    match Cli::parse_from(["rtg", "agent"].iter().chain(args)).command_or_default() {
        Command::Agent { command } => command,
        other => panic!("expected an agent command, got {other:?}"),
    }
}

#[test]
fn agent_unread_defaults_to_twenty_chats_of_the_main_list_with_ten_messages_each() {
    let unread = |args: &[&str]| match agent_command(args) {
        AgentCommand::Unread {
            list,
            chats,
            per_chat,
        } => (ChatListChoice::from(list), chats, per_chat),
        other => panic!("expected agent unread, got {other:?}"),
    };

    assert_eq!(unread(&["unread"]), (ChatListChoice::Main, 20, 10));
    assert_eq!(
        unread(&["unread", "--archive", "--chats", "100", "--per-chat", "50"]),
        (ChatListChoice::Archive, 100, 50)
    );
    assert_eq!(
        unread(&["unread", "--folder", "Work"]),
        (ChatListChoice::Folder("Work".to_owned()), 20, 10)
    );
}

#[test]
fn agent_search_takes_a_text_and_an_optional_chat_and_cursor() {
    let search = |args: &[&str]| match agent_command(args) {
        AgentCommand::Search {
            text,
            chat,
            limit,
            cursor,
            full_text,
        } => (text, chat, limit, cursor, full_text),
        other => panic!("expected agent search, got {other:?}"),
    };

    assert_eq!(
        search(&["search", "contract"]),
        ("contract".to_owned(), None, 20, None, false)
    );
    assert_eq!(
        search(&[
            "search",
            "-5 degrees",
            "--chat",
            "-1001234567890",
            "--limit",
            "100",
            "--cursor",
            "-7_a",
            "--full-text"
        ]),
        (
            "-5 degrees".to_owned(),
            Some(ChatAddress::Id(-1001234567890)),
            100,
            Some("-7_a".to_owned()),
            true
        )
    );
    assert_eq!(
        search(&["search", "--chat", "@vasya", "contract"]).1,
        Some(ChatAddress::Username("vasya".to_owned()))
    );
}

#[test]
fn agent_send_takes_a_chat_an_optional_text_and_a_message_to_reply_to() {
    let send = |args: &[&str]| match agent_command(args) {
        AgentCommand::Send {
            chat,
            text,
            reply_to,
        } => (chat, text, reply_to),
        other => panic!("expected agent send, got {other:?}"),
    };

    assert_eq!(
        send(&["send", "-1001234567890", "- see you at 7"]),
        (
            ChatAddress::Id(-1001234567890),
            Some("- see you at 7".to_owned()),
            None
        )
    );
    assert_eq!(
        send(&["send", "me", "--reply-to", "55512340"]),
        (ChatAddress::Me, None, Some(55512340))
    );
    assert_eq!(
        send(&["send", "@vasya", "yes", "--reply-to", "7"]),
        (
            ChatAddress::Username("vasya".to_owned()),
            Some("yes".to_owned()),
            Some(7)
        )
    );
}

#[test]
fn agent_mark_read_takes_a_chat() {
    assert!(matches!(
        agent_command(&["mark-read", "-1001234567890"]),
        AgentCommand::MarkRead {
            chat: ChatAddress::Id(-1001234567890)
        }
    ));
}

#[test]
fn the_new_commands_refuse_limits_above_the_maximum_titles_and_missing_arguments() {
    for args in [
        &["rtg", "agent", "unread", "--chats", "101"][..],
        &["rtg", "agent", "unread", "--per-chat", "51"],
        &["rtg", "agent", "unread", "--archive", "--folder", "Work"],
        &["rtg", "agent", "search"],
        &["rtg", "agent", "search", ""],
        &["rtg", "agent", "search", "contract", "--limit", "101"],
        &["rtg", "agent", "search", "contract", "--chat", "Vasya"],
        &["rtg", "agent", "send"],
        &["rtg", "agent", "send", "Vasya", "hi"],
        &["rtg", "agent", "mark-read"],
        &["rtg", "agent", "mark-read", "Vasya"],
    ] {
        let usage = usage_json(args).expect("a usage error");

        assert!(usage.starts_with(r#"{"error":{"code":"usage","#), "{usage}");
    }
}

#[test]
fn agent_search_takes_a_text_that_looks_like_one_of_its_flags_after_two_dashes() {
    assert!(matches!(
        agent_command(&["search", "--limit", "5", "--", "--limit"]),
        AgentCommand::Search { text, limit: 5, .. } if text == "--limit"
    ));
}

#[test]
fn the_agent_guide_has_a_section_for_every_agent_command() {
    use clap::Subcommand;

    let group = AgentCommand::augment_subcommands(clap::Command::new("agent"));

    for command in group.get_subcommands() {
        let heading = format!("### `rtg agent {}", command.get_name());
        assert!(
            crate::usecases::agent::GUIDE.contains(&heading),
            "the agent guide has no section {heading}`"
        );
    }
}
