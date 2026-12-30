mod updater;
pub use updater::{State, UpdateEvent, Updater};

#[cfg(unix)]
pub mod desktop;

use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    redirect::Policy,
};
use semver::Version;
use serde::Deserialize;
#[cfg(unix)]
use sha2::{Digest, Sha256};
#[cfg(unix)]
use std::{
    ffi::CString,
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Write},
    os::{
        fd::AsRawFd,
        unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
        },
    },
    path::{Path, PathBuf},
    time::Instant,
};
use std::{io::Read, time::Duration};
#[cfg(unix)]
use tempfile::TempDir;
use url::Url;

pub const INSTALLED_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "Sirphh/Final-Fantasy-14-Launcher";
const GITHUB: &str = "https://github.com";
const API: &str = "https://api.github.com";
const METADATA_LIMIT: u64 = 16 * 1024 * 1024;
#[cfg(unix)]
const SUMS_LIMIT: u64 = 64 * 1024;
const METADATA_TIMEOUT: Duration = Duration::from_secs(20);
#[cfg(unix)]
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Frontend {
    Gpui,
    Qml,
}

impl Frontend {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Gpui => "Aethergate",
            Self::Qml => "Aethergate QML",
        }
    }

    #[cfg(unix)]
    fn id(self) -> &'static str {
        match self {
            Self::Gpui => "aethergate",
            Self::Qml => "aethergate-qml",
        }
    }

    #[cfg(unix)]
    pub(crate) fn executable(self) -> &'static str {
        match self {
            Self::Gpui => "ffxiv-native-launcher",
            Self::Qml => "aethergate-qml",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    #[cfg(windows)]
    Windows,
    #[cfg(unix)]
    AppImage,
    #[cfg(unix)]
    Deb,
    #[cfg(unix)]
    Rpm,
}

impl Package {
    fn asset_name(self, frontend: Frontend, version: &Version) -> String {
        let product = match frontend {
            Frontend::Gpui => "Aethergate",
            Frontend::Qml => "Aethergate-QML",
        };
        match self {
            #[cfg(windows)]
            Self::Windows => format!("{product}-{version}-windows-x86_64.exe"),
            #[cfg(unix)]
            Self::AppImage => format!("{product}-{version}-x86_64.AppImage"),
            #[cfg(unix)]
            Self::Deb => format!("{}_{version}-1_amd64.deb", frontend.id()),
            #[cfg(unix)]
            Self::Rpm => format!("{}-{version}-1.x86_64.rpm", frontend.id()),
        }
    }
}

/// Keep the frontend even for an unrecognized package or a read-only AppImage.
/// The original variants and `detect()` describe GPUI.
pub enum Installation {
    #[cfg(unix)]
    AppImage(Result<AppImage, String>),
    Native(Package),
    #[cfg(unix)]
    Other,
    #[cfg(unix)]
    QmlAppImage(Result<AppImage, String>),
    QmlNative(Package),
    #[cfg(unix)]
    QmlOther,
}

impl Installation {
    pub fn detect() -> Self {
        Self::detect_for(Frontend::Gpui)
    }

    pub(crate) fn frontend(&self) -> Frontend {
        match self {
            Self::QmlNative(_) => Frontend::Qml,
            #[cfg(unix)]
            Self::QmlAppImage(_) | Self::QmlOther => Frontend::Qml,
            _ => Frontend::Gpui,
        }
    }

    #[cfg(windows)]
    fn detect_for(frontend: Frontend) -> Self {
        match frontend {
            Frontend::Gpui => Self::Native(Package::Windows),
            Frontend::Qml => Self::QmlNative(Package::Windows),
        }
    }

    #[cfg(unix)]
    fn detect_for(frontend: Frontend) -> Self {
        if let Some(path) = frontend.appimage_path() {
            let image = path.and_then(|path| {
                AppImage::open(path, frontend)
                    .map_err(|error| format!("Cannot replace the original AppImage: {error}"))
            });
            return match frontend {
                Frontend::Gpui => Self::AppImage(image),
                Frontend::Qml => Self::QmlAppImage(image),
            };
        }
        Self::native(frontend, std::env::current_exe().ok().as_deref())
    }

