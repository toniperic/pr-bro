use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeyBinding {
    pub key: String,
    pub description: String,
    pub command: String,
    #[serde(default)]
    pub interactive: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_minimal_binding() {
        let yaml = "key: c\ndescription: Open in Claude\ncommand: claude \"review\"\n";
        let kb: KeyBinding = serde_saphyr::from_str(yaml).unwrap();
        assert_eq!(kb.key, "c");
        assert_eq!(kb.description, "Open in Claude");
        assert_eq!(kb.command, "claude \"review\"");
        assert!(!kb.interactive);
    }

    #[test]
    fn deserializes_interactive_true() {
        let yaml = "key: c\ndescription: d\ncommand: foo\ninteractive: true\n";
        let kb: KeyBinding = serde_saphyr::from_str(yaml).unwrap();
        assert!(kb.interactive);
    }

    #[test]
    fn rejects_unknown_fields() {
        let yaml = "key: c\ndescription: d\ncommand: foo\nunknown: true\n";
        let err = serde_saphyr::from_str::<KeyBinding>(yaml);
        assert!(err.is_err());
    }
}
