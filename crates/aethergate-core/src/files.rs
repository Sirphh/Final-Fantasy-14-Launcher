#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::{
    env,
    fs::{DirBuilder, File},
    io,
    path::{Path, PathBuf},
};

/// Find an XDG base directory. As the specification requires, an empty or relative value
/// counts as unset, so settings never depend on the working directory.
#[cfg(unix)]
pub(crate) fn xdg_directory(variable: &str, home_fallback: &str) -> Option<PathBuf> {
    let absolute = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    absolute(variable).or_else(|| Some(absolute("HOME")?.join(home_fallback)))
}

pub fn cache_root() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    #[cfg(unix)]
    let base = xdg_directory("XDG_CACHE_HOME", ".cache");
    Some(base?.join("ffxiv-native-launcher"))
}

/// Create one of the launcher's own folders. As the XDG specification asks, a new one is
/// private to the player, whatever the umask allows.
pub(crate) fn create_folder(path: &Path) -> io::Result<()> {
    let mut folder = DirBuilder::new();
    #[cfg(unix)]
    folder.mode(0o700);
    folder.recursive(true).create(path)
}

/// Create a private folder with a new name. It is deleted when the result is dropped.
#[cfg(unix)]
pub(crate) fn temporary_folder(parent: &Path, prefix: &str) -> io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(prefix)
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(parent)
}

pub fn open_read(path: impl AsRef<Path>) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NONBLOCK);
    options.open(path)
}

pub fn open_cache(path: impl AsRef<Path>) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x00200000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    options.open(path)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn new_folders_are_private_and_older_ones_keep_their_mode() {
        let root = tempfile::tempdir().unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let old = root.path().join("old");
        fs::create_dir(&old).unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o755)).unwrap();
        for _ in 0..2 {
            create_folder(&old.join("new/deep")).unwrap();
        }
        assert_eq!(mode(&old), 0o755);
        assert_eq!(mode(&old.join("new")), 0o700);
        assert_eq!(mode(&old.join("new/deep")), 0o700);
    }
}
