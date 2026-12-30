use super::{
    chat_info_state::ChatInfoSubject,
    message::{LinkTarget, Message, MessageSender},
    selectable_list::SelectableList,
};

/// One row of the info picker: whose chat info popup it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InfoPickerEntry {
    /// The sender or someone mentioned.
    Subject {
        /// The sender's name or `@username`; the popup is titled with it
        /// while it loads.
        label: String,
        subject: ChatInfoSubject,
    },
    OriginalSender {
        name: String,
        subject: ChatInfoSubject,
    },
    /// An original sender Telegram names without telling the account, so no
    /// chat info popup can be shown.
    HiddenOriginalSender { name: String },
}

/// Lists whose chat info popup a message can show: its sender first, then
/// the original sender of a forwarded message, then its mentions in text
/// order, each one once. An original sender with the sender's ID is left
/// out. A mention of either stays, as nothing tells that it is the same
/// account before the lookup.
///
/// Empty for a message whose sender is unknown.
pub fn info_entries(message: &Message) -> Vec<InfoPickerEntry> {
    let Some(sender) = message.sender else {
        return Vec::new();
    };
    let mut entries = vec![InfoPickerEntry::Subject {
        label: message.sender_name.clone(),
        subject: sender_subject(sender),
    }];
    if let Some(forward) = &message.forward_info {
        let name = forward.sender_name.clone();
        match forward.sender {
            Some(original) if original == sender => {}
            Some(original) => entries.push(InfoPickerEntry::OriginalSender {
                name,
                subject: sender_subject(original),
            }),
            None => entries.push(InfoPickerEntry::HiddenOriginalSender { name }),
        }
    }
    for link in &message.links {
        let LinkTarget::Mention(username) = &link.target else {
            continue;
        };
        let entry = InfoPickerEntry::Subject {
            label: link.target.label(),
            subject: ChatInfoSubject::Mention(username.clone()),
        };
        if !entries.contains(&entry) {
            entries.push(entry);
        }
    }
    entries
}

fn sender_subject(sender: MessageSender) -> ChatInfoSubject {
    match sender {
        MessageSender::User(user_id) => ChatInfoSubject::User(user_id),
        MessageSender::Chat(chat_id) => ChatInfoSubject::Chat(chat_id),
    }
}

/// The sender of one message, its original sender and those it mentions,
/// offered when there is more than the sender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoPickerState {
    entries: SelectableList<InfoPickerEntry>,
}

impl InfoPickerState {
    pub fn new(entries: Vec<InfoPickerEntry>) -> Self {
        let mut list = SelectableList::default();
        list.replace(entries, None);
        Self { entries: list }
    }

    pub fn entries(&self) -> &[InfoPickerEntry] {
        self.entries.items()
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.entries.selected_index()
    }

    pub fn selected(&self) -> Option<&InfoPickerEntry> {
        self.entries.selected()
    }

    pub fn select_next(&mut self) {
        self.entries.select_next();
    }

