use serde_json::{Map, Value};

/// The short text that names what a call to tool `name` works on: its path, command, query, or
/// URL, else the raw `arguments`.
pub(crate) fn tool_argument(name: &str, arguments: &str) -> String {
    argument_key(name)
        .and_then(|key| {
            let parsed = parse_object(arguments)?;
            non_empty_text(&parsed, key).map(str::to_owned)
        })
        .unwrap_or_else(|| arguments.to_owned())
}

/// The last non-empty segment of `path` split at slashes and backslashes, else `path` itself.
pub(crate) fn last_path_segment(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .find(|segment| !segment.is_empty())
        .unwrap_or(path)
}

/// `json` parsed as an object; `None` when it holds anything else.
pub(crate) fn parse_object(json: &str) -> Option<Map<String, Value>> {
    serde_json::from_str(json).ok()
}

/// The string at `key` of `object`; `None` when it is absent or not a string.
pub(crate) fn text<'object>(
    object: &'object Map<String, Value>,
    key: &str,
) -> Option<&'object str> {
    object.get(key)?.as_str()
}

/// The string at `key` of `object`; `None` when it is absent, not a string, or empty.
pub(crate) fn non_empty_text<'object>(
    object: &'object Map<String, Value>,
    key: &str,
) -> Option<&'object str> {
    text(object, key).filter(|text| !text.is_empty())
}

fn argument_key(name: &str) -> Option<&'static str> {
    match name {
        "read_file" | "write_file" => Some("path"),
        "shell" | "bash" => Some("command"),
        "web_search" => Some("query"),
        "web_fetch" => Some("url"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_tools_show_the_argument_they_work_on() {
        for (name, arguments, expected) in [
            ("read_file", r#"{"path":"src/app.ts"}"#, "src/app.ts"),
            (
                "write_file",
                r#"{"path":"notes.txt","content":"hi"}"#,
                "notes.txt",
            ),
            ("shell", r#"{"command":"git status"}"#, "git status"),
            ("bash", r#"{"command":"git status"}"#, "git status"),
            ("web_search", r#"{"query":"lemma"}"#, "lemma"),
            (
                "web_fetch",
                r#"{"url":"https://example.com"}"#,
                "https://example.com",
            ),
            ("custom_tool", r#"{"x":1}"#, r#"{"x":1}"#),
            ("read_file", r#"{"path":""}"#, r#"{"path":""}"#),
            ("shell", r#"{"command":42}"#, r#"{"command":42}"#),
            ("read_file", "not-json", "not-json"),
            ("read_file", "[1,2]", "[1,2]"),
        ] {
            assert_eq!(tool_argument(name, arguments), expected, "{name}");
        }
    }

    #[test]
    fn the_last_segment_skips_trailing_separators() {
        for (path, expected) in [
            ("C:\\work\\project\\main.rs", "main.rs"),
            ("/usr/local/bin/", "bin"),
            ("plain", "plain"),
            ("/", "/"),
        ] {
            assert_eq!(last_path_segment(path), expected, "{path}");
        }
    }
}
