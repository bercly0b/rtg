//! Keeps the warning marks of the chat list current: writes the TDLib updates
//! they derive from through to the cache and asks for a redraw of the list.

use std::sync::mpsc;

use tdlib_rs::types::{UpdateChatActionBar, User};

use super::update_loop::forward_update;
use crate::telegram::tdlib_cache::TdLibCache;
use crate::telegram::tdlib_updates::TdLibUpdate;

pub(super) fn apply_chat_action_bar(
    update_tx: &mpsc::Sender<TdLibUpdate>,
    cache: &TdLibCache,
    update: UpdateChatActionBar,
) {
    cache.update_chat_action_bar(update.chat_id, update.action_bar);
    forward_update(update_tx, TdLibUpdate::WarningMarkChanged);
}

/// `updateUser` comes on any change of a user, so the list is redrawn only
/// when Telegram set or lifted the user's scam or fake mark. A user seen for
/// the first time needs no redraw: TDLib sends it before the chat with it.
pub(super) fn apply_user(update_tx: &mpsc::Sender<TdLibUpdate>, cache: &TdLibCache, user: User) {
    let marks = scam_and_fake(&user);
    let previous = cache.upsert_user(user);
    if previous.is_some_and(|previous| scam_and_fake(&previous) != marks) {
        forward_update(update_tx, TdLibUpdate::WarningMarkChanged);
    }
}

fn scam_and_fake(user: &User) -> (bool, bool) {
    user.verification_status
        .as_ref()
        .map_or((false, false), |status| (status.is_scam, status.is_fake))
}