    pub fn select_previous(&mut self) {
        self.entries.select_previous();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::message::{ForwardInfo, MessageMedia, MessageStatus, TextLink};

    fn forwarded(
        sender: MessageSender,
        original_sender: Option<MessageSender>,
        targets: Vec<LinkTarget>,
    ) -> Message {
        let mut message = message(Some(sender), targets);
        message.forward_info = Some(ForwardInfo {
            sender_name: "Bob".to_owned(),
            sender: original_sender,
            origin: None,
        });
        message
    }

    fn message(sender: Option<MessageSender>, targets: Vec<LinkTarget>) -> Message {
        Message {
            buttons: Vec::new(),
            id: 1,
            sender,
            sender_name: "Alice".to_owned(),
            text: String::new(),
            timestamp_ms: 0,
            is_outgoing: false,
            media: MessageMedia::None,
            status: MessageStatus::Delivered,
            file_info: None,
            call_info: None,
            reply_to: None,
            forward_info: None,
            reaction_count: 0,
            links: targets
                .into_iter()
                .map(|target| TextLink {
                    offset: 0,
                    length: 0,
                    target,
                })
                .collect(),
            is_edited: false,
            is_service: false,
        }
    }

    fn mention(username: &str) -> LinkTarget {
        LinkTarget::Mention(username.to_owned())
    }

    fn mention_entry(username: &str) -> InfoPickerEntry {
        InfoPickerEntry::Subject {
            label: format!("@{username}"),
            subject: ChatInfoSubject::Mention(username.to_owned()),
        }
    }

    fn sender_entry(subject: ChatInfoSubject) -> InfoPickerEntry {
        InfoPickerEntry::Subject {
            label: "Alice".to_owned(),
            subject,
        }
    }

    #[test]
    fn message_without_mentions_offers_only_its_sender() {
        let entries = info_entries(&message(Some(MessageSender::User(7)), vec![]));

        assert_eq!(entries, [sender_entry(ChatInfoSubject::User(7))]);
    }

    #[test]
    fn chat_sender_is_offered_as_a_chat() {
        let entries = info_entries(&message(Some(MessageSender::Chat(-100)), vec![]));

        assert_eq!(entries, [sender_entry(ChatInfoSubject::Chat(-100))]);
    }

    #[test]
    fn mentions_follow_the_sender_in_text_order_without_repeats_or_links() {
        let entries = info_entries(&message(
            Some(MessageSender::User(7)),
            vec![
                mention("bob"),
                LinkTarget::Url("https://example.com".to_owned()),
                mention("carol"),
                mention("bob"),
            ],
        ));

        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0], sender_entry(ChatInfoSubject::User(7)));
        assert_eq!(entries[1..], [mention_entry("bob"), mention_entry("carol")]);
    }

    #[test]
    fn forwarded_message_offers_the_original_sender_between_the_sender_and_mentions() {
        let entries = info_entries(&forwarded(
            MessageSender::User(7),
            Some(MessageSender::User(8)),
            vec![mention("bob")],
        ));

        assert_eq!(
            entries,
            [
                sender_entry(ChatInfoSubject::User(7)),
                InfoPickerEntry::OriginalSender {
                    name: "Bob".to_owned(),
                    subject: ChatInfoSubject::User(8),
                },
                mention_entry("bob"),
            ]
        );
    }

    #[test]
    fn original_sender_that_is_a_chat_is_offered_as_a_chat() {
        let entries = info_entries(&forwarded(
            MessageSender::User(7),
            Some(MessageSender::Chat(-100)),
            vec![],
        ));

        assert_eq!(
            entries[1],
            InfoPickerEntry::OriginalSender {
                name: "Bob".to_owned(),
                subject: ChatInfoSubject::Chat(-100),
            }
        );
    }

    #[test]
    fn original_sender_with_a_hidden_account_is_offered_by_name() {
        let entries = info_entries(&forwarded(MessageSender::User(7), None, vec![]));

        assert_eq!(
            entries,
            [
                sender_entry(ChatInfoSubject::User(7)),
                InfoPickerEntry::HiddenOriginalSender {
                    name: "Bob".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn original_sender_who_is_the_sender_is_offered_once() {
        for sender in [MessageSender::User(7), MessageSender::Chat(-100)] {
            let entries = info_entries(&forwarded(sender, Some(sender), vec![]));

            assert_eq!(entries.len(), 1, "{sender:?}");
        }
    }

    #[test]
    fn message_with_unknown_sender_offers_nobody() {
        assert!(info_entries(&message(None, vec![mention("bob")])).is_empty());
    }

    #[test]
    fn picker_opens_on_the_sender_and_stops_at_both_ends() {
        let mut picker = InfoPickerState::new(info_entries(&message(
            Some(MessageSender::User(7)),
            vec![mention("bob")],
        )));
        assert_eq!(picker.selected_index(), Some(0));

        picker.select_previous();
        assert_eq!(picker.selected_index(), Some(0));

        picker.select_next();
        picker.select_next();
        assert_eq!(picker.selected(), Some(&mention_entry("bob")));
    }
}
