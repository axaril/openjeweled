//! Keeps a text under a name from one session to the next: in a file, or on the web in the storage of
//! the browser.

#[cfg(target_arch = "wasm32")]
pub use browser::Store;
#[cfg(not(target_arch = "wasm32"))]
pub use files::Store;

#[cfg(not(target_arch = "wasm32"))]
mod files {
    use std::{env, fs, io::ErrorKind, path::PathBuf};

    /// The file that holds it.
    pub struct Store(pub PathBuf);

    impl Store {
        /// In the folder for the data of programs, if there is one.
        pub fn open(name: &str) -> Option<Self> {
            let folder = |name| {
                env::var_os(name)
                    .map(PathBuf::from)
                    .filter(|path| path.is_absolute())
            };
            let data = if cfg!(windows) {
                folder("APPDATA")
            } else if cfg!(target_os = "macos") {
                folder("HOME").map(|home| home.join("Library/Application Support"))
            } else {
                folder("XDG_DATA_HOME").or_else(|| Some(folder("HOME")?.join(".local/share")))
            };
            let file = format!("{name}.ron");
            Some(Self(data?.join("openjeweled").join(file)))
        }

        pub fn read(&self) -> Option<String> {
            fs::read_to_string(&self.0).ok()
        }

        /// By way of a second file, so that a crash halfway leaves the old one whole.
        pub fn write(&self, text: &str) -> Result<(), String> {
            let new = self.0.with_extension("new");
            let folder = self.0.parent().ok_or("it has no folder")?;
            fs::create_dir_all(folder)
                .and_then(|()| fs::write(&new, text))
                .and_then(|()| fs::rename(&new, &self.0))
                .map_err(|error| error.to_string())
        }

        /// Does nothing if there is none.
        pub fn clear(&self) -> Result<(), String> {
            match fs::remove_file(&self.0) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use web_sys::Storage;

    /// The key that holds it, in the storage of the browser.
    pub struct Store(String);

    impl Store {
        pub fn open(name: &str) -> Option<Self> {
            storage().map(|_| Self(format!("openjeweled.{name}")))
        }

        pub fn read(&self) -> Option<String> {
            storage()?.get_item(&self.0).ok()?
        }

        pub fn write(&self, text: &str) -> Result<(), String> {
            storage()
                .ok_or("there is no storage")?
                .set_item(&self.0, text)
                .map_err(|error| format!("{error:?}"))
        }

        pub fn clear(&self) -> Result<(), String> {
            storage()
                .ok_or("there is no storage")?
                .remove_item(&self.0)
                .map_err(|error| format!("{error:?}"))
        }
    }

    /// None if the browser does not allow it.
    fn storage() -> Option<Storage> {
        web_sys::window()?.local_storage().ok()?
    }
}