    #[cfg(unix)]
    fn native(frontend: Frontend, executable: Option<&Path>) -> Self {
        let marker = executable
            .filter(|path| path.ends_with(Path::new("bin").join(frontend.executable())))
            .and_then(Path::parent)
            .and_then(Path::parent)
            .and_then(|prefix| {
                fs::read(
                    prefix
                        .join("share")
                        .join(frontend.id())
                        .join("package-format"),
                )
                .ok()
            });
        let package = match marker.as_deref() {
            Some(b"deb\n") => Package::Deb,
            Some(b"rpm\n") => Package::Rpm,
            _ => {
                return match frontend {
                    Frontend::Gpui => Self::Other,
                    Frontend::Qml => Self::QmlOther,
                };
            }
        };
        match frontend {
            Frontend::Gpui => Self::Native(package),
            Frontend::Qml => Self::QmlNative(package),
        }
    }

    #[cfg(unix)]
    pub(crate) fn image(&self) -> Option<&Result<AppImage, String>> {
        match self {
            Self::AppImage(image) | Self::QmlAppImage(image) => Some(image),
            _ => None,
        }
    }

    pub fn package(&self) -> Option<Package> {
        match self {
            #[cfg(unix)]
            Self::AppImage(_) | Self::QmlAppImage(_) => Some(Package::AppImage),
            Self::Native(package) | Self::QmlNative(package) => Some(*package),
            #[cfg(unix)]
            Self::Other | Self::QmlOther => None,
        }
    }
}

#[cfg(unix)]
pub fn appimage_path() -> Option<Result<PathBuf, String>> {
    Frontend::Gpui.appimage_path()
}

#[cfg(unix)]
impl Frontend {
    pub(crate) fn appimage_path(self) -> Option<Result<PathBuf, String>> {
        // AppRun can invoke the dynamic linker explicitly. In that case /proc/self/exe
        // points to the linker, and argv[0] still identifies the binary in the AppDir.
        let appdir = std::env::var_os("APPDIR")?;
        let binary = Path::new(&appdir).join("usr/bin").join(self.executable());
        if !binary.is_absolute() {
            return None;
        }
        if std::env::current_exe().ok().as_deref() != Some(&binary)
            && std::env::args_os().next().as_deref().map(Path::new) != Some(&binary)
        {
            return None;
        }
        Some((|| {
            let path = std::env::var_os("APPIMAGE")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .ok_or("Aethergate could not find the original AppImage.")?;
            path.canonicalize()
                .map_err(|error| format!("Could not locate the original AppImage: {error}"))
        })())
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub browser_download_url: Url,
    state: String,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: Url,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Clone, Debug)]
pub struct Release {
    frontend: Frontend,
    pub version: Version,
    pub notes: String,
    pub page: Url,
    pub package: Option<Asset>,
    sums: Option<Asset>,
}

