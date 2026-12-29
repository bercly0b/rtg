use tdlib_rs::enums::{InlineKeyboardButtonType, ReplyMarkup};

use crate::domain::message::{ButtonAction, MessageButton, UnsupportedButton};

/// Maps the inline keyboard of a message to its message buttons. Any other
/// reply markup belongs to the chat, not to the message, and gives none.
pub fn map_message_buttons(
    reply_markup: Option<&ReplyMarkup>,
    resolve_user_name: impl Fn(i64) -> Option<String>,
) -> Vec<Vec<MessageButton>> {
    let Some(ReplyMarkup::InlineKeyboard(keyboard)) = reply_markup else {
        return Vec::new();
    };
    keyboard
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|button| MessageButton {
                    label: button.text.clone(),
                    action: map_button_action(&button.r#type, &resolve_user_name),
                })
                .collect()
        })
        .collect()
}

fn map_button_action(
    button_type: &InlineKeyboardButtonType,
    resolve_user_name: impl Fn(i64) -> Option<String>,
) -> ButtonAction {
    use InlineKeyboardButtonType as Td;

    match button_type {
        Td::Callback(callback) => ButtonAction::Callback {
            data: callback.data.clone(),
        },
        Td::Url(url) => ButtonAction::Url(url.url.clone()),
        Td::CopyText(copy) => ButtonAction::CopyText(copy.text.clone()),
        Td::User(user) => ButtonAction::User {
            user_id: user.user_id,
            name: resolve_user_name(user.user_id)
                .unwrap_or_else(|| format!("User#{}", user.user_id)),
        },
        Td::LoginUrl(_) => ButtonAction::Unsupported(UnsupportedButton::LoginUrl),
        Td::WebApp(_) => ButtonAction::Unsupported(UnsupportedButton::WebApp),
        Td::CallbackWithPassword(_) => {
            ButtonAction::Unsupported(UnsupportedButton::CallbackWithPassword)
        }
        Td::CallbackGame => ButtonAction::Unsupported(UnsupportedButton::Game),
        Td::Buy => ButtonAction::Unsupported(UnsupportedButton::Buy),
        Td::SwitchInline(_) => ButtonAction::Unsupported(UnsupportedButton::SwitchInline),
    }
}
