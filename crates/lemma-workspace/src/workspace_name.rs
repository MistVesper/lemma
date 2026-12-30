use std::path::{Component, Path};

use lemma_core::FieldRule;

/// The longest file name Linux, Android, and macOS file systems accept, in UTF-8 bytes; the 255
/// UTF-16 units of Windows are never fewer.
const MAX_BYTES: usize = 255;
/// Names Windows reserves for devices, also when an extension follows.
const RESERVED_STEMS: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The trimmed name, which is a valid directory name on every supported system, or the rule
/// it broke.
pub(crate) fn validate_workspace_name(raw: &str) -> Result<String, FieldRule> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(FieldRule::Required);
    }
    if name.len() > MAX_BYTES {
        return Err(FieldRule::OutOfRange);
    }
    if name.ends_with('.')
        || name.contains(is_forbidden)
        || !is_single_component(name)
        || is_reserved(name)
    {
        return Err(FieldRule::Malformed);
    }
    Ok(name.to_owned())
}

fn is_forbidden(c: char) -> bool {
    c.is_control() || matches!(c, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*')
}

fn is_single_component(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    RESERVED_STEMS
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_portable_directory_name_is_trimmed_and_kept() {
        let longest = "a".repeat(255);
        let longest_multibyte = "字".repeat(85);
        for (raw, name) in [
            ("  notes  ", "notes"),
            ("项目 资料", "项目 资料"),
            ("v1.2_final-3", "v1.2_final-3"),
            (".config", ".config"),
            ("console", "console"),
            ("COM10", "COM10"),
            (&longest, &longest),
            (&longest_multibyte, &longest_multibyte),
        ] {
            assert_eq!(validate_workspace_name(raw).as_deref(), Ok(name), "{raw:?}");
        }
    }

    #[test]
    fn a_name_some_system_refuses_names_the_broken_rule() {
        let too_long = "a".repeat(256);
        let too_long_multibyte = format!("{}a", "字".repeat(85));
        for (raw, rule) in [
            ("", FieldRule::Required),
            (" \t ", FieldRule::Required),
            (&too_long, FieldRule::OutOfRange),
            (&too_long_multibyte, FieldRule::OutOfRange),
        ] {
            assert_eq!(validate_workspace_name(raw), Err(rule), "{raw:?}");
        }
        for raw in [
            ".",
            "..",
            "name.",
            "a/b",
            "/a",
            "../a",
            "a\\b",
            "C:",
            "a<b",
            "a>b",
            "a\"b",
            "a|b",
            "a?b",
            "a*b",
            "a\0b",
            "a\nb",
            "CON",
            "nul",
            "Aux.txt",
            "com1",
            "LPT9.tar.gz",
        ] {
            assert_eq!(
                validate_workspace_name(raw),
                Err(FieldRule::Malformed),
                "{raw:?}"
            );
        }
    }
}
