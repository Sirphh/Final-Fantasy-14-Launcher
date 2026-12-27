use ffxiv_native_launcher::core::config_path;
use std::{fs, io, path::PathBuf};

pub fn skipped() -> bool {
    skip_path().is_ok_and(|path| path.is_file())
}

fn skip_path() -> io::Result<PathBuf> {
    Ok(config_path()?.with_file_name("setup-skipped"))
}

pub fn remember_skip() -> io::Result<()> {
    let path = skip_path()?;
    fs::create_dir_all(path.parent().unwrap())?;
    match fs::File::create_new(path) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}
