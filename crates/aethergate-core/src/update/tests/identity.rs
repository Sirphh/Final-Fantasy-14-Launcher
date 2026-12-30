use super::*;

#[cfg(target_arch = "x86_64")]
fn release_for(installation: &Installation, names: &[&str]) -> Release {
    let mut release = github_release("v1.2.3");
    for name in names.iter().copied().chain(["SHA256SUMS"]) {
        release.assets.push(Asset {
            name: name.into(),
            browser_download_url: Url::parse(&format!(
                "{GITHUB}/{REPO}/releases/download/v1.2.3/{name}"
            ))
            .unwrap(),
            size: 123,
            state: "uploaded".into(),
        });
    }
    release_details(
        release,
        Version::new(1, 2, 3),
        installation.frontend(),
        installation.package(),
    )
    .unwrap()
}

#[test]
#[cfg(target_arch = "x86_64")]
fn mixed_releases_select_only_the_matching_frontend_and_format() {
    #[cfg(unix)]
    let cases = [
        (
            Installation::Native(Package::Deb),
            Installation::QmlNative(Package::Deb),
            "aethergate_1.2.3-1_amd64.deb",
            "aethergate-qml_1.2.3-1_amd64.deb",
        ),
        (
            Installation::Native(Package::Rpm),
            Installation::QmlNative(Package::Rpm),
            "aethergate-1.2.3-1.x86_64.rpm",
            "aethergate-qml-1.2.3-1.x86_64.rpm",
        ),
        (
            Installation::AppImage(Err("manual".into())),
            Installation::QmlAppImage(Err("manual".into())),
            "Aethergate-1.2.3-x86_64.AppImage",
            "Aethergate-QML-1.2.3-x86_64.AppImage",
        ),
    ];
    #[cfg(windows)]
    let cases = [(
        Installation::detect(),
        Installation::detect_for(Frontend::Qml),
        "Aethergate-1.2.3-windows-x86_64.exe",
        "Aethergate-QML-1.2.3-windows-x86_64.exe",
    )];
    for (gpui, qml, gpui_asset, qml_asset) in cases {
        for (own, other, expected, foreign) in [
            (&gpui, &qml, gpui_asset, qml_asset),
            (&qml, &gpui, qml_asset, gpui_asset),
        ] {
            let missing = release_for(own, &[foreign]);
            assert!(missing.package.is_none());
            assert!(matches!(missing.action(own), UpdateAction::Missing));

            let release = release_for(own, &[foreign, expected]);
            assert_eq!(release.package.as_ref().unwrap().name, expected);
            assert!(matches!(release.action(other), UpdateAction::Missing));
            match release.action(own) {
                #[cfg(unix)]
                UpdateAction::NativePackage {
                    name,
                    verify,
                    install,
                } => {
                    assert_eq!(name, expected);
                    assert!(verify.contains(expected) && install.contains(expected));
                }
                #[cfg(unix)]
                UpdateAction::ManualAppImage("manual") => {
                    assert_eq!(own.package(), Some(Package::AppImage))
                }
                #[cfg(windows)]
                UpdateAction::Windows(asset) => assert_eq!(asset.name, expected),
                _ => panic!("missing action for {expected}"),
            }
        }
    }
}

/// The release tooling publishes this list, and nothing else.
#[test]
fn updater_names_match_the_published_release_assets() {
    let manifest: toml::Table = include_str!("../../../../../packaging/release-assets.toml")
        .parse()
        .unwrap();
    assert_eq!(manifest.keys().collect::<Vec<_>>(), ["gpui", "qml"]);
    // QML has no Windows package, so its updater must find nothing to offer.
    #[cfg(windows)]
    let (platform, cases) = (
        "windows",
        [
            (Frontend::Gpui, "gpui", vec![Package::Windows]),
            (Frontend::Qml, "qml", vec![]),
        ],
    );
    #[cfg(unix)]
    let (platform, cases) = {
        let packages = vec![Package::AppImage, Package::Deb, Package::Rpm];
        (
            "linux",
            [
                (Frontend::Gpui, "gpui", packages.clone()),
                (Frontend::Qml, "qml", packages),
            ],
        )
    };
    for version in ["1.2.3", "1.2.3-beta.4"] {
        let parsed = Version::parse(version).unwrap();
        for (frontend, key, packages) in &cases {
            let table = &manifest[*key];
            assert_eq!(table["title"].as_str(), Some(frontend.name()));
            let published: Vec<_> = table
                .get(platform)
                .and_then(|names| names.as_array())
                .into_iter()
                .flatten()
                .map(|name| name.as_str().unwrap().replace("{version}", version))
                .collect();
            let expected: Vec<_> = packages
                .iter()
                .map(|package| package.asset_name(*frontend, &parsed))
                .collect();
            assert_eq!(published, expected);
        }
    }
}

#[test]
#[cfg(unix)]
fn native_detection_pairs_the_binary_with_its_own_marker() {
    let root = tempfile::tempdir().unwrap();
    let gpui = root.path().join("bin/ffxiv-native-launcher");
    let qml = root.path().join("bin/aethergate-qml");
    let detect = |frontend, exe: &Path| Installation::native(frontend, Some(exe)).package();
    let marker = |id: &str, value: &str| {
        let directory = root.path().join("share").join(id);
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("package-format"), value).unwrap();
    };
    marker("aethergate", "deb\n");
    assert_eq!(detect(Frontend::Qml, &qml), None);
    marker("aethergate-qml", "rpm\n");
    assert_eq!(detect(Frontend::Gpui, &gpui), Some(Package::Deb));
    assert_eq!(detect(Frontend::Qml, &qml), Some(Package::Rpm));
    assert_eq!(detect(Frontend::Gpui, &qml), None);
    assert_eq!(detect(Frontend::Qml, &gpui), None);
    marker("aethergate", "invalid");
    assert_eq!(detect(Frontend::Gpui, &gpui), None);
}

#[test]
#[cfg(all(unix, target_arch = "x86_64"))]
fn appimage_download_rejects_the_other_asset_before_staging_or_fetching() {
    let root = tempfile::tempdir().unwrap();
    let image = fake_image(root.path());
    let qml = Installation::QmlAppImage(Ok(
        AppImage::open(image.path.clone(), Frontend::Qml).unwrap()
    ));
    let gpui = Installation::AppImage(Ok(image));
    let assets = [
        "Aethergate-1.2.3-x86_64.AppImage",
        "Aethergate-QML-1.2.3-x86_64.AppImage",
    ];
    for (own, other) in [(&gpui, &qml), (&qml, &gpui)] {
        let mut release = release_for(own, &assets);
        // Also stop before the network if the frontend check ever regresses.
        release.package.as_mut().unwrap().size = u64::MAX;
        assert!(matches!(
            release.action(own),
            UpdateAction::DownloadAppImage
        ));
        let target = other.image().unwrap().as_ref().unwrap().clone();
        let Err(error) = download(&release, target, |_| panic!("unexpected transfer")) else {
            panic!("cross-frontend download accepted");
        };
        assert!(error.contains("unexpected AppImage metadata"));
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
}
