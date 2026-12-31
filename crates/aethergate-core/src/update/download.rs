//! Fetches a verified AppImage into a locked folder beside the one it replaces.
use super::{
    AppImage, Asset, Package, Progress, Release, SUMS_LIMIT, Staged, checksum, client, free_space,
    limited_body, metadata, request, storage_error, verify_image_type,
};
use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    header::{CONTENT_RANGE, RANGE},
};
use rustix::process::geteuid;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::TempDir;

/// Pauses before a broken download continues. Every new byte starts them over.
const RETRY_PAUSES: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(15),
];
const STAGING_PREFIX: &str = ".aethergate-update-";
/// A download has this name until it is verified and replaces the AppImage.
pub(super) const UNFINISHED: &str = "download.part";
pub(super) const BACKUP: &str = "previous.AppImage";

/// A new folder beside the AppImage, locked for as long as this launcher uses it. The lock
/// ends with the process, so another launcher can recognize a download that was cut off.
pub(super) struct Staging {
    pub(super) directory: TempDir,
    pub(super) _lock: File,
}

impl Staging {
    pub(super) fn new(parent: &Path) -> io::Result<Self> {
        let directory = tempfile::Builder::new()
            .prefix(STAGING_PREFIX)
            .tempdir_in(parent)?;
        let lock = File::open(directory.path())?;
        // Some network drives cannot lock folders. Nothing gets cleaned up there.
        let _ = lock.lock();
        Ok(Self {
            directory,
            _lock: lock,
        })
    }

    pub(super) fn path(&self) -> &Path {
        self.directory.path()
    }

    /// Leave the backup in place.
    pub(super) fn keep(self) -> PathBuf {
        self.directory.keep().join(BACKUP)
    }
}

/// Remove downloads that a launcher could not finish, for example because it was closed.
/// Backups of earlier versions have another name and always stay.
pub(super) fn remove_unfinished(image: &Path) {
    let Some(entries) = image.parent().and_then(|parent| fs::read_dir(parent).ok()) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .as_bytes()
            .starts_with(STAGING_PREFIX.as_bytes())
        {
            let _ = remove_if_unfinished(&entry.path());
        }
    }
}

fn remove_if_unfinished(folder: &Path) -> io::Result<()> {
    let lock = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(folder)?;
    if lock.metadata()?.uid() != geteuid().as_raw() {
        return Ok(());
    }
    lock.try_lock()?;
    fs::remove_file(folder.join(UNFINISHED))?;
    // Fails if there is anything else inside.
    fs::remove_dir(folder)
}

/// Request the rest of a file, starting at `offset`.
pub(super) fn open_package(
    client: &Client,
    asset: &Asset,
    offset: u64,
) -> Result<Response, String> {
    let get = client.get(asset.browser_download_url.clone());
    if offset == 0 {
        let response = request(get)?;
        let whole = response.status() == StatusCode::OK
            && response
                .content_length()
                .is_none_or(|size| size == asset.size);
        return whole.then_some(response).ok_or_else(|| {
            "The AppImage response did not match the published download size.".into()
        });
    }
    let response = request(get.header(RANGE, format!("bytes={offset}-")))?;
    let rest = format!("bytes {offset}-{}/{}", asset.size - 1, asset.size);
    let continues = response.status() == StatusCode::PARTIAL_CONTENT
        && response
            .headers()
            .get(CONTENT_RANGE)
            .is_some_and(|range| range.as_bytes() == rest.as_bytes());
    continues
        .then_some(response)
        .ok_or_else(|| "GitHub could not continue the AppImage download.".into())
}