/// Package-specific actions for a checked release. Commands are instructions
/// for the user. The launcher never executes package manager commands.
pub enum UpdateAction<'a> {
    Missing,
    #[cfg(windows)]
    Windows(&'a Asset),
    #[cfg(unix)]
    PackageSource,
    #[cfg(unix)]
    ManualAppImage(&'a str),
    #[cfg(unix)]
    DownloadAppImage,
    #[cfg(unix)]
    NativePackage {
        name: &'a str,
        verify: String,
        install: String,
    },
}

impl Release {
    pub fn downloadable(&self) -> bool {
        self.package.is_some() && self.sums.is_some()
    }

    pub fn action<'a>(&'a self, installation: &'a Installation) -> UpdateAction<'a> {
        if self.frontend != installation.frontend() {
            return UpdateAction::Missing;
        }
        let Some(package) = installation.package() else {
            #[cfg(unix)]
            return UpdateAction::PackageSource;
            #[cfg(windows)]
            return UpdateAction::Missing;
        };
        let Some(asset) = self.package.as_ref().filter(|asset| {
            self.downloadable() && asset.name == package.asset_name(self.frontend, &self.version)
        }) else {
            return UpdateAction::Missing;
        };
        #[cfg(windows)]
        return UpdateAction::Windows(asset);
        #[cfg(unix)]
        match installation.image() {
            Some(Ok(image)) if image.frontend == self.frontend => UpdateAction::DownloadAppImage,
            Some(Err(error)) => UpdateAction::ManualAppImage(error),
            None if matches!(package, Package::Deb | Package::Rpm) => {
                let name = &asset.name;
                let command = if package == Package::Deb {
                    "sudo apt install"
                } else {
                    "sudo dnf install"
                };
                UpdateAction::NativePackage {
                    name,
                    verify: format!(r#"awk '$2 == "{name}"' SHA256SUMS | sha256sum --check -"#),
                    install: format!("{command} './{name}'"),
                }
            }
            _ => UpdateAction::Missing,
        }
    }
}

fn trusted_redirect(from: &Url, to: &Url) -> bool {
    from.origin() == Url::parse(GITHUB).unwrap().origin()
        && from
            .path()
            .starts_with(&format!("/{REPO}/releases/download/"))
        && to.scheme() == "https"
        && to.host_str() == Some("release-assets.githubusercontent.com")
        && to.port().is_none()
        && to.username().is_empty()
        && to.password().is_none()
        && to.fragment().is_none()
}

fn client() -> Result<Client, String> {
    Client::builder()
        .https_only(true)
        .user_agent(concat!("Aethergate/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(METADATA_TIMEOUT)
        .redirect(Policy::custom(|attempt| {
            if let [source] = attempt.previous()
                && trusted_redirect(source, attempt.url())
            {
                return attempt.follow();
            }
            attempt.error("unexpected GitHub release redirect")
        }))
        .build()
        .map_err(|error| format!("Could not initialize the update connection: {error}"))
}

fn request(client: &Client, url: Url, timeout: Duration) -> Result<Response, String> {
    let response = client.get(url).timeout(timeout).send().map_err(|error| {
        format!(
            "Could not reach GitHub. Check your connection and try again. ({})",
            error.without_url()
        )
    })?;
    match response.status() {
        StatusCode::OK => Ok(response),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            Err("GitHub temporarily refused the update request. Try again later.".into())
        }
        StatusCode::NOT_FOUND => {
            Err("The GitHub release or asset is unavailable. Try again later.".into())
        }
        status => Err(format!("GitHub returned HTTP {status}. Try again later.")),
    }
}

fn limited_body(response: Response, limit: u64) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut body)
        .map_err(|error| format!("Could not read update data from GitHub: {error}"))?;
    if body.len() as u64 > limit {
        return Err("GitHub returned more update data than expected.".into());
    }
    Ok(body)
}

fn stable_version(release: &GitHubRelease) -> Option<Version> {
    let tag = &release.tag_name;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    (!release.draft && !release.prerelease && version.pre.is_empty()).then_some(version)
}

fn release_details(
    release: GitHubRelease,
    version: Version,
    frontend: Frontend,
    package: Option<Package>,
) -> Result<Release, String> {
    let base = format!("{GITHUB}/{REPO}/releases");
    let tag = release.tag_name;
    if release.html_url.as_str() != format!("{base}/tag/{tag}") {
        return Err(
            "The GitHub release page did not match Aethergate’s repository and tag.".into(),
        );
    }
    let asset = |name: &str| {
        let mut matching = release.assets.iter().filter(|asset| asset.name == name);
        let Some(asset) = matching.next() else {
            return Ok(None);
        };
        if matching.next().is_some()
            || asset.browser_download_url.as_str() != format!("{base}/download/{tag}/{name}")
        {
            return Err(format!("GitHub returned an unexpected source for {name}."));
        }
        Ok((asset.size > 0 && asset.state == "uploaded").then(|| asset.clone()))
    };
    Ok(Release {
        frontend,
        package: if cfg!(target_arch = "x86_64") {
            package
                .map(|format| asset(&format.asset_name(frontend, &version)))
                .transpose()?
                .flatten()
        } else {
            None
        },
        sums: asset("SHA256SUMS")?,
        notes: release.body.unwrap_or_default(),
        page: release.html_url,
        version,
    })
}

fn check(frontend: Frontend, package: Option<Package>) -> Result<Option<Release>, String> {
    let installed = Version::parse(INSTALLED_VERSION).map_err(|error| error.to_string())?;
    check_since(&installed, frontend, package)
}

fn check_since(
    installed: &Version,
    frontend: Frontend,
    package: Option<Package>,
) -> Result<Option<Release>, String> {
    let client = client()?;
    let mut latest: Option<(Version, GitHubRelease)> = None;
    for page in 1..=20 {
        let url = Url::parse(&format!(
            "{API}/repos/{REPO}/releases?per_page=100&page={page}"
        ))
        .unwrap();
        let body = limited_body(request(&client, url, METADATA_TIMEOUT)?, METADATA_LIMIT)?;
        let releases: Vec<GitHubRelease> = serde_json::from_slice(&body)
            .map_err(|error| format!("Could not read the GitHub release list: {error}"))?;
        let last_page = releases.len() < 100;
        for release in releases {
            if let Some(version) = stable_version(&release)
                && latest
                    .as_ref()
                    .is_none_or(|(best, _)| version.cmp_precedence(best).is_gt())
            {
                latest = Some((version, release));
            }
        }
        if last_page {
            return match latest {
                Some((version, release)) if version.cmp_precedence(installed).is_gt() => {
                    release_details(release, version, frontend, package).map(Some)
                }
                Some(_) => Ok(None),
                None => Err("No stable Aethergate releases are currently available.".into()),
            };
        }
    }
    Err("The GitHub release list exceeded the update check limit.".into())
}

#[cfg(unix)]
#[derive(Clone, Debug, PartialEq, Eq)]
struct FileIdentity {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    mode: u32,
}

#[cfg(unix)]
impl From<Metadata> for FileIdentity {
    fn from(metadata: Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            size: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            mode: metadata.mode(),
        }
    }
}

