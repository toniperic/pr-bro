use crate::keybindings::parse::parse_key;
use crate::keybindings::schema::KeyBinding;
use crossterm::event::KeyCode;

/// Validate keybindings against `reserved` (typically `tui::NORMAL_MODE_BUILTIN_KEYS`).
/// Returns every error at once so the user can fix them in one pass.
pub fn validate(bindings: &[KeyBinding], reserved: &[KeyCode]) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let mut seen: Vec<(KeyCode, &str)> = Vec::new();

    for (i, kb) in bindings.iter().enumerate() {
        let idx = i + 1;

        if kb.description.trim().is_empty() {
            errors.push(format!("keybinding #{}: description is empty", idx));
        }
        if kb.command.trim().is_empty() {
            errors.push(format!("keybinding #{}: command is empty", idx));
        }

        let code = match parse_key(&kb.key) {
            Ok(c) => c,
            Err(e) => {
                errors.push(format!("keybinding #{} (key={:?}): {}", idx, kb.key, e));
                continue;
            }
        };

        if reserved.contains(&code) {
            errors.push(format!(
                "keybinding #{} (key={:?}) conflicts with a built-in binding",
                idx, kb.key
            ));
            continue;
        }

        if let Some((_, prev)) = seen.iter().find(|(c, _)| c == &code) {
            errors.push(format!(
                "keybinding #{} (key={:?}) duplicates key from binding description={:?}",
                idx, kb.key, prev
            ));
            continue;
        }

        seen.push((code, &kb.description));
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kb(key: &str, desc: &str, cmd: &str) -> KeyBinding {
        KeyBinding {
            key: key.to_string(),
            description: desc.to_string(),
            command: cmd.to_string(),
            interactive: false,
        }
    }

    const TEST_RESERVED: &[KeyCode] = &[
        KeyCode::Char('q'),
        KeyCode::Char('s'),
        KeyCode::Tab,
        KeyCode::Enter,
    ];

    #[test]
    fn valid_bindings_pass() {
        let bindings = vec![kb("c", "Claude", "claude"), kb("y", "Copy", "pbcopy")];
        validate(&bindings, TEST_RESERVED).unwrap();
    }

    #[test]
    fn rejects_builtin_collision() {
        let bindings = vec![kb("q", "Quit custom", "foo")];
        let err = validate(&bindings, TEST_RESERVED).unwrap_err();
        assert_eq!(err.len(), 1);
        assert!(err[0].contains("conflicts with a built-in"));
    }

    #[test]
    fn rejects_duplicate_custom_keys() {
        let bindings = vec![kb("c", "One", "foo"), kb("c", "Two", "bar")];
        let err = validate(&bindings, TEST_RESERVED).unwrap_err();
        assert_eq!(err.len(), 1);
        assert!(err[0].contains("duplicates"));
    }

    #[test]
    fn rejects_empty_description() {
        let bindings = vec![kb("c", "", "foo")];
        let err = validate(&bindings, TEST_RESERVED).unwrap_err();
        assert!(err.iter().any(|m| m.contains("description is empty")));
    }

    #[test]
    fn rejects_empty_command() {
        let bindings = vec![kb("c", "d", "")];
        let err = validate(&bindings, TEST_RESERVED).unwrap_err();
        assert!(err.iter().any(|m| m.contains("command is empty")));
    }

    #[test]
    fn rejects_unparseable_key() {
        let bindings = vec![kb("ctrl+x", "d", "foo")];
        let err = validate(&bindings, TEST_RESERVED).unwrap_err();
        assert!(err[0].contains("modifiers are not supported"));
    }

    #[test]
    fn batches_multiple_errors() {
        let bindings = vec![
            kb("q", "collision", "foo"),
            kb("c", "", "bar"),
            kb("c", "dup", "baz"),
        ];
        let err = validate(&bindings, TEST_RESERVED).unwrap_err();
        assert_eq!(err.len(), 3);
    }

    #[test]
    fn shift_s_does_not_collide_with_lowercase_s() {
        let bindings = vec![kb("S", "Shift-s", "foo")];
        validate(&bindings, TEST_RESERVED).unwrap();
    }
}
