use lemma_core::wire::{ToolCallBlock, ToolResult};
use serde_json::{Map, Value};

use crate::code_language::code_language;
use crate::step_detail::{CodeDetail, StepDetail};
use crate::tool_argument::{non_empty_text, parse_object, text, tool_argument};
use crate::web_output;

/// What an answered tool call shows, and the web backend that answered it.
#[derive(Debug, PartialEq)]
pub(crate) struct ToolOutput {
    pub(crate) detail: StepDetail,
    pub(crate) via: Option<String>,
}

impl ToolOutput {
    pub(crate) fn plain(output: String) -> Self {
        Self {
            detail: StepDetail::Output(output),
            via: None,
        }
    }

    fn code(code: String, path: &str) -> Self {
        Self {
            detail: StepDetail::Code(CodeDetail {
                code,
                language: code_language(path),
            }),
            via: None,
        }
    }
}

/// Reads the `output` the model received and the details only clients receive. A failed call, an
/// unknown tool, and details of another form show the plain output.
pub(crate) fn read_tool_output(
    call: &ToolCallBlock,
    result: &ToolResult,
    output: String,
) -> ToolOutput {
    if result.is_error {
        return ToolOutput::plain(output);
    }
    let details = result.details.as_deref().unwrap_or_default();
    match call.name.as_str() {
        "read_file" => read_file(call, details, output),
        "write_file" => write_file(call, output),
        "web_search" => web_output::read_web_search(details, output),
        "web_fetch" => web_output::read_web_fetch(details, output),
        "shell" | "bash" => shell(details, output),
        _ => ToolOutput::plain(output),
    }
}

/// Whether the command behind `details` exited with a non-zero code or was stopped. The engine
/// reports both as an answered call, because the command itself ran.
pub(crate) fn command_failed(details: Option<&str>) -> bool {
    details.and_then(parse_object).is_some_and(|run| {
        failed_exit_code(&run).is_some() || non_empty_text(&run, "stopped").is_some()
    })
}

fn read_file(call: &ToolCallBlock, details: &str, output: String) -> ToolOutput {
    let path = parse_object(details)
        .and_then(|details| non_empty_text(&details, "path").map(str::to_owned))
        .unwrap_or_else(|| tool_argument(&call.name, &call.arguments));
    ToolOutput::code(serde_json::from_str(&output).unwrap_or(output), &path)
}

fn write_file(call: &ToolCallBlock, output: String) -> ToolOutput {
    let arguments = parse_object(&call.arguments);
    let Some(Value::String(content)) =
        arguments.and_then(|mut arguments| arguments.remove("content"))
    else {
        return ToolOutput::plain(output);
    };
    let path = tool_argument(&call.name, &call.arguments);
    ToolOutput::code(content, &path)
}

fn shell(details: &str, output: String) -> ToolOutput {
    let Some(run) = parse_object(details) else {
        return ToolOutput::plain(output);
    };
    let stopped = non_empty_text(&run, "stopped").map(|reason| format!("[{reason}]"));
    let failed_exit = failed_exit_code(&run).map(|code| format!("exit {code}"));
    let printed: Vec<&str> = [
        text(&run, "stdout"),
        text(&run, "stderr"),
        stopped.as_deref(),
        failed_exit.as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect();
    ToolOutput::plain(printed.join("\n"))
}

fn failed_exit_code(run: &Map<String, Value>) -> Option<i64> {
    run.get("exit_code")
        .and_then(Value::as_i64)
        .filter(|&code| code != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str, arguments: &str, output: &str, details: Option<&str>) -> ToolOutput {
        let call = ToolCallBlock {
            id: "c1".to_owned(),
            name: name.to_owned(),
            arguments: arguments.to_owned(),
        };
        let result = ToolResult {
            tool_call_id: "c1".to_owned(),
            tool_name: name.to_owned(),
            is_error: false,
            details: details.map(str::to_owned),
            started_at: None,
            finished_at: None,
        };
        read_tool_output(&call, &result, output.to_owned())
    }

    fn code(code: &str, language: Option<&str>) -> ToolOutput {
        ToolOutput {
            detail: StepDetail::Code(CodeDetail {
                code: code.to_owned(),
                language: language.map(str::to_owned),
            }),
            via: None,
        }
    }

    fn plain(output: &str) -> ToolOutput {
        ToolOutput::plain(output.to_owned())
    }

    #[test]
    fn read_file_shows_code_in_the_language_of_the_path_it_read() {
        let path = r#"{"path":"src/main.TS"}"#;
        for (arguments, output, details, expected) in [
            (path, "x", None, code("x", Some("ts"))),
            (
                path,
                "x",
                Some(r#"{"path":"b.rs"}"#),
                code("x", Some("rust")),
            ),
            (path, r#""a\nb""#, None, code("a\nb", Some("ts"))),
            (r#"{"path":"a.b/Makefile"}"#, "x", None, code("x", None)),
        ] {
            assert_eq!(read("read_file", arguments, output, details), expected);
        }
    }

    #[test]
    fn write_file_shows_the_written_content() {
        let arguments = r##"{"path":"README.md","content":"# Hello"}"##;

        assert_eq!(
            read("write_file", arguments, "ok", None),
            code("# Hello", Some("markdown"))
        );
        assert_eq!(
            read("write_file", r#"{"path":"a"}"#, "wrote 1 byte", None),
            plain("wrote 1 byte")
        );
    }

    #[test]
    fn a_command_joins_its_streams_and_names_a_failed_exit() {
        let stopped = r#"{"stdout":"out","stderr":"err","stopped":"timeout"}"#;
        let killed = r#"{"stdout":"out","stopped":"timeout","exit_code":137}"#;
        for (output, details, expected) in [
            ("out", Some(stopped), "out\nerr\n[timeout]"),
            ("out", Some(killed), "out\n[timeout]\nexit 137"),
            ("", Some(r#"{"stdout":"","exit_code":2}"#), "exit 2"),
            (
                "",
                Some(r#"{"stdout":"out","stderr":"err","exit_code":-1}"#),
                "out\nerr\nexit -1",
            ),
            ("", Some(r#"{"stdout":"out","exit_code":0}"#), "out"),
            ("", Some(r#"{"exit_code":0}"#), ""),
            (r#"{"name":"lemma"}"#, None, r#"{"name":"lemma"}"#),
        ] {
            for name in ["shell", "bash"] {
                assert_eq!(read(name, "{}", output, details), plain(expected), "{name}");
            }
        }
    }

    #[test]
    fn a_command_fails_on_a_non_zero_exit_or_a_stop() {
        for (details, expected) in [
            (Some(r#"{"exit_code":1}"#), true),
            (Some(r#"{"exit_code":-1}"#), true),
            (Some(r#"{"exit_code":null,"stopped":"aborted"}"#), true),
            (Some(r#"{"exit_code":0,"stopped":"timeout"}"#), true),
            (Some(r#"{"exit_code":0,"stopped":""}"#), false),
            (Some(r#"{"exit_code":0}"#), false),
            (Some(r#"{"exit_code":"1"}"#), false),
            (Some("{}"), false),
            (Some("exit_code: 1"), false),
            (None, false),
        ] {
            assert_eq!(command_failed(details), expected, "{details:?}");
        }
    }

    #[test]
    fn other_tools_show_their_output() {
        assert_eq!(read("custom", "{}", "done", Some("{}")), plain("done"));
    }
}
