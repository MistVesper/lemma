use std::collections::BTreeMap;
use std::env;

use chrono::{DateTime, FixedOffset};
use lemma_store::session::ContextUpdate;

/// What the context sources read.
struct ContextInputs<'run> {
    directories: &'run [String],
    shell: &'run str,
    /// Now, in the time zone of the host.
    now: DateTime<FixedOffset>,
}

/// A fact about the session or its host that can change between turns.
struct ContextSource {
    /// Tag that encloses the value.
    key: &'static str,
    collect: fn(&ContextInputs<'_>) -> String,
}

/// Every source, in the order the model reads them.
const SOURCES: [ContextSource; 5] = [
    ContextSource {
        key: "directories",
        collect: |inputs| inputs.directories.join("\n"),
    },
    ContextSource {
        key: "os",
        collect: |_| env::consts::OS.to_owned(),
    },
    ContextSource {
        key: "shell",
        collect: |inputs| inputs.shell.to_owned(),
    },
    ContextSource {
        key: "current_date",
        collect: |inputs| inputs.now.date_naive().to_string(),
    },
    ContextSource {
        key: "timezone",
        collect: |inputs| format!("UTC{}", inputs.now.offset()),
    },
];

/// The whole context of a turn that starts `now` and runs commands in `shell`, or `None` when `recorded`, the last update
/// on its branch, still holds.
pub(crate) fn changed_context(
    recorded: Option<&ContextUpdate>,
    directories: &[String],
    shell: &str,
    now: DateTime<FixedOffset>,
) -> Option<ContextUpdate> {
    let inputs = ContextInputs {
        directories,
        shell,
        now,
    };
    let current = SOURCES.map(|source| (source.key, (source.collect)(&inputs)));
    let elements: String = current
        .iter()
        .map(|(key, value)| format!("<{key}>{value}</{key}>\n"))
        .collect();
    let values: BTreeMap<_, _> = current
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    let holds = recorded.is_some_and(|recorded| recorded.values == values);
    (!holds).then(|| ContextUpdate {
        values,
        text: format!("<environment_context>\n{elements}</environment_context>"),
    })
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::error::Error;

    use chrono::{DateTime, FixedOffset};

    use super::changed_context;

    fn directories(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|&path| path.to_owned()).collect()
    }

    #[test]
    fn the_context_lists_every_source_with_the_local_date() -> Result<(), Box<dyn Error>> {
        let now = DateTime::parse_from_rfc3339("2026-03-01T02:30:00+08:00")?;

        let context =
            changed_context(None, &directories(&["/a", "/b"]), "pwsh", now).ok_or("no context")?;

        assert_eq!(
            context.text,
            format!(
                "<environment_context>\n\
                 <directories>/a\n/b</directories>\n\
                 <os>{}</os>\n\
                 <shell>pwsh</shell>\n\
                 <current_date>2026-03-01</current_date>\n\
                 <timezone>UTC+08:00</timezone>\n\
                 </environment_context>",
                env::consts::OS,
            )
        );
        assert_eq!(context.values["current_date"], "2026-03-01");
        assert_eq!(context.values.len(), 5);
        Ok(())
    }

    #[test]
    fn only_a_changed_value_makes_a_new_context() -> Result<(), Box<dyn Error>> {
        let morning = DateTime::parse_from_rfc3339("2026-03-01T08:00:00+08:00")?;
        let evening = DateTime::parse_from_rfc3339("2026-03-01T23:59:59+08:00")?;
        let next_day = DateTime::parse_from_rfc3339("2026-03-02T00:00:00+08:00")?;
        let moved = morning.with_timezone(&FixedOffset::east_opt(9 * 3600).ok_or("no offset")?);
        let bound = directories(&["/a"]);
        let recorded = changed_context(None, &bound, "bash", morning).ok_or("no context")?;
        let changed = |paths: &[String], now| changed_context(Some(&recorded), paths, "bash", now);

        assert_eq!(changed(&bound, evening), None);
        assert!(changed(&bound, next_day).is_some(), "another date");
        assert!(changed(&bound, moved).is_some(), "another time zone");
        assert!(
            changed(&directories(&["/a", "/b"]), evening).is_some(),
            "another directory"
        );
        assert!(
            changed_context(Some(&recorded), &bound, "zsh", evening).is_some(),
            "another shell"
        );
        Ok(())
    }
}
