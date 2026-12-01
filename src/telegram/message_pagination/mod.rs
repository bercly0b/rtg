//! Paginated message fetching for TDLib's `getChatHistory`.
//!
//! TDLib documentation states: "For optimal performance, the number of
//! returned messages is chosen by TDLib and can be smaller than the
//! specified limit." This module accumulates results across multiple
//! calls until the requested amount is reached or TDLib has no more.

use std::collections::HashSet;

use crate::usecases::load_messages::MessagesSourceError;

/// Maximum messages per single TDLib `getChatHistory` call.
const TDLIB_PAGE_SIZE: usize = 100;

/// Safety cap on pagination rounds to avoid unbounded loops.
const MAX_PAGINATION_ROUNDS: usize = 5;

/// The largest `limit` of a single `getChatHistory` call that asks for newer
/// messages: its `offset` cannot go below -99.
const TDLIB_MAX_NEWER: usize = 99;

/// `(offset, limit)` of the `getChatHistory` call that returns a message
/// with its neighbours on both sides, up to `limit` messages in all: half of
/// them newer than the message.
pub fn around_window(limit: usize) -> (i32, i32) {
    let limit = limit.clamp(2, TDLIB_PAGE_SIZE);
    (-((limit / 2) as i32), limit as i32)
}

/// `(offset, limit)` of the `getChatHistory` call that returns the messages
/// right above `from_message_id`. The result may end with `from_message_id`
/// itself, which the caller drops.
pub fn newer_window(limit: usize) -> (i32, i32) {
    let limit = limit.clamp(1, TDLIB_MAX_NEWER) as i32;
    (-limit, limit)
}

/// A single page of raw TDLib messages.
///
/// `messages` must be in reverse chronological order (newest first),
/// matching TDLib's `getChatHistory` return order.
pub struct PageResult<M> {
    pub messages: Vec<M>,
}

/// Fetches messages page by page until `limit` is reached or the chat
/// history is exhausted.
///
/// `fetch_page` is called with `(from_message_id, page_limit)` and must
/// return a batch of messages ordered newest-first (as TDLib does).
/// `message_id` extracts the TDLib message id from a message.
///
/// TDLib's `from_message_id` parameter is inclusive — the message with
/// that ID is included in the result. This function deduplicates across
/// pages to avoid returning the same message twice.
///
/// Note: effective maximum is `TDLIB_PAGE_SIZE * MAX_PAGINATION_ROUNDS`
/// (currently 500). The upstream `LoadMessagesQuery` caps at 200.
///
/// Returns accumulated messages in newest-first order.
///
/// An error on the first page is returned as is. An error on a later page
/// stops pagination and returns the messages fetched so far: they are the
/// newest contiguous slice of history, and the next older-messages load
/// resumes from the oldest of them.
pub fn fetch_paginated<M, F, Id>(
    limit: usize,
    initial_from_message_id: i64,
    mut fetch_page: F,
    message_id: Id,
) -> Result<Vec<M>, MessagesSourceError>
where
    F: FnMut(i64, i32) -> Result<PageResult<M>, MessagesSourceError>,
    Id: Fn(&M) -> i64,
{
    let target = limit.min(TDLIB_PAGE_SIZE * MAX_PAGINATION_ROUNDS);
    let mut accumulated: Vec<M> = Vec::with_capacity(target);
    let mut seen_ids: HashSet<i64> = HashSet::with_capacity(target);
    let mut from_message_id: i64 = initial_from_message_id;

    for _round in 0..MAX_PAGINATION_ROUNDS {
        let remaining = target.saturating_sub(accumulated.len());
        if remaining == 0 {
            break;
        }
        let page_limit =
            i32::try_from(remaining.min(TDLIB_PAGE_SIZE)).unwrap_or(TDLIB_PAGE_SIZE as i32);

        let page = match fetch_page(from_message_id, page_limit) {
            Ok(page) => page,
            Err(error) if accumulated.is_empty() => return Err(error),
            Err(error) => {
                tracing::warn!(
                    ?error,
                    fetched = accumulated.len(),
                    "message history page failed; returning messages fetched so far"
                );
                break;
            }
        };

        if page.messages.is_empty() {
            break; // Chat history exhausted
        }

        // TDLib returns newest-first; the last element is the oldest in this batch.
        let oldest_id = page.messages.last().map(&message_id).unwrap_or(0);

        // TDLib's from_message_id is inclusive — deduplicate across pages.
        for msg in page.messages {
            if seen_ids.insert(message_id(&msg)) {
                accumulated.push(msg);
            }
        }

        from_message_id = oldest_id;
    }

    Ok(accumulated)
}

#[cfg(test)]
mod tests;
