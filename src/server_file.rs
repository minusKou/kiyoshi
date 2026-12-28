use std::path::PathBuf;
use std::sync::Mutex;
use std::{fs, io};

const HEADER: &str = "# Written by the Kiyoshi bot. Changes made here are overwritten.\n";

/// The list of whitelisted names that the Minecraft plugin reads.
pub struct ServerFile {
    path: Mutex<PathBuf>,
}

impl ServerFile {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: Mutex::new(path.into()),
        }
    }

    /// Writes the current names, if they changed. Only one update runs at a time, so an
    /// older list can never replace a newer one.
    pub fn update<E>(&self, names: impl FnOnce() -> Result<Vec<String>, E>) -> io::Result<()>
    where
        E: std::fmt::Display,
    {
        let path = self.path.lock().unwrap();
        let names = names().map_err(|err| io::Error::other(err.to_string()))?;

        let mut text = String::from(HEADER);
        for name in names {
            text += &name;
            text.push('\n');
        }
        if fs::read_to_string(&*path).is_ok_and(|current| current == text) {
            return Ok(());
        }

        // Write next to it and swap, so the plugin never reads a half-written list.
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, text)?;
        fs::rename(&temporary, &*path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_names_and_survives_errors() {
        let folder = std::env::temp_dir().join(format!("kiyoshi-file-{}", std::process::id()));
        let path = folder.join("new-folder/whitelist.txt");
        let file = ServerFile::new(&path);

        let names = || Ok::<_, String>(vec!["Alice".into(), ".Cool_Guy".into()]);
        file.update(names).unwrap();
        let expected = format!("{HEADER}Alice\n.Cool_Guy\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);

        // A database error must not empty the list.
        assert!(file.update(|| Err("database error")).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);

        fs::remove_dir_all(&folder).unwrap();
    }
}
