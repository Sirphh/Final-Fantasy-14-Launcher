//! Downloaded pictures and profiles on disk.

use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
    time::Duration,
};

use sha2::{Digest, Sha256};

use crate::bulletin::read_body;

pub(super) const IMAGE_LIMIT: u64 = 2 * 1024 * 1024;
/// A picture is downloaded again after this time. Normally a new one has a new address anyway.
pub(super) const IMAGE_AGE: Duration = Duration::from_secs(30 * 24 * 3600);

pub(super) fn image_key(url: &str) -> String {
    format!("{:x}.img", Sha256::digest(url.as_bytes()))
}

pub(super) struct Cache(pub(super) Option<PathBuf>);

impl Cache {
    pub(super) fn new(folder: &str) -> Self {
        Self(crate::files::cache_root().map(|path| path.join(folder)))
    }

    pub(super) fn read(&self, key: &str, limit: u64, ttl: Option<Duration>) -> Option<Vec<u8>> {
        let path = self.0.as_ref()?.join(key);
        let file = crate::files::open_cache(path).ok()?;
        let metadata = file.metadata().ok()?;
        if !metadata.is_file() || metadata.len() > limit {
            return None;
        }
        if let Some(ttl) = ttl
            && metadata.modified().ok()?.elapsed().ok()? >= ttl
        {
            return None;
        }
        read_body(file, limit).ok()
    }

    pub(super) fn write(&self, key: &str, bytes: &[u8]) -> io::Result<()> {
        let root = self
            .0
            .as_ref()
            .ok_or_else(|| io::Error::other("No cache directory"))?;
        let mut directory = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut directory, 0o700);
        directory.recursive(true).create(root)?;
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        file.write_all(bytes)?;
        file.persist(root.join(key))?;
        Ok(())
    }

    /// Delete the oldest pictures once all of them together take up more than `limit` bytes.
    pub(super) fn prune(&self, limit: u64) {
        let Some(entries) = self.0.as_ref().and_then(|root| fs::read_dir(root).ok()) else {
            return;
        };
        let mut images: Vec<_> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()? != "img" {
                    return None;
                }
                let metadata = entry.metadata().ok()?;
                Some((metadata.modified().ok()?, metadata.len(), path))
            })
            .collect();
        images.sort_unstable_by_key(|(time, ..)| std::cmp::Reverse(*time));
        let mut size = 0;
        for (_, bytes, path) in images {
            size += bytes;
            if size > limit {
                let _ = fs::remove_file(path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::cached_artwork, *};
    use std::{cell::Cell, time::SystemTime};

    const PICTURE: &[u8] = include_bytes!("../../../../assets/crystal.png");

    fn age(cache: &Cache, key: &str, days: u64) {
        fs::File::options()
            .write(true)
            .open(cache.0.as_ref().unwrap().join(key))
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(days * 24 * 3600))
            .unwrap();
    }

    #[test]
    fn a_picture_is_downloaded_once_and_again_if_it_is_damaged_or_old() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache(Some(dir.path().join("news/pictures")));
        let url = "https://img.finalfantasyxiv.com/n/example.png";
        let key = image_key(url);
        let requests = Cell::new(0);
        let load = |answer: Option<&[u8]>| {
            let image = cached_artwork(&cache, url, 48, || {
                requests.set(requests.get() + 1);
                answer.map(<[u8]>::to_vec)
            });
            (image.map(|image| image.width()), requests.replace(0))
        };
        assert_eq!(load(None), (None, 1));
        // Only a usable picture is kept.
        assert_eq!(load(Some(b"<html>Maintenance</html>")), (None, 1));
        assert_eq!(load(Some(PICTURE)), (Some(48), 1));
        assert_eq!(load(None), (Some(48), 0));

        cache.write(&key, b"damaged").unwrap();
        assert_eq!(load(Some(PICTURE)), (Some(48), 1));
        assert_eq!(load(None), (Some(48), 0));

        // An old picture is better than none.
        age(&cache, &key, 31);
        assert_eq!(load(None), (Some(48), 1));
        assert_eq!(load(Some(PICTURE)), (Some(48), 1));
        assert_eq!(load(None), (Some(48), 0));

        // Without a place to store it, it still shows.
        let image = cached_artwork(&Cache(None), url, 48, || Some(PICTURE.to_vec()));
        assert!(image.is_some());
    }

    #[test]
    fn only_the_oldest_pictures_are_removed_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache(Some(dir.path().to_owned()));
        for (days, key) in ["new.img", "older.img", "oldest.img"].iter().enumerate() {
            cache.write(key, &[0; 100]).unwrap();
            age(&cache, key, days as u64);
        }
        cache.write("42.json", &[0; 1000]).unwrap();
        cache.prune(200);
        let mut left: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["42.json", "new.img", "older.img"]);
    }
}
