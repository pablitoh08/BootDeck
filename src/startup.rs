//! Access to Windows startup entries: `Run` keys and Startup folders.
//!
//! Enabling and disabling uses the `StartupApproved` keys, the same ones Task
//! Manager uses, so the original entry is never lost.

use std::path::PathBuf;
use std::{env, fs, io};

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, RegType};
use winreg::{HKEY, RegKey, RegValue};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const STARTUP_FOLDER: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    UserRegistry,
    MachineRegistry,
    MachineRegistry32,
    UserFolder,
    CommonFolder,
}

impl Source {
    const ALL: [Self; 5] = [
        Self::UserRegistry,
        Self::MachineRegistry,
        Self::MachineRegistry32,
        Self::UserFolder,
        Self::CommonFolder,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::UserRegistry => "Registry (user)",
            Self::MachineRegistry => "Registry (all users)",
            Self::MachineRegistry32 => "Registry (all users, 32-bit)",
            Self::UserFolder => "Startup folder (user)",
            Self::CommonFolder => "Startup folder (all users)",
        }
    }

    /// Machine-wide entries cannot be deleted from the app.
    pub fn is_removable(self) -> bool {
        matches!(self, Self::UserRegistry | Self::UserFolder)
    }

    fn hive(self) -> HKEY {
        match self {
            Self::UserRegistry | Self::UserFolder => HKEY_CURRENT_USER,
            _ => HKEY_LOCAL_MACHINE,
        }
    }

    fn approved_path(self) -> String {
        let subkey = match self {
            Self::UserRegistry | Self::MachineRegistry => "Run",
            Self::MachineRegistry32 => "Run32",
            Self::UserFolder | Self::CommonFolder => "StartupFolder",
        };
        format!(r"{APPROVED}\{subkey}")
    }

    fn folder(self) -> Option<PathBuf> {
        let variable = match self {
            Self::UserFolder => "APPDATA",
            Self::CommonFolder => "ProgramData",
            _ => return None,
        };
        env::var_os(variable).map(|root| PathBuf::from(root).join(STARTUP_FOLDER))
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    /// Command line (registry) or file path (folder).
    pub command: String,
    pub source: Source,
    pub enabled: bool,
}

pub fn list() -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for source in Source::ALL {
        let found = match source.folder() {
            Some(folder) => folder_items(folder)?,
            None => registry_items(source)?,
        };
        for (name, command) in found {
            entries.push(Entry {
                enabled: is_enabled(source, &name)?,
                name,
                command,
                source,
            });
        }
    }
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    Ok(entries)
}

/// Registers a program for the current user without overwriting existing entries.
pub fn add(name: &str, command: &str) -> io::Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(io::Error::other("The name cannot be empty."));
    }
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
    if found(key.get_raw_value(name))?.is_some() {
        return Err(io::Error::other(format!(
            "An entry named \"{name}\" already exists."
        )));
    }
    key.set_value(name, &command)?;
    // A "disabled" state left by a previous entry would silently disable the new one.
    clear_state(Source::UserRegistry, name)
}

pub fn set_enabled(entry: &Entry, enabled: bool) -> io::Result<()> {
    let (key, _) = RegKey::predef(entry.source.hive())
        .create_subkey_with_flags(entry.source.approved_path(), KEY_SET_VALUE)?;
    // 12 bytes: the first is the state (even = enabled); the rest is an optional timestamp.
    let mut bytes = [0u8; 12];
    bytes[0] = if enabled { 0x02 } else { 0x03 };
    let value = RegValue {
        vtype: RegType::REG_BINARY,
        bytes: bytes.to_vec().into(),
    };
    key.set_raw_value(&entry.name, &value)
}

pub fn remove(entry: &Entry) -> io::Result<()> {
    match (entry.source, entry.source.is_removable()) {
        (Source::UserRegistry, true) => RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_SET_VALUE)?
            .delete_value(&entry.name)?,
        (Source::UserFolder, true) => fs::remove_file(&entry.command)?,
        _ => {
            return Err(io::Error::other(
                "Machine-wide entries can only be disabled.",
            ));
        }
    }
    clear_state(entry.source, &entry.name)
}

fn registry_items(source: Source) -> io::Result<Vec<(String, String)>> {
    let path = if source == Source::MachineRegistry32 {
        RUN_32
    } else {
        RUN
    };
    let Some(key) = found(RegKey::predef(source.hive()).open_subkey_with_flags(path, KEY_READ))?
    else {
        return Ok(Vec::new());
    };
    key.enum_values()
        .map(|item| item.map(|(name, value)| (name, value.to_string())))
        // The default (unnamed) value is not a startup program.
        .filter(|item| !matches!(item, Ok((name, _)) if name.is_empty()))
        .collect()
}

fn folder_items(folder: PathBuf) -> io::Result<Vec<(String, String)>> {
    let Some(files) = found(fs::read_dir(folder))? else {
        return Ok(Vec::new());
    };
    let mut items = Vec::new();
    for file in files {
        let file = file?;
        let name = file.file_name().to_string_lossy().into_owned();
        if file.file_type()?.is_file() && !name.eq_ignore_ascii_case("desktop.ini") {
            items.push((name, file.path().display().to_string()));
        }
    }
    Ok(items)
}

fn is_enabled(source: Source, name: &str) -> io::Result<bool> {
    let approved = RegKey::predef(source.hive())
        .open_subkey_with_flags(source.approved_path(), KEY_READ)
        .and_then(|key| key.get_raw_value(name));
    Ok(found(approved)?.is_none_or(|value| is_enabled_flag(&value.bytes)))
}

fn is_enabled_flag(bytes: &[u8]) -> bool {
    bytes.first().is_none_or(|flag| flag % 2 == 0)
}

fn clear_state(source: Source, name: &str) -> io::Result<()> {
    let result = RegKey::predef(source.hive())
        .open_subkey_with_flags(source.approved_path(), KEY_SET_VALUE)
        .and_then(|key| key.delete_value(name));
    found(result).map(drop)
}

/// Maps "not found" to `None` and keeps every other error.
fn found<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_task_manager_state_flag() {
        assert!(is_enabled_flag(&[0x02, 0, 0]));
        assert!(is_enabled_flag(&[0x06, 0, 0]));
        assert!(!is_enabled_flag(&[0x03, 0, 0]));
    }

    /// Writes to the user's real registry: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn adds_toggles_and_removes_a_real_entry() {
        let name = format!("BootDeckTest-{}", std::process::id());
        let find = || list().unwrap().into_iter().find(|entry| entry.name == name);

        add(&name, "cmd.exe /c exit").unwrap();
        let entry = find().expect("the new entry must be listed");
        let duplicate = add(&name, "other");
        let disabled = set_enabled(&entry, false).map(|()| find().unwrap().enabled);
        let enabled = set_enabled(&entry, true).map(|()| find().unwrap().enabled);
        remove(&entry).unwrap();

        assert!(duplicate.is_err());
        assert!(!disabled.unwrap());
        assert!(enabled.unwrap());
        assert!(find().is_none());
    }
}
