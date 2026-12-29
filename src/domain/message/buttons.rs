/// One of the message buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageButton {
    pub label: String,
    pub action: ButtonAction,
}

/// What pressing a message button does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonAction {
    /// Sends `data` to the bot, which answers and may change the message.
    Callback {
        data: String,
    },
    Url(String),
    CopyText(String),
    User {
        user_id: i64,
        name: String,
    },
    Unsupported(UnsupportedButton),
}

/// A kind of message button RTG shows but cannot press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedButton {
    LoginUrl,
    WebApp,
    CallbackWithPassword,
    Game,
    Buy,
    SwitchInline,
}

impl ButtonAction {
    /// One line that tells what pressing the button does.
    pub fn hint(&self) -> String {
        match self {
            Self::Callback { .. } => "signal to the bot".to_owned(),
            Self::Url(url) => format!("link: {url}"),
            Self::CopyText(text) => format!("copy: {text}"),
            Self::User { name, .. } => format!("profile: {name}"),
            Self::Unsupported(kind) => format!("{}: not supported", kind.name()),
        }
    }

    pub fn is_supported(&self) -> bool {
        !matches!(self, Self::Unsupported(_))
    }
}

impl UnsupportedButton {
    pub fn name(self) -> &'static str {
        match self {
            Self::LoginUrl => "login link",
            Self::WebApp => "web app",
            Self::CallbackWithPassword => "signal with password",
            Self::Game => "game",
            Self::Buy => "payment",
            Self::SwitchInline => "inline query",
        }
    }
}
