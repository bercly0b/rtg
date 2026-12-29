use crate::usecases::background::{BackgroundTaskResult, TaskDispatcher};

use super::{
    attachments, button_picker, chat_list, forum, forwarding, global_search, mentions,
    message_jump, message_results, pinned_messages, popups, self_update, OrchestratorCtx,
};

pub(super) fn handle_background_result<D: TaskDispatcher>(
    ctx: &mut OrchestratorCtx<'_, D>,
    result: BackgroundTaskResult,
) {
    match result {
        BackgroundTaskResult::ChatListLoaded {
            list,
            result,
            all_loaded,
        } => chat_list::handle_chat_list_loaded(
            &mut ctx.shell,
            ctx.chat_list_loads,
            list,
            result,
            all_loaded,
        ),
        BackgroundTaskResult::ForumUnreadCountsLoaded { counts } => {
            chat_list::handle_forum_unread_counts_loaded(
                &mut ctx.shell,
                ctx.chat_list_loads,
                counts,
            )
        }
        BackgroundTaskResult::AddChatToListFailed { chat_id, list } => {
            chat_list::handle_add_chat_to_list_failed(
                &mut ctx.shell,
                ctx.chat_list_loads,
                chat_id,
                list,
            )
        }
        BackgroundTaskResult::MentionResolved { username, result } => {
            mentions::handle_mention_resolved(&mut ctx.shell, ctx.open_chat_sync, &username, result)
        }
        BackgroundTaskResult::MessageLocated { location, result } => {
            message_jump::handle_message_located(
                &mut ctx.shell,
                ctx.open_chat_sync,
                location,
                result,
            )
        }
        BackgroundTaskResult::ForumTopicsLoaded { chat_id, result } => {
            let Some(forum_list) = ctx.shell.state.forum_topic_list_mut() else {
                tracing::debug!(
                    chat_id,
                    "background: forum topics result with no open forum"
                );
                return;
            };
            if forum_list.parent_chat_id() != chat_id {
                tracing::debug!(
                    chat_id,
                    open_forum = forum_list.parent_chat_id(),
                    "background: discarding stale forum topics result"
                );
                return;
            }
            match result {
                Ok(topics) => {
                    tracing::debug!(
                        chat_id,
                        count = topics.len(),
                        "background: forum topics loaded"
                    );
                    forum_list.set_ready(topics);
                    forum::title_open_topic(&mut ctx.shell);
                }
                Err(error) => {
                    tracing::warn!(
                        chat_id,
                        code = error.code,
                        "background: forum topics load failed"
                    );
                    forum_list.set_error();
                }
            }
        }
        BackgroundTaskResult::MessagesLoaded {
            chat_id,
            topic_id,
            result,
        } => message_results::handle_messages_loaded(
            &mut ctx.shell,
            ctx.open_chat_sync,
            chat_id,
            topic_id,
            result,
        ),
        BackgroundTaskResult::OlderMessagesLoaded {
            chat_id,
            topic_id,
            from_message_id,
            result,
        } => message_results::handle_older_messages_loaded(
            &mut ctx.shell,
            ctx.open_chat_sync,
            chat_id,
            topic_id,
            from_message_id,
            result,
        ),
        BackgroundTaskResult::NewerMessagesLoaded {
            chat_id,
            topic_id,
            from_message_id,
            result,
        } => message_jump::handle_newer_messages_loaded(
            &mut ctx.shell,
            ctx.open_chat_sync,
            chat_id,
            topic_id,
            from_message_id,
            result,
        ),
        BackgroundTaskResult::MessagesAroundLoaded {
            chat_id,
            topic_id,
            message_id,
            result,
        } => message_jump::handle_messages_around_loaded(
            &mut ctx.shell,
            ctx.open_chat_sync,
            chat_id,
            topic_id,
            message_id,
            result,
        ),
        BackgroundTaskResult::MessageSent {
            chat_id,
            topic_id,
            message,
            result,
        } => {
            message_results::handle_message_sent(&mut ctx.shell, chat_id, topic_id, message, result)
        }
        BackgroundTaskResult::MessageEdited {
            chat_id,
            message_id,
            original_text,
            result,
        } => message_results::handle_message_edited(
            &mut ctx.shell,
            chat_id,
            message_id,
            original_text,
            result,
        ),
        BackgroundTaskResult::MessageSentRefreshCompleted {
            chat_id,
            topic_id,
            result,
        } => message_results::handle_message_sent_refresh_completed(
            &mut ctx.shell,
            ctx.open_chat_sync,
            chat_id,
            topic_id,
            result,
        ),
        BackgroundTaskResult::AttachmentSent {
            chat_id,
            topic_id,
            attachment,
            probe_tool_missing,
            result,
        } => attachments::handle_attachment_sent(
            &mut ctx.shell,
            chat_id,
            topic_id,
            attachment,
            probe_tool_missing,
            result,
        ),
        BackgroundTaskResult::FilesListed {
            listing_id,
            entries,
        } => attachments::handle_files_listed(&mut ctx.shell, listing_id, entries),
        BackgroundTaskResult::FileListingFinished { listing_id, error } => {
            attachments::handle_file_listing_finished(&mut ctx.shell, listing_id, error)
        }
        BackgroundTaskResult::DirRead { dir, result } => {
            attachments::handle_dir_read(&mut ctx.shell, &dir, result)
        }
        BackgroundTaskResult::VoiceSendFailed {
            chat_id,
            pending_id,
        } => {
            tracing::warn!(chat_id, "background: voice send failed, rolling back");
            if ctx.shell.state.open_chat().chat_id() == Some(chat_id) {
                ctx.shell.state.open_chat_mut().remove_message(pending_id);
            }
        }
        BackgroundTaskResult::ChatSubtitleLoaded { chat_id, result } => {
            if ctx.shell.state.open_chat().chat_id() == Some(chat_id) {
                match result {
                    Ok(subtitle) => {
                        tracing::debug!(chat_id, ?subtitle, "chat subtitle resolved");
                        ctx.shell.state.open_chat_mut().set_chat_subtitle(subtitle);
                    }
                    Err(e) => {
                        tracing::debug!(
                            chat_id,
                            error = ?e,
                            "chat subtitle resolution failed"
                        );
                    }
                }
            }
        }
        BackgroundTaskResult::ChatInfoLoaded { subject, result } => {
            popups::handle_chat_info_loaded(&mut ctx.shell, &subject, result)
        }
        BackgroundTaskResult::MessagesPrefetched { chat_id, result } => {
            message_results::handle_messages_prefetched(
                &mut ctx.shell,
                ctx.open_chat_sync,
                chat_id,
                result,
            )
        }
        BackgroundTaskResult::MessageInfoLoaded {
            chat_id,
            message_id,
            result,
        } => popups::handle_message_info_loaded(&mut ctx.shell, chat_id, message_id, result),
        BackgroundTaskResult::AvailableReactionsLoaded {
            chat_id,
            message_id,
            result,
        } => popups::handle_available_reactions_loaded(&mut ctx.shell, chat_id, message_id, result),
        BackgroundTaskResult::CallbackQueryAnswered { result } => {
            button_picker::handle_callback_query_answered(&mut ctx.shell, result)
        }
        BackgroundTaskResult::OpenFileFailed { stderr } => {
            let hint = if stderr.is_empty() {
                "Failed to open file. Configure [open] in ~/.config/rtg/config.toml".to_owned()
            } else {
                format!("Open failed: {stderr}")
            };
            tracing::warn!(stderr, "background: open file failed");
            ctx.shell.state.set_notification(&hint);
        }
        BackgroundTaskResult::FileSaved { file_id, file_name } => {
            ctx.downloads.pending_saves.remove(&file_id);
            tracing::info!(file_name, "background: file saved to downloads");
            ctx.shell
                .state
                .set_notification(format!("Saved: {file_name}"));
        }
        BackgroundTaskResult::FileSaveFailed { file_id, error } => {
            ctx.downloads.pending_saves.remove(&file_id);
            tracing::warn!(error, "background: file save failed");
            ctx.shell
                .state
                .set_notification(format!("Save failed: {error}"));
        }
        BackgroundTaskResult::ChatsFound {
            query,
            scope,
            result,
        } => global_search::handle_chats_found(&mut ctx.shell, &query, scope, result),
        BackgroundTaskResult::UsernameLookedUp {
            query,
            username,
            result,
        } => global_search::handle_username_looked_up(&mut ctx.shell, &query, username, result),
        BackgroundTaskResult::MessagesFound {
            chat,
            query,
            offset,
            result,
        } => global_search::handle_messages_found(&mut ctx.shell, chat, &query, &offset, result),
        BackgroundTaskResult::ForwardabilityChecked { message, result } => {
            forwarding::handle_forwardability_checked(
                &mut ctx.shell,
                ctx.open_chat_sync,
                message,
                result,
            )
        }
        BackgroundTaskResult::MessageForwarded {
            chat_id,
            topic_id,
            forward,
            comment_sent,
            result,
        } => forwarding::handle_message_forwarded(
            &mut ctx.shell,
            chat_id,
            topic_id,
            *forward,
            comment_sent,
            result,
        ),
        BackgroundTaskResult::PinnedMessageCountLoaded { chat, result } => {
            pinned_messages::handle_count_loaded(&mut ctx.shell, chat, result)
        }
        BackgroundTaskResult::PinnedMessagesLoaded {
            chat,
            offset,
            result,
        } => pinned_messages::handle_pinned_messages_loaded(&mut ctx.shell, chat, &offset, result),
        BackgroundTaskResult::UpdateAvailable(update) => {
            ctx.shell.state.set_available_update(update);
        }
        BackgroundTaskResult::SelfUpdateInstalling { version } => {
            self_update::handle_self_update_installing(&mut ctx.shell, version);
        }
        BackgroundTaskResult::SelfUpdateFinished(result) => {
            self_update::handle_self_update_finished(&mut ctx.shell, result);
        }
    }
}
