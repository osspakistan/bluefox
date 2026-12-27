//! The app menu entry of an `AppImage`, which runs without being installed.
//! Packages bring their own entry, so this is offered to the `AppImage` alone.

use std::path::{Path, PathBuf};

const DESKTOP: &str = include_str!("../packaging/bluefox/bluefox-reader.desktop");
const ICON: &str = include_str!("../packaging/bluefox/icons/bluefox-reader.svg");

/// The `AppImage` file this reader runs from, if it does.
pub(crate) fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/share")))
}

fn files(data: &Path) -> (PathBuf, PathBuf) {
    (
        data.join("applications/bluefox-reader.desktop"),
        data.join("icons/hicolor/scalable/apps/bluefox-reader.svg"),
    )
}

/// A program path as an `Exec` argument: quoted, with the characters that the
/// desktop entry format reserves escaped.
fn exec_argument(program: &str) -> String {
    let mut quoted = String::from("\"");
    for character in program.chars() {
        match character {
            // Escaped for the quotes, and the backslash again for the file.
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(character);
            }
            '%' => quoted.push_str("%%"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

fn entry(program: &str, icon: &str) -> String {
    DESKTOP
        .lines()
        .map(|line| {
            if line.starts_with("Icon=") {
                format!("Icon={icon}\n")
            } else if line.starts_with("Exec=") {
                format!("Exec={} %f\n", exec_argument(program))
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

/// Whether the menu has an entry that starts this file.
pub(crate) fn added(program: &Path) -> bool {
    data_home().is_some_and(|data| {
        let (desktop, icon) = files(&data);
        std::fs::read_to_string(desktop)
            .is_ok_and(|text| text == entry(&program.to_string_lossy(), &icon.to_string_lossy()))
    })
}

fn add_to(data: &Path, program: &Path) -> std::io::Result<()> {
    let (desktop, icon) = files(data);
    let text = entry(&program.to_string_lossy(), &icon.to_string_lossy());
    for (path, content) in [(desktop, text), (icon, ICON.to_owned())] {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, content)?;
    }
    Ok(())
}

fn remove_from(data: &Path) -> std::io::Result<()> {
    let (desktop, icon) = files(data);
    for path in [desktop, icon] {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// Adds the entry, or takes it away again.
pub(crate) fn set(program: &Path, add: bool) {
    let Some(data) = data_home() else { return };
    let done = if add {
        add_to(&data, program)
    } else {
        remove_from(&data)
    };
    if let Err(error) = done {
        eprintln!("Bluefox could not change the app menu: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_quotes_the_file_it_starts() {
        let text = entry("/home/a b/Blue$fox 100%.AppImage", "/home/a b/fox.svg");
        assert!(text.contains("\nExec=\"/home/a b/Blue\\\\$fox 100%%.AppImage\" %f\n"));
        assert!(text.contains("\nIcon=/home/a b/fox.svg\n"));
    }

    #[test]
    fn adding_and_removing_leaves_nothing() {
        let data = std::env::temp_dir().join(format!("bluefox-menu-{}", std::process::id()));
        add_to(&data, Path::new("/opt/Bluefox.AppImage")).expect("added");
        let (desktop, icon) = files(&data);
        assert!(desktop.is_file() && icon.is_file());
        remove_from(&data).expect("removed");
        remove_from(&data).expect("removing twice is fine");
        assert!(!desktop.exists() && !icon.exists());
        let _ = std::fs::remove_dir_all(&data);
    }
}