#[cfg(unix)]
#[derive(Clone, PartialEq, Eq)]
pub struct AppImage {
    pub path: PathBuf,
    frontend: Frontend,
    identity: FileIdentity,
}

#[cfg(unix)]
impl AppImage {
    fn open(path: PathBuf, frontend: Frontend) -> io::Result<Self> {
        let mut file = open_image(&path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.uid() != unsafe { libc::geteuid() } {
            return Err(io::Error::other(
                "the AppImage must be a file owned by your account",
            ));
        }
        verify_image_type(&mut file)?;
        Ok(Self {
            path,
            frontend,
            identity: metadata.into(),
        })
    }

    fn current_file(&self) -> io::Result<File> {
        let file = open_image(&self.path)?;
        if FileIdentity::from(file.metadata()?) != self.identity {
            return Err(io::Error::other(
                "the AppImage changed. Reopen Aethergate before trying again",
            ));
        }
        Ok(file)
    }
}

#[cfg(unix)]
fn open_image(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}

#[cfg(unix)]
fn verify_image_type(file: &mut File) -> io::Result<()> {
    let mut header = [0; 11];
    file.read_exact(&mut header)?;
    if &header[..4] != b"\x7fELF" || &header[8..] != b"AI\x02" {
        return Err(io::Error::other("the file is not a type 2 AppImage"));
    }
    Ok(())
}

#[cfg(unix)]
fn free_space(directory: &File) -> io::Result<u64> {
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::fstatvfs(directory.as_raw_fd(), stats.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let stats = unsafe { stats.assume_init() };
    let bytes = u128::from(stats.f_bavail) * u128::from(stats.f_frsize);
    Ok(u64::try_from(bytes).unwrap_or(u64::MAX))
}

#[cfg(unix)]
fn storage_error(action: &str, error: io::Error) -> String {
    if matches!(error.raw_os_error(), Some(libc::ENOSPC | libc::EDQUOT)) {
        return "There is not enough storage beside the AppImage. Free space and try again.".into();
    }
    format!("{action}: {error}")
}

#[cfg(unix)]
fn checksum(text: &str, name: &str) -> Result<[u8; 32], String> {
    let mut found = None;
    for line in text.lines() {
        let Some((hash, filename)) = line.split_once(' ') else {
            continue;
        };
        if filename.strip_prefix([' ', '*']) != Some(name) {
            continue;
        }
        if found.is_some() || hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(
                "SHA256SUMS contains an invalid or duplicate checksum for the AppImage.".into(),
            );
        }
        let mut decoded = [0; 32];
        for (index, byte) in decoded.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hash[index * 2..index * 2 + 2], 16)
                .map_err(|_| "SHA256SUMS contains an invalid AppImage checksum.")?;
        }
        found = Some(decoded);
    }
    found.ok_or_else(|| "SHA256SUMS does not list this AppImage.".into())
}

#[cfg(unix)]
#[derive(Clone, Copy, Default)]
pub struct Progress {
    pub bytes: u64,
    pub bytes_per_second: u64,
}

#[cfg(unix)]
impl Progress {
    pub fn metrics(self, release: &Release) -> crate::DownloadProgress {
        let size = release
            .package
            .as_ref()
            .map(|asset| asset.size)
            .filter(|&n| n > 0);
        crate::DownloadProgress::new(
            size.map(|total| self.bytes.min(total) as f64 / total as f64),
            Some(self.bytes_per_second),
            size.map(|total| total.saturating_sub(self.bytes)),
        )
    }
}

#[cfg(unix)]
pub struct Staged {
    target: AppImage,
    directory: TempDir,
    expected: [u8; 32],
    size: u64,
}

