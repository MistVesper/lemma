use std::path::PathBuf;

use crate::tool::host_shell::{CommandForm, HostShell};

use super::ShellSearch;

const ARGS: &[&str] = &["-c"];

/// The shells found on the host, the preferred one first and the default one last.
pub(in crate::tool) fn installed_shells(search: &ShellSearch) -> Vec<HostShell> {
    let find = |id: &'static str, label: &'static str| {
        let usual = ["/bin", "/usr/bin"].map(|dir| PathBuf::from(dir).join(id));
        let program = search.first_file(search.on_path(id).into_iter().chain(usual))?;
        Some(HostShell {
            id,
            label,
            program,
            args: ARGS,
            command_form: CommandForm::Argument,
        })
    };
    let found = [
        find("bash", "Bash"),
        find("zsh", "Zsh"),
        Some(default_shell(search)),
    ];
    found.into_iter().flatten().collect()
}

/// The POSIX shell, started by name when it is in neither of its usual places.
pub(in crate::tool) fn default_shell(search: &ShellSearch) -> HostShell {
    let candidates = ["/bin/sh", "/system/bin/sh"].map(PathBuf::from);
    HostShell {
        id: "sh",
        label: "POSIX sh",
        program: search
            .first_file(candidates)
            .unwrap_or_else(|| PathBuf::from("sh")),
        args: ARGS,
        command_form: CommandForm::Argument,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn found(is_file: fn(&Path) -> bool) -> Vec<(&'static str, String)> {
        let search = ShellSearch {
            variable: |name| (name == "PATH").then(|| "relative:/opt/bin".into()),
            is_file,
        };
        installed_shells(&search)
            .into_iter()
            .map(|shell| (shell.id, shell.program.display().to_string()))
            .collect()
    }

    fn owned(shells: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        shells
            .iter()
            .map(|&(id, program)| (id, program.to_owned()))
            .collect()
    }

    #[test]
    fn shells_are_found_in_priority_order() {
        assert_eq!(
            found(|_| true),
            owned(&[
                ("bash", "/opt/bin/bash"),
                ("zsh", "/opt/bin/zsh"),
                ("sh", "/bin/sh"),
            ])
        );
        assert_eq!(
            found(|path| path.starts_with("/usr/bin")),
            owned(&[
                ("bash", "/usr/bin/bash"),
                ("zsh", "/usr/bin/zsh"),
                ("sh", "sh"),
            ])
        );
    }

    #[test]
    fn a_host_like_android_has_only_the_posix_shell() {
        assert_eq!(
            found(|path| path.starts_with("/system/bin")),
            owned(&[("sh", "/system/bin/sh")])
        );
    }
}
