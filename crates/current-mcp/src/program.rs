//! How a person starts this program from a terminal, for messages that ask them to.

use std::{path::Path, sync::OnceLock};

static DATA_DIR: OnceLock<String> = OnceLock::new();

/// Remembers a data folder that is not the usual one, so that commands name it.
pub(crate) fn use_data_dir(dir: &Path) {
    // Set once, before anything is said. A second call changes nothing.
    let _ = DATA_DIR.set(dir.to_string_lossy().into_owned());
}

/// A command a person can paste, such as `/opt/current-mcp providers add`.
pub(crate) fn command(arguments: &str) -> String {
    let sandbox = std::env::var("FLATPAK_ID").ok().filter(|id| !id.is_empty());
    let program = match (sandbox, std::env::current_exe()) {
        // The path inside the sandbox leads nowhere outside.
        (Some(id), _) => format!("flatpak run --command=current-mcp {id}"),
        (None, Ok(path)) => quoted(&path.to_string_lossy()),
        (None, Err(_)) => "current-mcp".to_owned(),
    };
    let folder = DATA_DIR
        .get()
        .map(|dir| format!(" --data-dir {}", quoted(dir)))
        .unwrap_or_default();
    format!("{program} {arguments}{folder}")
}

/// A path as one word for the shell.
fn quoted(path: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "/\\:._-+,".contains(c);
    if !path.is_empty() && path.chars().all(plain) && (cfg!(windows) || !path.contains('\\')) {
        path.to_owned()
    } else if cfg!(windows) {
        format!("\"{path}\"")
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_names_this_very_program() {
        let path = std::env::current_exe().unwrap();
        let command = command("providers add");
        assert!(command.contains(&*path.to_string_lossy()), "{command}");
        assert!(command.contains(" providers add"), "{command}");
    }

    #[cfg(unix)]
    #[test]
    fn odd_paths_stay_one_word() {
        assert_eq!(quoted("/opt/current-mcp"), "/opt/current-mcp");
        assert_eq!(quoted("/My apps/$x"), "'/My apps/$x'");
        assert_eq!(quoted("it's"), r"'it'\''s'");
    }
}