#[cfg(unix)]
fn download(
    release: &Release,
    target: AppImage,
    mut report: impl FnMut(Progress),
) -> Result<Staged, String> {
    let (Some(asset), Some(sums)) = (&release.package, &release.sums) else {
        return Err("The AppImage or SHA256SUMS is unavailable. Try again later.".into());
    };
    if release.frontend != target.frontend
        || asset.name != Package::AppImage.asset_name(target.frontend, &release.version)
        || sums.size > SUMS_LIMIT
    {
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
    let directory = tempfile::Builder::new()
        .prefix(".aethergate-update-")
        .tempdir_in(parent)
        .map_err(|error| storage_error("Could not stage the update beside the AppImage", error))?;
    let stage = directory.path().join("previous.AppImage");
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .open(&stage)
        .map_err(|error| storage_error("Could not create the staged update", error))?;

    let client = client()?;
    let manifest = limited_body(
        request(&client, sums.browser_download_url.clone(), METADATA_TIMEOUT)?,
        SUMS_LIMIT,
    )?;
    if manifest.len() as u64 != sums.size {
        return Err("SHA256SUMS did not match the published download size.".into());
    }
    let manifest = std::str::from_utf8(&manifest).map_err(|_| "SHA256SUMS is not valid text.")?;
    let expected = checksum(manifest, &asset.name)?;
    let mut response = request(
        &client,
        asset.browser_download_url.clone(),
        DOWNLOAD_TIMEOUT,
    )?;
    if response
        .content_length()
        .is_some_and(|size| size != asset.size)
    {
        return Err("The AppImage response did not match the published download size.".into());
    }
    let mut hash = Sha256::new();
    let mut bytes = 0;
    let mut sample = (Instant::now(), 0);
    let mut buffer = [0; 64 * 1024];
    loop {
        let length = response
            .read(&mut buffer)
            .map_err(|error| format!("The AppImage download was interrupted: {error}"))?;
        if length == 0 {
            break;
        }
        bytes += length as u64;
        if bytes > asset.size {
            return Err("The AppImage exceeded the published download size.".into());
        }
        file.write_all(&buffer[..length])
            .map_err(|error| storage_error("Could not write the AppImage download", error))?;
        hash.update(&buffer[..length]);
        let elapsed = sample.0.elapsed();
        if elapsed >= Duration::from_millis(250) || bytes == asset.size {
            report(Progress {
                bytes,
                bytes_per_second: ((bytes - sample.1) as f64 / elapsed.as_secs_f64()) as u64,
            });
            sample = (Instant::now(), bytes);
        }
    }
    if bytes != asset.size {
        return Err("The AppImage download ended before reaching the published size.".into());
    }
    if <[u8; 32]>::from(hash.finalize()) != expected {
        return Err("The download failed SHA-256 verification. Download the update again.".into());
    }
    file.sync_all()
        .map_err(|error| storage_error("Could not save the AppImage download", error))?;
    verify_image_type(&mut File::open(&stage).map_err(|error| error.to_string())?).map_err(
        |error| format!("The verified package could not be opened as an AppImage: {error}"),
    )?;
    Ok(Staged {
        target,
        directory,
        expected,
        size: asset.size,
    })
}

#[cfg(unix)]
fn exchange(left: &Path, right: &Path) -> io::Result<()> {
    let left = CString::new(left.as_os_str().as_bytes())?;
    let right = CString::new(right.as_os_str().as_bytes())?;
    if unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            left.as_ptr(),
            libc::AT_FDCWD,
            right.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(unix)]
struct LockedImage(File);

#[cfg(unix)]
impl LockedImage {
    fn acquire(file: File) -> io::Result<Self> {
        file.try_lock()?;
        Ok(Self(file))
    }
}

#[cfg(unix)]
impl Drop for LockedImage {
    fn drop(&mut self) {
        // A concurrent fork can retain the open file description until exec.
        // Release the lock at transaction end even if that copy still exists.
        let _ = self.0.unlock();
    }
}

#[cfg(unix)]
impl Staged {
    pub fn target_path(&self) -> &Path {
        &self.target.path
    }

    fn install(self) -> Result<PathBuf, String> {
        self.install_with(|directory| directory.sync_all())
    }

    fn install_with(self, sync: impl Fn(&File) -> io::Result<()>) -> Result<PathBuf, String> {
        let target = &self.target.path;
        let stage = self.directory.path().join("previous.AppImage");
        let prepare = || -> io::Result<_> {
            let mut file = open_image(&stage)?;
            if file.metadata()?.len() != self.size {
                return Err(io::Error::other("the staged AppImage changed size"));
            }
            let mut digest = Sha256::new();
            io::copy(&mut file, &mut digest)?;
            if <[u8; 32]>::from(digest.finalize()) != self.expected {
                return Err(io::Error::other(
                    "the staged AppImage failed SHA-256 verification",
                ));
            }
            file.set_permissions(fs::Permissions::from_mode(
                self.target.identity.mode & 0o777,
            ))?;
            file.sync_all()?;
            let parent = File::open(target.parent().unwrap())?;
            let staging = File::open(self.directory.path())?;
            let current = self.target.current_file()?;
            // Keep both inodes locked through the exchange and any rollback.
            let file = LockedImage::acquire(file)?;
            let current = LockedImage::acquire(current)?;
            self.target.current_file()?;
            staging.sync_all()?;
            parent.sync_all()?;
            Ok((parent, staging, current, file))
        };
        let (parent, staging, _current_lock, _new_lock) =
            prepare().map_err(|error| storage_error("Could not prepare the replacement", error))?;

        // Exchange both names atomically. The running image stays backed by its original
        // inode, and the original file remains available for rollback throughout.
        exchange(&stage, target).map_err(|error| {
            storage_error(
                "Could not replace the AppImage. The original is still in place",
                error,
            )
        })?;
        let sync_directories = || sync(&staging).and_then(|()| sync(&parent));
        if let Err(error) = sync_directories() {
            if let Err(rollback) = exchange(&stage, target) {
                let backup = self.directory.keep().join("previous.AppImage");
                return Err(format!(
                    "Could not save the replacement ({error}) or restore it ({rollback}). The original AppImage is at {}.",
                    backup.display()
                ));
            }
            return match sync_directories() {
                Ok(()) => Err(storage_error(
                    "Could not save the update. The original AppImage was restored",
                    error,
                )),
                Err(sync_error) => Err(format!(
                    "The original AppImage was restored, but the filesystem could not confirm the rollback was saved: {sync_error}"
                )),
            };
        }
        Ok(self.directory.keep().join("previous.AppImage"))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    mod desktop_integration;
    mod identity;

    use super::*;

    #[cfg(unix)]
    const ORIGINAL: &[u8] = b"\x7fELF\0\0\0\0AI\x02original";
    #[cfg(unix)]
    pub(super) const UPDATED: &[u8] = b"\x7fELF\0\0\0\0AI\x02updated";

    fn github_release(tag: &str) -> GitHubRelease {
        GitHubRelease {
            tag_name: tag.into(),
            html_url: Url::parse(&format!("{GITHUB}/{REPO}/releases/tag/{tag}")).unwrap(),
            body: Some("Release notes".into()),
            draft: false,
            prerelease: false,
            assets: vec![],
        }
    }

    #[test]
    fn stable_tags_use_semver_precedence_and_github_release_flags() {
        let version = |tag| stable_version(&github_release(tag)).unwrap();
        assert!(version("v1.10.0").cmp_precedence(&version("1.9.9")).is_gt());
        assert!(
            version("v1.10.0+linux")
                .cmp_precedence(&version("1.10.0"))
                .is_eq()
        );
        assert!(
            version("1.10.0")
                .cmp_precedence(&Version::parse("1.10.0-rc.1").unwrap())
                .is_gt()
        );
        assert!(stable_version(&github_release("v1.10.1-rc.1")).is_none());
        assert!(stable_version(&github_release("release-1.10")).is_none());
        let mut release = github_release("1.10.1");
        release.prerelease = true;
        assert!(stable_version(&release).is_none());
        release.prerelease = false;
        release.draft = true;
        assert!(stable_version(&release).is_none());
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn release_and_asset_must_match_repository_and_tag() {
        let version = Version::parse("1.10.0").unwrap();
        #[cfg(windows)]
        let package = Package::Windows;
        #[cfg(unix)]
        let package = Package::AppImage;
        let name = package.asset_name(Frontend::Gpui, &version);
        let url = format!("{GITHUB}/{REPO}/releases/download/v1.10.0/{name}");
        let asset = |url: &str| Asset {
            name: name.clone(),
            size: 500,
            browser_download_url: Url::parse(url).unwrap(),
            state: "uploaded".into(),
        };
        let mut release = github_release("v1.10.0");
        release.assets.push(asset(&url));
        let result =
            release_details(release, version.clone(), Frontend::Gpui, Some(package)).unwrap();
        assert_eq!(result.package.as_ref().unwrap().size, 500);
        assert!(!result.downloadable());

        let mut release = github_release("v1.10.0");
        release
            .assets
            .push(asset(&url.replace("v1.10.0", "v1.9.0")));
        assert!(release_details(release, version.clone(), Frontend::Gpui, Some(package)).is_err());

        let mut release = github_release("v1.10.0");
        release.html_url =
            Url::parse("https://github.com/other/repo/releases/tag/v1.10.0").unwrap();
        assert!(release_details(release, version, Frontend::Gpui, Some(package)).is_err());
    }

    #[cfg(all(unix, target_arch = "x86_64"))]
    #[test]
    fn native_update_actions_and_progress_require_the_matching_release() {
        let version = Version::parse("1.10.0").unwrap();
        for (package, command) in [
            (Package::Rpm, "sudo dnf install"),
            (Package::Deb, "sudo apt install"),
        ] {
            let name = package.asset_name(Frontend::Gpui, &version);
            let mut source = github_release("v1.10.0");
            for file in [name.as_str(), "SHA256SUMS"] {
                source.assets.push(Asset {
                    name: file.to_owned(),
                    browser_download_url: Url::parse(&format!(
                        "{GITHUB}/{REPO}/releases/download/v1.10.0/{file}"
                    ))
                    .unwrap(),
                    size: 100,
                    state: "uploaded".into(),
                });
            }
            let release =
                release_details(source, version.clone(), Frontend::Gpui, Some(package)).unwrap();
            let installation = Installation::Native(package);
            let UpdateAction::NativePackage {
                verify, install, ..
            } = release.action(&installation)
            else {
                panic!("missing package instructions")
            };
            assert!(verify.contains(&name));
            assert_eq!(install, format!("{command} './{name}'"));
            assert!(matches!(
                release.action(&Installation::AppImage(Err("manual".into()))),
                UpdateAction::Missing
            ));
            let progress = Progress {
                bytes: 25,
                bytes_per_second: 10,
            }
            .metrics(&release);
            assert_eq!(progress.fraction, Some(0.25));
            assert_eq!(progress.eta_seconds, Some(8));
            let done = Progress {
                bytes: 100,
                bytes_per_second: 0,
            }
            .metrics(&release);
            assert_eq!(done.remaining_bytes, Some(0));
            assert_eq!(done.eta_seconds, None);
        }
    }

    #[test]
    fn only_official_https_release_cdn_redirects_are_accepted() {
        let source = Url::parse(&format!(
            "{GITHUB}/{REPO}/releases/download/v1.0.0/SHA256SUMS"
        ))
        .unwrap();
        let cdn =
            Url::parse("https://release-assets.githubusercontent.com/asset?token=value").unwrap();
        assert!(trusted_redirect(&source, &cdn));
        for url in [
            "http://release-assets.githubusercontent.com/asset",
            "https://release-assets.githubusercontent.com.evil.test/asset",
            "https://user@release-assets.githubusercontent.com/asset",
            "https://release-assets.githubusercontent.com:8443/asset",
        ] {
            assert!(!trusted_redirect(&source, &Url::parse(url).unwrap()));
        }
        assert!(!trusted_redirect(&Url::parse(API).unwrap(), &cdn));
    }

    #[cfg(unix)]
    #[test]
    fn manifest_requires_exactly_one_valid_checksum_for_the_selected_file() {
        let hash = "a0".repeat(32);
        let name = "Aethergate-1.0.0-x86_64.AppImage";
        let binary_entry = format!("{hash} *{name}");
        assert_eq!(checksum(&binary_entry, name).unwrap(), [0xa0; 32]);
        assert!(checksum(&format!("{hash}  {name}.backup"), name).is_err());
        assert!(checksum(&format!("{}  {name}", "+1".repeat(32)), name).is_err());
        assert!(checksum(&format!("{hash}  {name}\n{binary_entry}"), name).is_err());
    }

    #[cfg(unix)]
    pub(super) fn fake_image(root: &Path) -> AppImage {
        let path = root.join("Installed copy.AppImage");
        fs::write(&path, ORIGINAL).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o750)).unwrap();
        AppImage::open(path, Frontend::Gpui).unwrap()
    }

    #[cfg(unix)]
    pub(super) fn stage(target: AppImage, bytes: &[u8]) -> Staged {
        let directory = tempfile::tempdir_in(target.path.parent().unwrap()).unwrap();
        fs::write(directory.path().join("previous.AppImage"), bytes).unwrap();
        Staged {
            target,
            directory,
            expected: Sha256::digest(UPDATED).into(),
            size: UPDATED.len() as u64,
        }
    }

    #[cfg(unix)]
    #[test]
    fn completed_install_lock_is_released_even_with_an_inherited_descriptor() {
        let root = tempfile::tempdir().unwrap();
        let image = fake_image(root.path());
        let original = image.current_file().unwrap();
        // Like a fork before exec, dup keeps the same open file description alive.
        let inherited = original.try_clone().unwrap();
        let competitor = image.current_file().unwrap();
        let lock = LockedImage::acquire(original).unwrap();
        assert!(matches!(
            competitor.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        drop(lock);
        competitor.try_lock().unwrap();
        drop(inherited);
    }

    #[cfg(unix)]
    #[test]
    fn replacement_preserves_permissions_and_backup_and_rejects_a_stale_instance() {
        let root = tempfile::tempdir().unwrap();
        let target = fake_image(root.path());
        let stale = stage(target.clone(), UPDATED);
        let backup = stage(target.clone(), UPDATED).install().unwrap();
        assert_eq!(fs::read(&target.path).unwrap(), UPDATED);
        assert_eq!(fs::read(backup).unwrap(), ORIGINAL);
        assert_eq!(fs::metadata(&target.path).unwrap().mode() & 0o777, 0o750);
        assert!(stale.install().unwrap_err().contains("AppImage changed"));
        assert_eq!(fs::read(&target.path).unwrap(), UPDATED);
    }

    #[cfg(unix)]
    #[test]
    fn corrupt_staging_and_failed_commit_leave_the_original_image_in_place() {
        let root = tempfile::tempdir().unwrap();
        let target = fake_image(root.path());
        let mut corrupt = UPDATED.to_vec();
        *corrupt.last_mut().unwrap() ^= 1;
        let staged = stage(target.clone(), &corrupt);
        let directory = staged.directory.path().to_owned();
        assert!(staged.install().unwrap_err().contains("SHA-256"));
        assert!(!directory.exists());
        assert_eq!(fs::read(&target.path).unwrap(), ORIGINAL);

        let staged = stage(target.clone(), UPDATED);
        let directory = staged.directory.path().to_owned();
        let failed = std::cell::Cell::new(false);
        let result = staged.install_with(|file| {
            if failed.replace(true) {
                file.sync_all()
            } else {
                assert_eq!(fs::read(&target.path).unwrap(), UPDATED);
                Err(io::Error::other("simulated commit failure"))
            }
        });
        assert!(
            result
                .unwrap_err()
                .contains("original AppImage was restored")
        );
        assert!(!directory.exists());
        assert_eq!(fs::read(&target.path).unwrap(), ORIGINAL);
    }

    #[cfg(unix)]
    #[test]
    #[cfg(target_arch = "x86_64")]
    fn insufficient_space_is_reported_before_staging_or_fetching() {
        let root = tempfile::tempdir().unwrap();
        let target = fake_image(root.path());
        let version = Version::new(1, 0, 0);
        let package = Package::AppImage;
        let mut release = github_release("v1.0.0");
        for (name, size) in [
            (package.asset_name(Frontend::Gpui, &version), u64::MAX),
            ("SHA256SUMS".into(), 250),
        ] {
            release.assets.push(Asset {
                browser_download_url: Url::parse(&format!(
                    "{GITHUB}/{REPO}/releases/download/v1.0.0/{name}"
                ))
                .unwrap(),
                name,
                size,
                state: "uploaded".into(),
            });
        }
        let release = release_details(release, version, Frontend::Gpui, Some(package)).unwrap();
        let Err(error) = download(&release, target.clone(), |_| {}) else {
            panic!("download unexpectedly succeeded");
        };
        assert!(error.contains("not enough storage"));
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
        assert_eq!(fs::read(&target.path).unwrap(), ORIGINAL);
    }

    #[cfg(unix)]
    #[test]
    #[cfg(target_arch = "x86_64")]
    #[ignore = "downloads the latest official x86-64 AppImage from GitHub"]
    fn live_appimage_download() {
        let release = check_since(
            &Version::new(0, 0, 0),
            Frontend::Gpui,
            Some(Package::AppImage),
        )
        .unwrap()
        .unwrap();
        let root = tempfile::tempdir().unwrap();
        let target = fake_image(root.path());
        let mut bytes = 0;
        let staged = download(&release, target.clone(), |progress| bytes = progress.bytes).unwrap();
        assert_eq!(bytes, release.package.unwrap().size);
        assert_eq!(fs::read(&target.path).unwrap(), ORIGINAL);
        let backup = staged.install().unwrap();
        assert_eq!(fs::read(backup).unwrap(), ORIGINAL);
        assert_eq!(fs::metadata(&target.path).unwrap().len(), bytes);
    }
}
