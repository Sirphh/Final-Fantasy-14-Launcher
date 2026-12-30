use super::*;
use std::os::unix::fs::symlink;

const ENTRY: &str = "applications/aethergate.desktop";
const LINK: &str = "ffxiv-native-launcher/appimage/aethergate";
const TEMPLATE: &str = include_str!("../../../../../packaging/aethergate.desktop");

fn register(image: &Path, data: &Path) {
    desktop::integrate(
        Frontend::Gpui,
        image,
        data,
        data.parent(),
        std::iter::empty(),
    )
    .unwrap();
}

#[test]
fn qml_and_gpui_keep_separate_visible_shortcuts_and_links() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("share");
    let gpui = fake_image(root.path());
    let qml = root.path().join("renamed.AppImage");
    fs::copy(&gpui.path, &qml).unwrap();
    let entry = data.join("applications/aethergate-qml.desktop");
    let link = data.join("aethergate-qml/appimage/aethergate-qml");
    let register_qml = |path: &Path| {
        desktop::integrate(Frontend::Qml, path, &data, None, std::iter::empty()).unwrap()
    };

    register(&gpui.path, &data);
    let original = fs::read_to_string(data.join(ENTRY)).unwrap();
    register_qml(&qml);
    let shortcut = fs::read_to_string(&entry).unwrap();
    for key in [
        "Name=Aethergate QML",
        "Icon=aethergate-qml",
        "StartupWMClass=aethergate-qml",
        "X-Aethergate-QML-AppImage=true",
    ] {
        assert!(shortcut.lines().any(|line| line == key));
    }
    for suffix in ["", " --launch", " --offline"] {
        assert!(shortcut.lines().any(|line| line.starts_with("Exec=")
            && line.ends_with(&format!("\"{}\"{suffix}", link.display()))));
    }
    assert!(!shortcut.contains("NoDisplay"));
    assert!(
        data.join("icons/hicolor/scalable/apps/aethergate-qml.svg")
            .is_file()
    );
    let moved = root.path().join("moved.AppImage");
    fs::rename(&qml, &moved).unwrap();
    register_qml(&moved);
    register(&gpui.path, &data);
    assert_eq!(fs::read_link(&link).unwrap(), moved);
    assert_eq!(fs::read_link(data.join(LINK)).unwrap(), gpui.path);
    assert_eq!(fs::read_to_string(&entry).unwrap(), shortcut);
    assert_eq!(fs::read_to_string(data.join(ENTRY)).unwrap(), original);

    // Neither frontend may claim the other one's marked file under its own ID.
    fs::write(&entry, &original).unwrap();
    fs::write(data.join(ENTRY), &shortcut).unwrap();
    register_qml(&moved);
    register(&gpui.path, &data);
    assert_eq!(fs::read_to_string(&entry).unwrap(), original);
    assert_eq!(fs::read_to_string(data.join(ENTRY)).unwrap(), shortcut);
}

#[test]
fn stable_shortcut_follows_repeated_replacements_and_survives_failed_updates() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("user data");
    let image = fake_image(root.path());
    let link = data.join(LINK);
    register(&image.path, &data);
    let entry = data.join(ENTRY);
    let original = fs::metadata(&entry).unwrap().ino();
    let shortcut = fs::read_to_string(&entry).unwrap();
    for line in TEMPLATE.lines().filter(|line| !line.starts_with("Exec=")) {
        assert!(shortcut.lines().any(|s| s == line), "{line}");
    }
    for suffix in ["", " --launch", " --offline"] {
        assert!(shortcut.lines().any(|line| line.starts_with("Exec=")
            && line.ends_with(&format!("\"{}\"{suffix}", link.display()))));
    }
    assert!(
        data.join("icons/hicolor/scalable/apps/aethergate.svg")
            .is_file()
    );
    assert!(!shortcut.contains("NoDisplay"));
    assert!(!shortcut.contains("Installed copy"));

    drop(stage(image.clone(), UPDATED));
    assert!(stage(image.clone(), b"bad").install().is_err());
    assert_eq!(fs::read(&link).unwrap(), ORIGINAL);
    let first_sync = std::cell::Cell::new(true);
    let failed = stage(image.clone(), UPDATED).install_with(|file| {
        if first_sync.replace(false) {
            assert_eq!(fs::read(&link)?, UPDATED);
            return Err(io::Error::other("simulated sync failure"));
        }
        file.sync_all()
    });
    assert!(
        failed
            .unwrap_err()
            .contains("original AppImage was restored")
    );
    assert_eq!(fs::read(&link).unwrap(), ORIGINAL);

    for _ in 0..2 {
        let current = AppImage::open(image.path.clone(), Frontend::Gpui).unwrap();
        let backup = stage(current, UPDATED).install().unwrap();
        // The menu works even if we exit before post-install repair.
        assert_eq!(fs::read(&link).unwrap(), UPDATED);
        register(&image.path, &data);
        assert_eq!(fs::metadata(&entry).unwrap().ino(), original);
        assert_eq!(fs::read_dir(data.join("applications")).unwrap().count(), 1);
        assert!(backup.is_file());
    }
}

