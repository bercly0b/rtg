mod cache_lookup;
mod failures;
mod mention;
mod metadata;
mod pinned;
mod warning_mark;

use tdlib_rs::enums::ChatList;
use tdlib_rs::types::{Chat, User};

use crate::domain::chat::ChatType;
use crate::telegram::tdlib_auth::tests::FakeResolver;
use crate::telegram::tdlib_cache::tests::{make_test_chat, make_test_forum_topic, make_test_user};
use crate::telegram::tdlib_client::TdLibError;
use crate::usecases::list_chats::ListChatsSourceError;

use super::{build_summaries_from_ids, resolve_chat_list, summarize_public_chat};

const NO_FORCE: bool = false;
const MAIN_LIST: ChatList = ChatList::Main;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn make_online_user(id: i64, name: &str) -> User {
    let mut user = make_test_user(id, name);
    user.status =
        tdlib_rs::enums::UserStatus::Online(tdlib_rs::types::UserStatusOnline { expires: 9999 });
    user
}

fn make_group_chat(id: i64, title: &str) -> Chat {
    let mut chat = make_test_chat(id, title);
    chat.r#type = tdlib_rs::enums::ChatType::BasicGroup(tdlib_rs::types::ChatTypeBasicGroup {
        basic_group_id: id,
    });
    chat
}

fn make_supergroup_chat(chat_id: i64, supergroup_id: i64, title: &str) -> Chat {
    let mut chat = make_test_chat(chat_id, title);
    chat.r#type = tdlib_rs::enums::ChatType::Supergroup(tdlib_rs::types::ChatTypeSupergroup {
        supergroup_id,
        is_channel: false,
    });
    chat
}

fn make_unread_forum_chat(chat_id: i64, supergroup_id: i64, chat_unread: i32) -> Chat {
    let mut chat = make_supergroup_chat(chat_id, supergroup_id, "Forum");
    chat.unread_count = chat_unread;
    chat
}

fn make_message_from_user(user_id: i64) -> tdlib_rs::types::Message {
    tdlib_rs::types::Message {
        id: 1000,
        sender_id: tdlib_rs::enums::MessageSender::User(tdlib_rs::types::MessageSenderUser {
            user_id,
        }),
        chat_id: 0,
        sending_state: None,
        scheduling_state: None,
        is_outgoing: false,
        is_pinned: false,
        is_from_offline: false,
        can_be_saved: true,
        has_timestamped_media: false,
        is_channel_post: false,
        is_paid_star_suggested_post: false,
        is_paid_ton_suggested_post: false,
        contains_unread_mention: false,
        date: 1_700_000_000,
        edit_date: 0,
        forward_info: None,
        import_info: None,
        interaction_info: None,
        unread_reactions: vec![],
        fact_check: None,
        suggested_post_info: None,
        reply_to: None,
        topic_id: None,
        self_destruct_type: None,
        self_destruct_in: 0.0,
        auto_delete_in: 0.0,
        via_bot_user_id: 0,
        sender_business_bot_user_id: 0,
        sender_boost_count: 0,
        paid_message_star_count: 0,
        author_signature: String::new(),
        media_album_id: 0,
        effect_id: 0,
        restriction_info: None,
        summary_language_code: String::new(),
        content: tdlib_rs::enums::MessageContent::MessageText(tdlib_rs::types::MessageText {
            text: tdlib_rs::types::FormattedText {
                text: "test message".to_owned(),
                entities: vec![],
            },
            link_preview: None,
            link_preview_options: None,
        }),
        reply_markup: None,
    }
}
