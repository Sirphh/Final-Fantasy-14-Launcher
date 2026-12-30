use super::*;

/// The release tooling publishes this list, and nothing else.
#[test]
fn updater_names_match_the_published_release_assets() {
    let manifest: toml::Table = include_str!("../../../../../packaging/release-assets.toml")
        .parse()
        .unwrap();
    #[cfg(windows)]
    let (platform, packages) = ("windows", vec![Package::Windows]);
    #[cfg(unix)]
    let (platform, packages) = ("linux", vec![Package::AppImage, Package::Deb, Package::Rpm]);
    for version in ["1.2.3", "1.2.3-beta.4"] {
        let parsed = Version::parse(version).unwrap();
        let published: Vec<_> = manifest[platform]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| name.as_str().unwrap().replace("{version}", version))
            .collect();
        let expected: Vec<_> = packages
            .iter()
            .map(|package| package.asset_name(&parsed))
            .collect();
        assert_eq!(published, expected);
    }
}

#[test]
#[cfg(unix)]
fn both_executables_find_the_marker_of_their_package() {
    let root = tempfile::tempdir().unwrap();
    let share = root.path().join("share/aethergate");
    fs::create_dir_all(&share).unwrap();
    let detect = |path: &str| Installation::native(Some(&root.path().join(path))).package();
    for (marker, package) in [
        ("deb\n", Some(Package::Deb)),
        ("rpm\n", Some(Package::Rpm)),
        ("invalid", None),
    ] {
        fs::write(share.join("package-format"), marker).unwrap();
        assert_eq!(detect("bin/ffxiv-native-launcher"), package);
        assert_eq!(detect("bin/aethergate-qml"), package);
        assert_eq!(detect("libexec/aethergate-qml"), None);
    }
    assert_eq!(Installation::native(None).package(), None);
}
