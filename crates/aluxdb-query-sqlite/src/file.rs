use rusqlite::Connection;
use rusqlite::ffi::{self, ErrorCode};
use std::fs::{DirBuilder, OpenOptions};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::Path;

/// Opens the SQLite database at the path, creating it when missing, and the directories leading
/// to it, so only the user the process runs as reads them: the file `0600`, each directory
/// `0700`. SQLite gives the `-wal` and `-shm` files beside it the database's mode. A file or
/// directory that already exists keeps its own, and a name SQLite gives its own meaning, such as
/// `:memory:` or a `file:` URI, is opened as SQLite reads it.
///
/// # Errors
///
/// Returns an error when the directories or the file cannot be created, or SQLite cannot open
/// the file.
pub fn open_private(path: impl AsRef<Path>) -> rusqlite::Result<Connection> {
    let path = path.as_ref();
    let name = path.to_string_lossy();
    if name.is_empty() || name == ":memory:" || name.starts_with("file:") {
        return Connection::open(path);
    }
    create_private(path).map_err(|error| {
        rusqlite::Error::SqliteFailure(
            ffi::Error { code: ErrorCode::CannotOpen, extended_code: ffi::SQLITE_CANTOPEN },
            Some(format!("cannot create {}: {error}", path.display())),
        )
    })?;
    Connection::open(path)
}

/// Creates the directories leading to the path `0700`, and the file at it `0600`, where missing.
fn create_private(path: &Path) -> io::Result<()> {
    if let Some(directory) = path.parent().filter(|directory| !directory.as_os_str().is_empty()) {
        let mut builder = DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        builder.mode(0o700);
        builder.create(directory)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    match options.open(path) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}