/// Store and hash exactly `size` bytes. `open` continues at an offset after the connection
/// broke, and `report` returns false to stop.
pub(super) fn receive<R: Read>(
    size: u64,
    file: &mut impl Write,
    mut open: impl FnMut(u64) -> Result<R, String>,
    mut report: impl FnMut(Progress) -> bool,
    pauses: &[Duration],
) -> Result<[u8; 32], String> {
    const STOPPED: &str = "The AppImage download was cancelled.";
    let mut source = Ok::<R, String>(open(0)?);
    let mut hash = Sha256::new();
    let mut bytes = 0;
    let mut attempt = pauses.iter();
    let mut sample = (Instant::now(), 0);
    let mut buffer = [0; 64 * 1024];
    while bytes < size {
        let read = source
            .as_mut()
            .map(|source: &mut R| source.read(&mut buffer));
        let interruption = match read {
            Ok(Ok(length)) if length > 0 => {
                if length as u64 > size - bytes {
                    return Err("The AppImage exceeded the published download size.".into());
                }
                bytes += length as u64;
                attempt = pauses.iter();
                file.write_all(&buffer[..length]).map_err(|error| {
                    storage_error("Could not write the AppImage download", error)
                })?;
                hash.update(&buffer[..length]);
                let elapsed = sample.0.elapsed();
                if elapsed >= Duration::from_millis(250) || bytes == size {
                    let bytes_per_second =
                        ((bytes - sample.1) as f64 / elapsed.as_secs_f64()) as u64;
                    if !report(Progress {
                        bytes,
                        bytes_per_second,
                    }) {
                        return Err(STOPPED.into());
                    }
                    sample = (Instant::now(), bytes);
                }
                continue;
            }
            Ok(Err(error)) if error.kind() == io::ErrorKind::Interrupted => continue,
            Ok(Ok(_)) => "the connection closed early".into(),
            Ok(Err(error)) => error.to_string(),
            Err(error) => error.clone(),
        };
        let Some(pause) = attempt.next() else {
            return Err(format!(
                "The AppImage download was interrupted. Check your connection and try again. ({interruption})"
            ));
        };
        let resume = Instant::now() + *pause;
        loop {
            if !report(Progress {
                bytes,
                bytes_per_second: 0,
            }) {
                return Err(STOPPED.into());
            }
            let left = resume.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(250)));
        }
        source = open(bytes);
        sample = (Instant::now(), bytes);
    }
    Ok(hash.finalize().into())
}

/// `report` returns false to stop. The unfinished file is removed then, and on failure.
pub(super) fn download(
    release: &Release,
    target: AppImage,
    report: impl FnMut(Progress) -> bool,
) -> Result<Staged, String> {
    let (Some(asset), Some(sums)) = (&release.package, &release.sums) else {
        return Err("The AppImage or SHA256SUMS is unavailable. Try again later.".into());
    };
    if asset.name != Package::AppImage.asset_name(&release.version) || sums.size > SUMS_LIMIT {
        return Err("The GitHub release has unexpected AppImage metadata.".into());
    }
    target
        .current_file()
        .map_err(|error| format!("Could not open the current AppImage: {error}"))?;
    let parent = target.path.parent().unwrap();
    let available = File::open(parent)
        .and_then(|directory| free_space(&directory))
        .map_err(|error| storage_error("Could not check available storage", error))?;
    if available < asset.size {
        return Err(
            "There is not enough storage beside the AppImage. Free space and try again.".into(),
        );
    }
    let staging = Staging::new(parent)
        .map_err(|error| storage_error("Could not stage the update beside the AppImage", error))?;
    let stage = staging.path().join(UNFINISHED);
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .open(&stage)
        .map_err(|error| storage_error("Could not create the staged update", error))?;

    let client = client()?;
    let manifest = limited_body(
        metadata(&client, sums.browser_download_url.clone())?,
        SUMS_LIMIT,
    )?;
    if manifest.len() as u64 != sums.size {
        return Err("SHA256SUMS did not match the published download size.".into());
    }
    let manifest = std::str::from_utf8(&manifest).map_err(|_| "SHA256SUMS is not valid text.")?;
    let expected = checksum(manifest, &asset.name)?;
    let received = receive(
        asset.size,
        &mut file,
        |offset| open_package(&client, asset, offset),
        report,
        &RETRY_PAUSES,
    )?;
    if received != expected {
        return Err("The download failed SHA-256 verification. Download the update again.".into());
    }
    file.sync_all()
        .map_err(|error| storage_error("Could not save the AppImage download", error))?;
    verify_image_type(&mut File::open(&stage).map_err(|error| error.to_string())?).map_err(
        |error| format!("The verified package could not be opened as an AppImage: {error}"),
    )?;
    Ok(Staged {
        target,
        staging,
        expected,
        size: asset.size,
    })
}
