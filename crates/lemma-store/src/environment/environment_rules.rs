use std::collections::HashSet;
use std::env;

use lemma_core::wire::{EnvVar, ShellOption};
use lemma_core::{Field, FieldRule, FieldViolation};

/// The trimmed id of the chosen shell, or `None` when `raw` is blank. Appends a violation to
/// `violations` when the shell is not one of `available`.
pub(super) fn valid_shell(
    raw: Option<&str>,
    available: &[ShellOption],
    violations: &mut Vec<FieldViolation>,
) -> Option<String> {
    let id = raw.map(str::trim).filter(|id| !id.is_empty())?;
    if !available.iter().any(|shell| shell.id == id) {
        let violation = FieldViolation::new(Field::EnvironmentShell, FieldRule::Malformed);
        violations.push(violation);
    }
    Some(id.to_owned())
}

/// The trimmed directories in search order. Appends the violation of each invalid row to
/// `violations`.
pub(super) fn valid_extra_path(
    raw: &[String],
    violations: &mut Vec<FieldViolation>,
) -> Vec<String> {
    let mut seen = HashSet::with_capacity(raw.len());
    let mut directories = Vec::with_capacity(raw.len());
    for (directory, index) in raw.iter().zip(0..) {
        let directory = directory.trim();
        if let Some(rule) = broken_rule(directory, is_path_entry, &mut seen) {
            let field = Field::EnvironmentPath { index };
            violations.push(FieldViolation::new(field, rule));
        }
        directories.push(directory.to_owned());
    }
    directories
}

/// The variables with trimmed names and untouched values. Appends the violations of each
/// invalid row to `violations`.
pub(super) fn valid_variables(raw: &[EnvVar], violations: &mut Vec<FieldViolation>) -> Vec<EnvVar> {
    let mut seen = HashSet::with_capacity(raw.len());
    let mut variables = Vec::with_capacity(raw.len());
    for (variable, index) in raw.iter().zip(0..) {
        let key = variable.key.trim();
        if let Some(rule) = broken_rule(key, is_variable_name, &mut seen) {
            let field = Field::EnvironmentVariableKey { index };
            violations.push(FieldViolation::new(field, rule));
        }
        if variable.value.contains('\0') {
            let field = Field::EnvironmentVariableValue { index };
            violations.push(FieldViolation::new(field, FieldRule::Malformed));
        }
        variables.push(EnvVar {
            key: key.to_owned(),
            value: variable.value.clone(),
        });
    }
    variables
}

/// The rule that `text` breaks in a list whose earlier valid rows are `seen`.
fn broken_rule<'row>(
    text: &'row str,
    is_well_formed: fn(&str) -> bool,
    seen: &mut HashSet<&'row str>,
) -> Option<FieldRule> {
    if text.is_empty() {
        return Some(FieldRule::Required);
    }
    if !is_well_formed(text) {
        return Some(FieldRule::Malformed);
    }
    (!seen.insert(text)).then_some(FieldRule::Taken)
}

/// Whether `text` fits in one `PATH` entry of the host.
fn is_path_entry(text: &str) -> bool {
    !text.contains(['\0', '\r', '\n']) && env::join_paths([text]).is_ok()
}

fn is_variable_name(text: &str) -> bool {
    !text.starts_with(|c: char| c.is_ascii_digit())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
