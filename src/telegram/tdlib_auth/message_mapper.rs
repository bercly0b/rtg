use std::sync::Arc;

use crate::domain::message::Message;

use super::message_resolution::{fill_reply_previews, map_message};
use super::TdLibAuthBackend;
use crate::telegram::chat_updates::MessageMapper;
use crate::telegram::tdlib_client::TdLibClient;

impl TdLibAuthBackend {
    /// Creates a `MessageMapper` that can be shared with the chat updates monitor.
    pub fn create_message_mapper(&self) -> Arc<dyn MessageMapper> {
        Arc::new(TdLibMessageMapper {
            client: Arc::clone(&self.client),
        })
    }
}

/// Maps raw TDLib messages to domain `Message` types the same way the
/// history does.
struct TdLibMessageMapper {
    client: Arc<TdLibClient>,
}

impl MessageMapper for TdLibMessageMapper {
    fn map_message(&self, raw: &tdlib_rs::types::Message) -> Message {
        let mut mapped = [map_message(&*self.client, raw)];
        fill_reply_previews(&self.client, std::slice::from_ref(raw), &mut mapped);
        let [mapped] = mapped;
        mapped
    }
}
