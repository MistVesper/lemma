use crate::tool_argument;

/// The highlighting language of the file at `path`, when its extension names one.
pub(crate) fn code_language(path: &str) -> Option<String> {
    let (_, extension) = tool_argument::last_path_segment(path).rsplit_once('.')?;
    let language = match extension.to_lowercase().as_str() {
        "ts" => "ts",
        "tsx" => "tsx",
        "js" => "js",
        "jsx" => "jsx",
        "rs" => "rust",
        "py" => "python",
        "json" => "json",
        "md" => "markdown",
        "css" => "css",
        "html" => "html",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "sh" => "bash",
        "proto" => "protobuf",
        "kt" | "kts" => "kotlin",
        "sql" => "sql",
        _ => return None,
    };
    Some(language.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_of_the_file_name_selects_the_language() {
        for (path, expected) in [
            ("a.ts", Some("ts")),
            ("a.tsx", Some("tsx")),
            ("a.js", Some("js")),
            ("a.jsx", Some("jsx")),
            ("src/lib.rs", Some("rust")),
            ("a.py", Some("python")),
            ("a.json", Some("json")),
            ("README.MD", Some("markdown")),
            ("a.css", Some("css")),
            ("a.html", Some("html")),
            ("a.yaml", Some("yaml")),
            ("a.yml", Some("yaml")),
            ("a.toml", Some("toml")),
            ("a.sh", Some("bash")),
            ("a.proto", Some("protobuf")),
            ("a.kt", Some("kotlin")),
            ("build.gradle.kts", Some("kotlin")),
            ("a.sql", Some("sql")),
            ("a.bin", None),
            ("dir.rs/Makefile", None),
        ] {
            assert_eq!(code_language(path).as_deref(), expected, "{path}");
        }
    }
}
