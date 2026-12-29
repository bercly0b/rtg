use super::*;

fn stub_resolve_name(sender: &tdlib_rs::enums::MessageSender) -> String {
    match sender {
        tdlib_rs::enums::MessageSender::User(u) => format!("User#{}", u.user_id),
        tdlib_rs::enums::MessageSender::Chat(c) => format!("Chat#{}", c.chat_id),
    }
}

fn make_emoji_reaction(emoji: &str, sender_ids: Vec<i64>) -> tdlib_rs::types::MessageReaction {
    tdlib_rs::types::MessageReaction {
        r#type: tdlib_rs::enums::ReactionType::Emoji(tdlib_rs::types::ReactionTypeEmoji {
            emoji: emoji.to_owned(),
        }),
        total_count: sender_ids.len() as i32,
        is_chosen: false,
        used_sender_id: None,
        recent_sender_ids: sender_ids
            .into_iter()
            .map(|id| {
                tdlib_rs::enums::MessageSender::User(tdlib_rs::types::MessageSenderUser {
                    user_id: id,
                })
            })
            .collect(),
    }
}

fn make_reactions(
    reactions: Vec<tdlib_rs::types::MessageReaction>,
) -> tdlib_rs::types::MessageReactions {
    tdlib_rs::types::MessageReactions {
        reactions,
        are_tags: false,
        paid_reactors: vec![],
        can_get_added_reactions: false,
    }
}

fn make_usernames(active: &[&str]) -> tdlib_rs::types::Usernames {
    tdlib_rs::types::Usernames {
        active_usernames: active.iter().map(|u| (*u).to_owned()).collect(),
        disabled_usernames: vec![],
        editable_username: active.first().map(|u| (*u).to_owned()).unwrap_or_default(),
        collectible_usernames: vec![],
    }
}

#[test]
fn user_author_uses_display_name_and_first_active_username() {
    let mut user = crate::telegram::tdlib_cache::tests::make_test_user(1, "Alice");
    user.last_name = "Smith".to_owned();
    user.usernames = Some(make_usernames(&["alice", "alice_alt"]));

    let author = user_author(&user.into());

    assert_eq!(author.name, "Alice Smith");
    assert_eq!(author.username.as_deref(), Some("alice"));
}

#[test]
fn user_author_without_usernames_has_no_username() {
    let user = crate::telegram::tdlib_cache::tests::make_test_user(1, "Alice");

    let author = user_author(&user.into());

    assert_eq!(author.name, "Alice");
    assert_eq!(author.username, None);
}

#[test]
fn user_author_with_only_disabled_usernames_has_no_username() {
    let mut user = crate::telegram::tdlib_cache::tests::make_test_user(1, "Alice");
    user.usernames = Some(make_usernames(&[]));

    assert_eq!(user_author(&user.into()).username, None);
}

#[test]
fn chat_author_uses_title_and_supergroup_username() {
    let chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "News");
    let mut supergroup = crate::telegram::tdlib_cache::tests::make_test_supergroup(2, false);
    supergroup.usernames = Some(make_usernames(&["news"]));

    let author = chat_author(&chat.into(), Some(&supergroup.into()));

    assert_eq!(author.name, "News");
    assert_eq!(author.username.as_deref(), Some("news"));
}

#[test]
fn chat_author_without_supergroup_has_no_username() {
    let chat = crate::telegram::tdlib_cache::tests::make_test_chat(1, "News");

    let author = chat_author(&chat.into(), None);

    assert_eq!(author.name, "News");
    assert_eq!(author.username, None);
}

#[test]
fn none_reactions_returns_empty() {
    let result = extract_inline_reactions(None, stub_resolve_name);
    assert!(result.is_empty());
}

#[test]
fn emoji_reaction_with_recent_sender() {
    let reactions = make_reactions(vec![make_emoji_reaction("👍", vec![42])]);
    let result = extract_inline_reactions(Some(&reactions), stub_resolve_name);

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].emoji, "👍");
    assert_eq!(result[0].sender_name, "User#42");
}

