use std::borrow::Cow;

/// Keeps the exit code of a failed program, which `-Command` turns into 1. Unlike `exit`, it
/// lets PowerShell write the tables it still holds back.
const KEEP_EXIT_CODE: &str =
    "if (-not $?) { $Host.SetShouldExit($(if ($LASTEXITCODE) { $LASTEXITCODE } else { 1 })) }";

/// `command` as a script that exits with the code of its last statement when that fails. A
/// script of named blocks stays as it is, because no statement may follow them.
pub(super) fn keeping_exit_code(command: &str) -> Cow<'_, str> {
    if has_named_blocks(command) {
        Cow::Borrowed(command)
    } else {
        Cow::Owned(format!("{command}\n{KEEP_EXIT_CODE}"))
    }
}

fn has_named_blocks(script: &str) -> bool {
    let mut rest = skip_blank(script);
    loop {
        let after_header = if rest.starts_with('[') {
            skip_group(rest)
        } else {
            let (word, tail) = split_word(rest);
            match word.to_ascii_lowercase().as_str() {
                "using" => after(tail, ['\n', ';']),
                "param" if skip_blank(tail).starts_with('(') => skip_group(skip_blank(tail)),
                "begin" | "process" | "end" | "clean" | "dynamicparam" => {
                    return skip_blank(tail).starts_with('{');
                }
                _ => return false,
            }
        };
        rest = skip_blank(after_header);
    }
}

/// Skips white space and comments.
fn skip_blank(script: &str) -> &str {
    let mut rest = script.trim_start();
    while let Some(tail) = skip_comment(rest) {
        rest = tail.trim_start();
    }
    rest
}

fn skip_comment(script: &str) -> Option<&str> {
    if let Some(block) = script.strip_prefix("<#") {
        return Some(block.split_once("#>").map_or("", |(_, tail)| tail));
    }
    script.strip_prefix('#').map(|line| after(line, ['\n']))
}

/// Skips the bracketed group `script` starts with, over the brackets in its strings and comments.
fn skip_group(script: &str) -> &str {
    let mut depth = 0_usize;
    let mut rest = script;
    while let Some(first) = rest.chars().next() {
        if let Some(tail) = skip_comment(rest) {
            rest = tail;
            continue;
        }
        rest = &rest[first.len_utf8()..];
        match first {
            '\'' => rest = after(rest, ['\'']),
            '"' => rest = skip_double_quoted(rest),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return rest;
                }
            }
            _ => {}
        }
    }
    rest
}

fn skip_double_quoted(script: &str) -> &str {
    let mut chars = script.chars();
    while let Some(next) = chars.next() {
        match next {
            '`' => {
                chars.next();
            }
            '"' => break,
            _ => {}
        }
    }
    chars.as_str()
}

fn split_word(script: &str) -> (&str, &str) {
    let end = script
        .find(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .unwrap_or(script.len());
    script.split_at(end)
}

/// The part of `script` after the first of `ends`, or nothing without one.
fn after<const N: usize>(script: &str, ends: [char; N]) -> &str {
    script.split_once(ends).map_or("", |(_, tail)| tail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_of_named_blocks_stays_as_it_is() {
        for script in [
            "begin { 1 } end { 2 }",
            "  # note {\n<# more\n#> PROCESS\n{ 1 }",
            "param($x) process { $x }",
            "using namespace System.IO\nparam()\nend { 1 }",
            "using namespace System.IO; clean { 1 }",
            "[CmdletBinding()]\nparam([string]$x = \"`\")\", $y = ')' <# ( #> # don't (\n)\ndynamicparam { 1 }",
        ] {
            assert_eq!(keeping_exit_code(script), script);
        }
    }

    #[test]
    fn any_other_script_keeps_its_exit_code() {
        for script in [
            "",
            "npm test",
            "# begin { 1 }",
            "<# open",
            "process | Where-Object { $_.Id }",
            "clean-build { 1 }",
            "param($x) $x",
            "param",
            "[int]$x = 3; { 1 }",
            "[Console]::Write(\"open",
            "[Console",
            "using namespace System.IO",
            "function f { process { 1 } }",
        ] {
            assert_eq!(
                keeping_exit_code(script),
                format!("{script}\n{KEEP_EXIT_CODE}")
            );
        }
    }
}
