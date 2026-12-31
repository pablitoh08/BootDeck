//! Turns a file picked by the user into the command line Windows will run.

use std::path::Path;

/// Limit documented by Windows for values in the `Run` keys.
const MAX_COMMAND_LENGTH: usize = 260;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "exe", "lnk", "bat", "cmd", "ps1", "vbs", "js", "py", "pyw", "jar",
];

pub fn build_command(path: &Path, arguments: &str) -> Result<String, String> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let target = format!("\"{}\"", path.display());
    let arguments = arguments.trim();

    let program = match extension.as_str() {
        "exe" => target,
        // `cmd /c` strips the outer quotes when it parses the line.
        "bat" | "cmd" => {
            let inner = join(&target, arguments);
            return check_length(format!("cmd.exe /c \"{inner}\""));
        }
        "ps1" => format!("powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File {target}"),
        "vbs" | "js" => format!("wscript.exe {target}"),
        "py" => format!("py.exe {target}"),
        "pyw" => format!("pyw.exe {target}"),
        "jar" => format!("javaw.exe -jar {target}"),
        "lnk" if arguments.is_empty() => format!("explorer.exe {target}"),
        "lnk" => return Err("Shortcuts do not accept arguments.".into()),
        _ => return Err(format!("Unsupported file type: \"{extension}\".")),
    };

    check_length(join(&program, arguments))
}

fn join(program: &str, arguments: &str) -> String {
    if arguments.is_empty() {
        program.to_owned()
    } else {
        format!("{program} {arguments}")
    }
}

fn check_length(command: String) -> Result<String, String> {
    if command.encode_utf16().count() > MAX_COMMAND_LENGTH {
        return Err(format!(
            "The command exceeds the {MAX_COMMAND_LENGTH} characters Windows allows."
        ));
    }
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(path: &str, arguments: &str) -> Result<String, String> {
        build_command(Path::new(path), arguments)
    }

    #[test]
    fn quotes_executables_and_appends_arguments() {
        assert_eq!(
            build(r"C:\My Apps\a.EXE", " --min ").unwrap(),
            r#""C:\My Apps\a.EXE" --min"#
        );
    }

    #[test]
    fn wraps_scripts_in_their_interpreter() {
        assert_eq!(
            build(r"C:\a b.bat", "x").unwrap(),
            r#"cmd.exe /c ""C:\a b.bat" x""#
        );
        assert!(
            build(r"C:\s.ps1", "")
                .unwrap()
                .starts_with("powershell.exe ")
        );
    }

    #[test]
    fn rejects_what_windows_could_not_run() {
        assert!(build(r"C:\notes.txt", "").is_err());
        assert!(build(r"C:\a.lnk", "-x").is_err());
        assert!(build(r"C:\a.exe", &"x".repeat(MAX_COMMAND_LENGTH)).is_err());
    }
}