#[test]
fn no_recent_senders_skips_reaction() {
    let reactions = make_reactions(vec![make_emoji_reaction("🔥", vec![])]);
    let result = extract_inline_reactions(Some(&reactions), stub_resolve_name);

    assert!(result.is_empty());
}

#[test]
fn custom_emoji_mapped_to_star() {
    let reaction = tdlib_rs::types::MessageReaction {
        r#type: tdlib_rs::enums::ReactionType::CustomEmoji(
            tdlib_rs::types::ReactionTypeCustomEmoji {
                custom_emoji_id: 123,
            },
        ),
        total_count: 1,
        is_chosen: false,
        used_sender_id: None,
        recent_sender_ids: vec![tdlib_rs::enums::MessageSender::User(
            tdlib_rs::types::MessageSenderUser { user_id: 1 },
        )],
    };

    let reactions = make_reactions(vec![reaction]);
    let result = extract_inline_reactions(Some(&reactions), stub_resolve_name);

    assert_eq!(result[0].emoji, "⭐");
}

#[test]
fn paid_reaction_mapped_to_gem() {
    let reaction = tdlib_rs::types::MessageReaction {
        r#type: tdlib_rs::enums::ReactionType::Paid,
        total_count: 1,
        is_chosen: false,
        used_sender_id: None,
        recent_sender_ids: vec![tdlib_rs::enums::MessageSender::User(
            tdlib_rs::types::MessageSenderUser { user_id: 1 },
        )],
    };

    let reactions = make_reactions(vec![reaction]);
    let result = extract_inline_reactions(Some(&reactions), stub_resolve_name);

    assert_eq!(result[0].emoji, "💎");
}

#[test]
fn counts_none_returns_empty() {
    let result = extract_reaction_counts(None);
    assert!(result.is_empty());
}

#[test]
fn counts_extracted_without_recent_senders() {
    let reactions = make_reactions(vec![tdlib_rs::types::MessageReaction {
        r#type: tdlib_rs::enums::ReactionType::Emoji(tdlib_rs::types::ReactionTypeEmoji {
            emoji: "👍".to_owned(),
        }),
        total_count: 5,
        is_chosen: false,
        used_sender_id: None,
        recent_sender_ids: vec![],
    }]);
    let result = extract_reaction_counts(Some(&reactions));

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].emoji, "👍");
    assert_eq!(result[0].count, 5);
}

#[test]
fn counts_skip_zero_total() {
    let reactions = make_reactions(vec![make_emoji_reaction("🔥", vec![])]);
    let result = extract_reaction_counts(Some(&reactions));

    assert!(result.is_empty());
}

#[test]
fn counts_multiple_reactions() {
    let reactions = make_reactions(vec![
        make_emoji_reaction("👍", vec![1, 2]),
        make_emoji_reaction("❤", vec![3]),
    ]);
    let result = extract_reaction_counts(Some(&reactions));

    assert_eq!(result.len(), 2);
    assert_eq!(result[0].emoji, "👍");
    assert_eq!(result[0].count, 2);
    assert_eq!(result[1].emoji, "❤");
    assert_eq!(result[1].count, 1);
}

#[test]
fn multiple_reactions_flattened() {
    let reactions = make_reactions(vec![
        make_emoji_reaction("👍", vec![1, 2]),
        make_emoji_reaction("❤", vec![3]),
    ]);
    let result = extract_inline_reactions(Some(&reactions), stub_resolve_name);

    assert_eq!(result.len(), 3);
    assert_eq!(result[0].emoji, "👍");
    assert_eq!(result[0].sender_name, "User#1");
    assert_eq!(result[1].emoji, "👍");
    assert_eq!(result[1].sender_name, "User#2");
    assert_eq!(result[2].emoji, "❤");
    assert_eq!(result[2].sender_name, "User#3");
}
