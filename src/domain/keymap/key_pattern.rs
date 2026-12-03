#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyPattern {
    Single { key: String, ctrl: bool },
    Sequence(Vec<String>),
}

impl KeyPattern {
    pub fn single(key: impl Into<String>) -> Self {
        Self::Single {
            key: key.into(),
            ctrl: false,
        }
    }

    pub fn single_ctrl(key: impl Into<String>) -> Self {
        Self::Single {
            key: key.into(),
            ctrl: true,
        }
    }

    pub fn sequence(keys: Vec<impl Into<String>>) -> Self {
        Self::Sequence(keys.into_iter().map(Into::into).collect())
    }

    pub fn display_label(&self) -> String {
        match self {
            Self::Single { key, ctrl: true } => format!("Ctrl+{}", key.to_uppercase()),
            Self::Single { key, ctrl: false } => match key.as_str() {
                "enter" => "Enter".to_owned(),
                "esc" => "Esc".to_owned(),
                "backspace" => "Backspace".to_owned(),
                "delete" => "Delete".to_owned(),
                "left" => "Left".to_owned(),
                "right" => "Right".to_owned(),
                "home" => "Home".to_owned(),
                "end" => "End".to_owned(),
                _ => key.clone(),
            },
            Self::Sequence(keys) => keys.join(""),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        if let Some(rest) = s.strip_prefix("Ctrl+") {
            return Some(Self::single_ctrl(rest.to_lowercase()));
        }
        if let Some(rest) = s.strip_prefix("ctrl+") {
            return Some(Self::single_ctrl(rest.to_lowercase()));
        }
        let lower = s.to_lowercase();
        match lower.as_str() {
            "enter" | "esc" | "backspace" | "delete" | "left" | "right" | "home" | "end" => {
                return Some(Self::single(lower));
            }
            _ => {}
        }
        let chars: Vec<char> = s.chars().collect();
        if chars.len() > 1 && chars.iter().all(|c| c.is_alphanumeric()) {
            return Some(Self::Sequence(
                chars.iter().map(|c| c.to_string()).collect(),
            ));
        }
        if chars.len() == 1 {
            return Some(Self::single(s));
        }
        None
    }
}
