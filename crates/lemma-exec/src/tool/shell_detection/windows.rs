use std::path::{Path, PathBuf};

use crate::tool::host_shell::{CommandForm, HostShell};

use super::ShellSearch;

const POWERSHELL_ARGS: &[&str] = &["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"];

/// Directories Git for Windows installs to, below the value of a variable.
const GIT_DIRECTORIES: [(&str, &str); 4] = [
    ("ProgramFiles", "Git"),
    ("ProgramFiles(x86)", "Git"),
    ("LOCALAPPDATA", r"Programs\Git"),
    ("USERPROFILE", r"scoop\apps\git\current"),
];

/// Directories whose `bash.exe` starts a WSL distribution, below the value of a variable.
const WSL_LAUNCHER_DIRECTORIES: [(&str, &str); 3] = [
    ("SystemRoot", "System32"),
    ("SystemRoot", "Sysnative"),
    ("LOCALAPPDATA", r"Microsoft\WindowsApps"),
];

/// The shells found on the host, the preferred one first and the default one last.
pub(in crate::tool) fn installed_shells(search: &ShellSearch) -> Vec<HostShell> {
    let pwsh = search.on_path("pwsh.exe").into_iter().chain(below(
        search,
        "ProgramFiles",
        r"PowerShell\7\pwsh.exe",
    ));
    let powershell = below(
        search,
        "SystemRoot",
        r"System32\WindowsPowerShell\v1.0\powershell.exe",
    )
    .into_iter()
    .chain(search.on_path("powershell.exe"));
    let found = [
        search.first_file(pwsh).map(|program| HostShell {
            id: "pwsh",
            label: "PowerShell 7 (pwsh)",
            program,
            args: POWERSHELL_ARGS,
            command_form: CommandForm::PowerShell,
        }),
        search
            .first_file(git_bash_candidates(search))
            .map(|program| HostShell {
                id: "git-bash",
                label: "Git Bash",
                program,
                args: &["-c"],
                command_form: CommandForm::Argument,
            }),
        search.first_file(powershell).map(|program| HostShell {
            id: "powershell",
            label: "Windows PowerShell",
            program,
            args: POWERSHELL_ARGS,
            command_form: CommandForm::PowerShell,
        }),
        Some(default_shell(search)),
    ];
    found.into_iter().flatten().collect()
}

/// The Command Prompt, started by name when neither of its variables leads to it.
pub(in crate::tool) fn default_shell(search: &ShellSearch) -> HostShell {
    let candidates = (search.variable)("ComSpec")
        .map(PathBuf::from)
        .into_iter()
        .chain(below(search, "SystemRoot", r"System32\cmd.exe"));
    HostShell {
        id: "cmd",
        label: "Command Prompt (cmd)",
        program: search
            .first_file(candidates)
            .unwrap_or_else(|| PathBuf::from("cmd.exe")),
        args: &["/D", "/S", "/C"],
        command_form: CommandForm::CommandPrompt,
    }
}

fn git_bash_candidates(search: &ShellSearch) -> Vec<PathBuf> {
    let installed = GIT_DIRECTORIES
        .iter()
        .filter_map(|(variable, directory)| below(search, variable, directory))
        .flat_map(|git| [git.join(r"bin\bash.exe"), git.join(r"usr\bin\bash.exe")]);
    let launchers: Vec<PathBuf> = WSL_LAUNCHER_DIRECTORIES
        .iter()
        .filter_map(|(variable, directory)| below(search, variable, directory))
        .map(|directory| lowercase(&directory.join("bash.exe")))
        .collect();
    let on_path = search.on_path("bash.exe").into_iter();
    installed
        .chain(on_path.filter(|path| !launchers.contains(&lowercase(path))))
        .collect()
}

fn below(search: &ShellSearch, variable: &str, relative: &str) -> Option<PathBuf> {
    (search.variable)(variable).map(|directory| PathBuf::from(directory).join(relative))
}

fn lowercase(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().to_lowercase())
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    fn variable(name: &str) -> Option<OsString> {
        let value = match name {
            "PATH" => {
                r"relative;c:\windows\system32\;C:\WINDOWS\Sysnative;C:\Users\me\AppData\Local\Microsoft\WindowsApps;D:\tools"
            }
            "ComSpec" => r"C:\Windows\system32\cmd.exe",
            "SystemRoot" => r"C:\Windows",
            "ProgramFiles" => r"C:\Program Files",
            "ProgramFiles(x86)" => r"C:\Program Files (x86)",
            "LOCALAPPDATA" => r"C:\Users\me\AppData\Local",
            "USERPROFILE" => r"C:\Users\me",
            _ => return None,
        };
        Some(value.into())
    }

    fn found(is_file: fn(&Path) -> bool) -> Vec<(&'static str, String)> {
        installed_shells(&ShellSearch { variable, is_file })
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
    fn every_shell_is_found_in_priority_order() {
        assert_eq!(
            found(|_| true),
            owned(&[
                ("pwsh", r"c:\windows\system32\pwsh.exe"),
                ("git-bash", r"C:\Program Files\Git\bin\bash.exe"),
                (
                    "powershell",
                    r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
                ),
                ("cmd", r"C:\Windows\system32\cmd.exe"),
            ])
        );
    }

    #[test]
    fn a_wsl_launcher_is_not_git_bash() {
        let cmd = ("cmd", "cmd.exe");

        assert_eq!(
            found(|path| path.ends_with("bash.exe")
                && !path.to_string_lossy().contains("Git")
                && !path.to_string_lossy().contains("scoop")),
            owned(&[("git-bash", r"D:\tools\bash.exe"), cmd])
        );
        assert_eq!(
            found(|path| path.ends_with("bash.exe")
                && path.to_string_lossy().to_lowercase().contains("windows")),
            owned(&[cmd])
        );
    }

    #[test]
    fn installations_off_the_path_are_found() {
        assert_eq!(
            found(|path| path.ends_with(r"PowerShell\7\pwsh.exe")
                || path.ends_with(r"scoop\apps\git\current\usr\bin\bash.exe")),
            owned(&[
                ("pwsh", r"C:\Program Files\PowerShell\7\pwsh.exe"),
                (
                    "git-bash",
                    r"C:\Users\me\scoop\apps\git\current\usr\bin\bash.exe"
                ),
                ("cmd", "cmd.exe"),
            ])
        );
    }
}
