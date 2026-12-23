use serde::Serialize;

use crate::{
    domain::chat::ChatSummary,
    usecases::{
        chat_lifecycle::{ChatLifecycle, ChatReadMarker},
        global_search::GlobalSearchSource,
        list_forum_topics::{ForumTopicsSource, DEFAULT_FORUM_TOPIC_PAGE_SIZE},
    },
};

use super::{
    chat::ChatRefJson, write_log_line, AccountSource, AgentError, ChatAddress, ChatDirectory,
};

#[derive(Debug, Serialize)]
pub struct MarkReadAnswer {
    chat: ChatRefJson,
    marked_read: bool,
    was_unread: u32,
}

pub fn mark_read<S>(source: &S, chat: &ChatAddress) -> Result<MarkReadAnswer, AgentError>
where
    S: ChatDirectory
        + GlobalSearchSource
        + AccountSource
        + ChatLifecycle
        + ChatReadMarker
        + ForumTopicsSource,
{
    let found = chat.resolve(source)?;
    let summary = source
        .chat_summary(found.chat_id)
        .ok_or_else(|| AgentError::chat_not_found(chat))?;
    let was_unread = mark_chat_read(source, &summary, ForumScope::EveryTopic)?;
    tracing::info!("{}", write_log_line("mark-read", found.chat_id, None));

    Ok(MarkReadAnswer {
        chat: ChatRefJson::from(found),
        marked_read: true,
        was_unread,
    })
}

/// A chat, or a forum topic of it, to mark as read up to its newest message.
struct ReadTarget {
    topic_id: Option<i32>,
    newest_message_id: i64,
    unread_count: u32,
}

/// The topics of a forum to mark as read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ForumScope {
    EveryTopic,
    /// The topic a message went to; General when it named none.
    TopicOf(Option<i32>),
}

/// Marks the chat as read up to the newest message `chat` knows of, a forum
/// in the topics of `scope` that have something unread. Returns how many
/// messages were unread: for a forum the sum over those topics, because its
/// own count is not to be trusted.
pub(super) fn mark_chat_read<S>(
    source: &S,
    chat: &ChatSummary,
    scope: ForumScope,
) -> Result<u32, AgentError>
where
    S: ChatLifecycle + ChatReadMarker + ForumTopicsSource,
{
    let chat_id = chat.chat_id;
    let targets: Vec<ReadTarget> = if chat.is_forum {
        source
            .list_forum_topics(chat_id, DEFAULT_FORUM_TOPIC_PAGE_SIZE)
            .map_err(|_| AgentError::internal("Telegram did not return the forum topics."))?
            .into_iter()
            .filter(|topic| topic.unread_count > 0)
            .filter(|topic| match scope {
                ForumScope::EveryTopic => true,
                ForumScope::TopicOf(Some(topic_id)) => topic.topic_id == topic_id,
                ForumScope::TopicOf(None) => topic.is_general,
            })
            .filter_map(|topic| {
                Some(ReadTarget {
                    topic_id: Some(topic.topic_id),
                    newest_message_id: topic.last_message_id?,
                    unread_count: topic.unread_count,
                })
            })
            .collect()
    } else {
        chat.last_message_id
            .map(|newest_message_id| ReadTarget {
                topic_id: None,
                newest_message_id,
                unread_count: chat.unread_count,
            })
            .into_iter()
            .collect()
    };
    if targets.is_empty() {
        return Ok(0);
    }

    let not_marked = |_| AgentError::internal("Telegram did not mark the chat as read.");
    // TDLib marks messages as read only in a chat that is open.
    source.open_chat(chat_id).map_err(not_marked)?;
    let marked = targets.iter().try_for_each(|target| {
        source.mark_messages_read(chat_id, target.topic_id, vec![target.newest_message_id])
    });
    if source.close_chat(chat_id).is_err() {
        tracing::warn!(chat_id, "agent command: the chat did not close");
    }
    marked.map_err(not_marked)?;

    Ok(targets.iter().map(|target| target.unread_count).sum())
}