#[test]
fn repairs_stale_paths_and_pins_without_exposing_image_filenames_to_exec() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("share");
    fs::create_dir_all(data.join("applications")).unwrap();
    let image = fake_image(root.path());
    let old = TEMPLATE.replace("ffxiv-native-launcher", "\"/gone/Aethergate-0.1.AppImage\"");
    let alias = data.join("applications/Aethergate-0.1.desktop");
    fs::write(&alias, &old).unwrap();
    fs::write(data.join(ENTRY), old).unwrap();
    register(&image.path, &data);
    let entry = fs::read_to_string(data.join(ENTRY)).unwrap();
    assert!(!entry.contains("NoDisplay"));
    assert!(!entry.contains("/gone/"));
    let pinned = fs::read_to_string(alias).unwrap();
    assert_eq!(pinned.replace("NoDisplay=true\n", ""), entry);

    let moved = root.path().join("a $HOME %U `cmd` ; \" ' \\\nAppImage");
    fs::rename(&image.path, &moved).unwrap();
    register(&moved, &data);
    assert_eq!(fs::read_link(data.join(LINK)).unwrap(), moved);
    assert_eq!(fs::read_to_string(data.join(ENTRY)).unwrap(), entry);

    let backup = root
        .path()
        .join(".aethergate-update-test/previous.AppImage");
    fs::create_dir(backup.parent().unwrap()).unwrap();
    fs::copy(&moved, &backup).unwrap();
    register(&backup, &data);
    assert_eq!(fs::read_link(data.join(LINK)).unwrap(), moved);
}

#[test]
fn old_local_build_and_manager_share_one_visible_menu_item() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("share");
    let image = fake_image(root.path());
    fs::create_dir_all(data.join("applications")).unwrap();
    let legacy = TEMPLATE
        .replace("Play using saved settings", "Play using external launcher")
        .replace(
            "ffxiv-native-launcher",
            root.path()
                .join(".local/bin/ffxiv-native-launcher")
                .to_str()
                .unwrap(),
        );
    fs::write(data.join(ENTRY), legacy).unwrap();
    let managed = data.join("applications/appimage-aethergate.desktop");
    let content = TEMPLATE
        .replace("ffxiv-native-launcher", "/apps/Aethergate.AppImage")
        .replace(
            "Type=Application",
            "Type=Application\nX-CachyOS-PI-AppImage=/apps/Aethergate.AppImage",
        );
    fs::write(&managed, &content).unwrap();
    for _ in 0..2 {
        register(&image.path, &data);
        assert_eq!(fs::read_to_string(&managed).unwrap(), content);
        let entry = fs::read_to_string(data.join(ENTRY)).unwrap();
        assert!(entry.contains("NoDisplay=true"));
        assert!(!entry.contains(".local/bin"));
        assert_eq!(fs::read_link(data.join(LINK)).unwrap(), image.path);
    }
    fs::remove_file(managed).unwrap();
    register(&image.path, &data);
    assert!(
        !fs::read_to_string(data.join(ENTRY))
            .unwrap()
            .contains("NoDisplay")
    );
}

#[test]
fn leaves_native_managed_and_unrecognized_desktop_files_alone() {
    let root = tempfile::tempdir().unwrap();
    let image = fake_image(root.path());
    let system = root.path().join("usr/share");
    fs::create_dir_all(system.join("applications")).unwrap();
    fs::write(system.join(ENTRY), TEMPLATE).unwrap();
    let data = root.path().join("share");
    desktop::integrate(
        Frontend::Gpui,
        &image.path,
        &data,
        None,
        std::iter::once(system.clone()),
    )
    .unwrap();
    assert!(!data.exists());

    fs::create_dir_all(data.join("applications")).unwrap();
    let entry = data.join(ENTRY);
    symlink(system.join(ENTRY), &entry).unwrap();
    register(&image.path, &data);
    assert!(entry.is_symlink());
    fs::remove_file(&entry).unwrap();
    for command in [
        "/usr/bin/ffxiv-native-launcher",
        "/apps/another-tool",
        "/apps/Aethergate.AppImage\nX-AppImage-Integrate=true",
    ] {
        let custom = TEMPLATE.replace("ffxiv-native-launcher", command);
        fs::write(&entry, &custom).unwrap();
        register(&image.path, &data);
        assert_eq!(fs::read_to_string(&entry).unwrap(), custom);
        assert!(!data.join(LINK).exists());
    }
}

