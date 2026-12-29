use std::sync::mpsc;

use tdlib_rs::types::UpdateChatTitle;

use super::update_loop::forward_update;
use crate::telegram::tdlib_cache::TdLibCache;
use crate::telegram::tdlib_updates::TdLibUpdate;

pub(super) fn apply_chat_title(
    update_tx: &mpsc::Sender<TdLibUpdate>,
    cache: &TdLibCache,
    update: UpdateChatTitle,
) {
    cache.update_chat_title(update.chat_id, update.title.clone());
    forward_update(
        update_tx,
        TdLibUpdate::ChatTitle {
            chat_id: update.chat_id,
            title: update.title,
        },
    );
}
