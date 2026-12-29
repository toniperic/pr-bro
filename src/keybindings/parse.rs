use crossterm::event::KeyCode;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ParseError {
    #[error("empty key")]
    Empty,
    #[error("unknown key: {0:?}")]
    Unknown(String),
    #[error("modifiers are not supported (got {0:?})")]
    Modifier(String),
    #[error("chord bindings are not supported (got {0:?})")]
    Chord(String),
}

pub fn parse_key(s: &str) -> Result<KeyCode, ParseError> {
    if s.is_empty() {
        return Err(ParseError::Empty);
    }
    if s.len() > 1 && s.contains('+') {
        return Err(ParseError::Modifier(s.to_string()));
    }
    if s.contains(char::is_whitespace) {
        return Err(ParseError::Chord(s.to_string()));
    }

    // Single character (printable ASCII)
    if let &[b] = s.as_bytes() {
        if !b.is_ascii_control() {
            return Ok(KeyCode::Char(b as char));
        }
    }

    let lower = s.to_ascii_lowercase();

    // Function keys f1..f12
    if let Some(n @ 1..=12) = lower.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
        return Ok(KeyCode::F(n));
    }

    match lower.as_str() {
        "enter" => Ok(KeyCode::Enter),
        "tab" => Ok(KeyCode::Tab),
        "space" => Ok(KeyCode::Char(' ')),
        "esc" => Ok(KeyCode::Esc),
        "backspace" => Ok(KeyCode::Backspace),
        "home" => Ok(KeyCode::Home),
        "end" => Ok(KeyCode::End),
        "pageup" => Ok(KeyCode::PageUp),
        "pagedown" => Ok(KeyCode::PageDown),
        "insert" => Ok(KeyCode::Insert),
        "delete" => Ok(KeyCode::Delete),
        "left" => Ok(KeyCode::Left),
        "right" => Ok(KeyCode::Right),
        "up" => Ok(KeyCode::Up),
        "down" => Ok(KeyCode::Down),
        _ => Err(ParseError::Unknown(s.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_lowercase_letter() {
        assert_eq!(parse_key("a").unwrap(), KeyCode::Char('a'));
    }

    #[test]
    fn single_uppercase_letter_preserved() {
        assert_eq!(parse_key("S").unwrap(), KeyCode::Char('S'));
    }

    #[test]
    fn digit() {
        assert_eq!(parse_key("7").unwrap(), KeyCode::Char('7'));
    }

    #[test]
    fn punctuation() {
        assert_eq!(parse_key("/").unwrap(), KeyCode::Char('/'));
        assert_eq!(parse_key("+").unwrap(), KeyCode::Char('+'));
    }

    #[test]
    fn function_keys() {
        assert_eq!(parse_key("f1").unwrap(), KeyCode::F(1));
        assert_eq!(parse_key("F12").unwrap(), KeyCode::F(12));
    }

    #[test]
    fn named_keys() {
        assert_eq!(parse_key("enter").unwrap(), KeyCode::Enter);
        assert_eq!(parse_key("ESC").unwrap(), KeyCode::Esc);
        assert_eq!(parse_key("space").unwrap(), KeyCode::Char(' '));
        assert_eq!(parse_key("tab").unwrap(), KeyCode::Tab);
        assert_eq!(parse_key("backspace").unwrap(), KeyCode::Backspace);
        assert_eq!(parse_key("home").unwrap(), KeyCode::Home);
        assert_eq!(parse_key("end").unwrap(), KeyCode::End);
        assert_eq!(parse_key("pageup").unwrap(), KeyCode::PageUp);
        assert_eq!(parse_key("pagedown").unwrap(), KeyCode::PageDown);
        assert_eq!(parse_key("insert").unwrap(), KeyCode::Insert);
        assert_eq!(parse_key("delete").unwrap(), KeyCode::Delete);
        assert_eq!(parse_key("left").unwrap(), KeyCode::Left);
        assert_eq!(parse_key("right").unwrap(), KeyCode::Right);
        assert_eq!(parse_key("up").unwrap(), KeyCode::Up);
        assert_eq!(parse_key("down").unwrap(), KeyCode::Down);
    }

    #[test]
    fn empty_rejected() {
        assert_eq!(parse_key(""), Err(ParseError::Empty));
    }

    #[test]
    fn modifier_rejected() {
        assert!(matches!(parse_key("ctrl+x"), Err(ParseError::Modifier(_))));
        assert!(matches!(parse_key("alt+a"), Err(ParseError::Modifier(_))));
    }

    #[test]
    fn chord_rejected() {
        assert!(matches!(parse_key("g g"), Err(ParseError::Chord(_))));
    }

    #[test]
    fn unknown_name_rejected() {
        assert!(matches!(parse_key("meta"), Err(ParseError::Unknown(_))));
        assert!(matches!(parse_key("backtab"), Err(ParseError::Unknown(_))));
    }
}