#[test]
fn escapes_desktop_field_codes_and_reserved_characters_in_data_home() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(r#"share %U "$`\ data"#);
    let image = fake_image(root.path());
    register(&image.path, &data);
    let entry = fs::read_to_string(data.join(ENTRY)).unwrap();
    let commands: Vec<_> = entry.lines().filter(|s| s.starts_with("Exec=")).collect();
    assert_eq!(commands.len(), 3);
    for command in commands {
        assert!(command.starts_with("Exec=env "));
        assert!(
            command.contains(r#"share %%U \\"\\$\\`\\\\ data/"#),
            "{command}"
        );
    }
    assert_eq!(fs::read(data.join(LINK)).unwrap(), ORIGINAL);
}

#[test]
fn failed_repair_leaves_existing_shortcut_and_regular_files_intact() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("share");
    let image = fake_image(root.path());
    fs::create_dir_all(data.join("applications")).unwrap();
    fs::write(data.join(ENTRY), TEMPLATE).unwrap();
    fs::create_dir_all(data.join(LINK).parent().unwrap()).unwrap();
    fs::write(data.join(LINK), "user file").unwrap();
    assert!(
        desktop::integrate(Frontend::Gpui, &image.path, &data, None, std::iter::empty()).is_err()
    );
    assert_eq!(fs::read_to_string(data.join(ENTRY)).unwrap(), TEMPLATE);
    assert_eq!(fs::read_to_string(data.join(LINK)).unwrap(), "user file");
}

#[test]
fn shortcut_lookup_is_read_only_and_uses_only_the_owned_primary_exec() {
    use desktop::Shortcut::{Missing, Target, Unavailable};
    use std::{env, process::Command};

    // Exercise both XDG paths and extraction modes without changing the test runner's environment.
    let Some(data) = env::var_os("AETHERGATE_SHORTCUT_FIXTURE") else {
        for (custom, extract) in [(false, false), (true, false), (true, true)] {
            let root = tempfile::tempdir().unwrap();
            let data = if custom {
                root.path().join(r#"share %U "$`\ data"#)
            } else {
                root.path().join(".local/share")
            };
            let mut test = Command::new(env::current_exe().unwrap());
            test.args(["--exact", std::thread::current().name().unwrap()])
                .env_clear()
                .env("HOME", root.path())
                .env("AETHERGATE_SHORTCUT_FIXTURE", &data);
            test.env(
                "XDG_DATA_HOME",
                if custom { &data } else { Path::new("relative") },
            );
            if extract {
                test.env("APPIMAGE_EXTRACT_AND_RUN", "1");
            }
            let output = test.output().unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
        }
        return;
    };

    let data = PathBuf::from(data);
    assert_eq!(desktop::shortcut_target(), Missing);
    assert!(!data.exists());
    let entry = data.join(ENTRY);
    let link = data.join(LINK);
    let root = tempfile::tempdir().unwrap();
    let image = fake_image(root.path());
    register(&image.path, &data);
    let original = fs::read_to_string(&entry).unwrap();
    let inode = fs::symlink_metadata(&link).unwrap().ino();
    assert_eq!(desktop::shortcut_target(), Target(image.path.clone()));
    assert_eq!(fs::read_to_string(&entry).unwrap(), original);
    assert_eq!(fs::symlink_metadata(&link).unwrap().ino(), inode);

    for command in ["/gone/Old.AppImage", "\"/gone/Old copy.AppImage\""] {
        fs::write(&entry, TEMPLATE.replace("ffxiv-native-launcher", command)).unwrap();
        assert_eq!(
            desktop::shortcut_target(),
            Target(command.trim_matches('"').into())
        );
    }
    let legacy = fs::read_to_string(&entry).unwrap();
    let manager = data.join("applications/appimage-aethergate.desktop");
    fs::rename(&entry, &manager).unwrap();
    assert_eq!(desktop::shortcut_target(), Missing);
    symlink(&manager, &entry).unwrap();
    assert_eq!(desktop::shortcut_target(), Unavailable);
    fs::remove_file(&entry).unwrap();
    for contents in [
        legacy.replace("Name=Aethergate", "Name=Foreign"),
        legacy.replace(
            "Type=Application",
            "Type=Application\nX-CachyOS-PI-AppImage=true",
        ),
        original.replace("Name=Aethergate", "Name=Foreign"),
        original.replace("X-Aethergate-AppImage=true", "X-GearLever-Managed=true"),
        original.replace("X-Aethergate-AppImage=true", ""),
        original.replacen("Exec=", "Exec=/bin/sh -c ", 1),
        original.replacen("Exec=", "Exec=/other.AppImage\nExec=", 1),
        TEMPLATE.replace("ffxiv-native-launcher", "/bin/tool /other.AppImage"),
        TEMPLATE.replace(
            "ffxiv-native-launcher",
            "\"/one.AppImage\" \"/two.AppImage\"",
        ),
        legacy.replace("Old copy", "%U"),
    ] {
        fs::write(&entry, &contents).unwrap();
        assert_eq!(desktop::shortcut_target(), Unavailable);
        assert_eq!(fs::read_to_string(&entry).unwrap(), contents);
    }

    fs::write(&entry, &original).unwrap();
    assert_eq!(desktop::shortcut_target(), Target(image.path));
    fs::remove_file(&link).unwrap();
    assert_eq!(desktop::shortcut_target(), Missing);
    assert!(!link.is_symlink());
    fs::write(&link, "occupied").unwrap();
    assert_eq!(desktop::shortcut_target(), Unavailable);
    assert_eq!(fs::read_to_string(&link).unwrap(), "occupied");
}
