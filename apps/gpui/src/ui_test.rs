//! Draw the interface on GPUI's test platform, without a display or player data.
use super::*;
use aethergate_core::{Artwork, Theme};
// GPUI has a `test` of its own.
use core::prelude::v1::test;
use gpui::{TestAppContext, VisualTestContext, size};
use std::{
    env, fs, ops::Deref, os::unix::fs::PermissionsExt, path::Path, process::Command, thread,
};

/// Run a test in a process of its own, with an empty home and no programs.
fn isolated(name: &str, test: impl FnOnce(&Path)) {
    if let Some(home) = env::var_os("AETHERGATE_TEST_CHILD") {
        return test(Path::new(&home));
    }
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", &format!("ui_test::{name}"), "--nocapture"])
        .env_clear()
        .env("AETHERGATE_TEST_CHILD", home.path())
        .env("AETHERGATE_TEST_CASE", name)
        .env("HOME", home.path())
        .env("PATH", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

struct Ui {
    cx: VisualTestContext,
    window: WindowHandle<Launcher>,
}

impl Ui {
    fn open(change: impl FnOnce(&mut LauncherConfig)) -> Self {
        let mut config = LauncherConfig::default();
        change(&mut config);
        config.save().unwrap();
        let startup = Ok(setup::Startup {
            config,
            first_run: false,
            has_config: true,
        });
        let opening = Opening {
            offline: true,
            layout_drafts: false,
            qt: true,
            qt_failed: false,
        };
        let mut cx = TestAppContext::single();
        let window = cx.add_window(|window, cx| {
            Launcher::new(opening, startup, update::Updater::new(true), window, cx)
        });
        let cx = VisualTestContext::from_window(window.into(), &cx);
        let mut ui = Self { cx, window };
        ui.resize(1280., 800.);
        ui.until("the launcher is ready", |s| {
            s.launch.session() == Session::Ready
        });
        ui
    }

    fn resize(&mut self, width: f32, height: f32) {
        self.cx
            .simulate_resize(size(gpui::px(width), gpui::px(height)));
    }

    fn change<R>(&mut self, f: impl FnOnce(&mut Launcher, &mut Context<Launcher>) -> R) -> R {
        let result = self
            .window
            .update(&mut self.cx, |s, _, cx| f(s, cx))
            .unwrap();
        self.cx.run_until_parked();
        result
    }

    /// The workers are real threads, unlike GPUI's clock.
    fn until(&mut self, what: &str, ready: impl Fn(&Launcher) -> bool) {
        for _ in 0..500 {
            self.cx.executor().advance_clock(Duration::from_millis(20));
            self.cx.run_until_parked();
            if self.change(|s, _| ready(s)) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("waited in vain until {what}");
    }

    /// Where a control is, or was when it last showed.
    fn find(&mut self, control: &'static str) -> Option<Point<Pixels>> {
        self.cx.debug_bounds(control).map(|bounds| bounds.center())
    }

    fn click(&mut self, control: &'static str) {
        let at = self.find(control).unwrap_or_else(|| panic!("no {control}"));
        self.cx.simulate_click(at, Modifiers::none());
    }

    fn enter(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }
}

#[test]
fn a_menu_closes_when_its_items_change() {
    isolated("a_menu_closes_when_its_items_change", |home| {
        let mut ui = Ui::open(|cfg| cfg.native_backend = true);
        let lock = fs::File::create(home.join("ffxiv-native-launcher/.config.lock")).unwrap();
        for menu in ["accounts", "game-version"] {
            // The player opens the menu while the new sign-in setting is still being saved.
            lock.lock().unwrap();
            let integrated = !ui.change(|s, _| s.cfg.integrated_login);
            ui.change(|s, cx| s.set_cfg(move |cfg| cfg.integrated_login = integrated, cx));
            ui.click(menu);
            assert!(ui.change(|s, _| s.menu.is_some()));
            lock.unlock().unwrap();
            ui.until("the setting is saved", |s| !s.settings.writing());
            assert!(ui.change(|s, _| s.cfg.integrated_login == integrated && s.menu.is_none()));
        }
    });
}

#[test]
fn a_late_click_on_a_closed_wizard_is_ignored() {
    isolated("a_late_click_on_a_closed_wizard_is_ignored", |_| {
        let mut ui = Ui::open(|_| ());
        ui.resize(1280., 3000.);
        let steps: [(&[_], &[_]); 3] = [
            (&[], &["Steam", "Standalone Square Enix", "setup-dismiss"]),
            (&["Steam"], &["Full game", "Free trial"]),
            (
                &["Standalone Square Enix", "Full game", "setup-next"],
                &[
                    "setup-back",
                    "setup-engine-0",
                    "setup-engine-2",
                    "setup-rescan",
                    "setup-next",
                ],
            ),
        ];
        for (path, late) in steps {
            for control in late {
                ui.change(|s, cx| s.start_setup(None, cx));
                ui.until("the scan ends", |s| s.wizard.as_ref().unwrap().scanned());
                for control in path {
                    ui.click(control);
                    ui.until("the scan ends", |s| s.wizard.as_ref().unwrap().scanned());
                }
                let at = ui.find(control).unwrap_or_else(|| panic!("no {control}"));
                let (button, keys) = (MouseButton::Left, Modifiers::none());
                ui.cx.simulate_mouse_down(at, button, keys);
                // Without a notice, the window isn't drawn again. A busy one is late, too.
                ui.change(|s, _| s.wizard = None);
                ui.cx.simulate_mouse_up(at, button, keys);
                assert!(ui.change(|s, _| s.wizard.is_none()), "{control}");
            }
        }
    });
}

#[test]
fn pasted_passwords_and_codes_lose_stray_spaces() {
    isolated("pasted_passwords_and_codes_lose_stray_spaces", |_| {
        let mut ui = Ui::open(|_| ());
        for (digits, pasted, kept) in [
            (true, "123 456\n", "123456"),
            (true, "12345x", ""),
            (false, " pass word\r\n", " pass word"),
        ] {
            let input = ui.change(|s, cx| {
                let code = cx.new(|cx| sign_in::Input::new(true, digits, cx));
                s.sign_in = Some(SignIn {
                    attempt: Instant::now(),
                    prompt: Some(Prompt::Otp {
                        id: 1,
                        code: code.clone(),
                    }),
                    focus_prompt: true,
                    progress: None,
                    details: String::new(),
                });
                cx.notify();
                code
            });
            ui.cx
                .write_to_clipboard(ClipboardItem::new_string(pasted.into()));
            ui.enter("ctrl-v");
            let value = input.read_with(ui.cx.deref(), |input, _| input.value().to_owned());
            assert_eq!(value, kept, "{pasted:?}");
        }
    });
}

/// A stand-in for the companion. It follows the name of the test.
fn companion(home: &Path) -> impl FnOnce(&mut LauncherConfig) {
    let program = home.join("companion");
    let script = include_str!("../../../crates/aethergate-core/tests/companion.sh");
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    |cfg| {
        cfg.edition = Edition::Windows;
        cfg.native_backend = true;
        cfg.integrated_login = true;
        cfg.companion_command = program;
    }
}

#[test]
fn cancel_and_retry_externally() {
    isolated("cancel_and_retry_externally", |home| {
        let mut ui = Ui::open(companion(home));
        let prompted = |s: &Launcher| s.sign_in.as_ref().is_some_and(|s| s.prompt.is_some());
        let sign_in = |ui: &mut Ui| {
            ui.click("play");
            ui.until("the account is asked for", prompted);
            ui.cx.simulate_input("fixture-user");
            ui.enter("tab");
            ui.cx.simulate_input("fixture-password");
            ui.enter("enter");
        };

        ui.click("play");
        ui.until("the account is asked for", prompted);
        ui.enter("escape");
        ui.until("the sign-in ends", |s| s.sign_in.is_none());

        sign_in(&mut ui);
        // The password field had the focus and is gone. The keyboard still works.
        ui.enter("tab");
        assert!(ui.cx.update(|window, cx| window.focused(cx).is_some()));
        ui.until("the update can be cancelled", |s| {
            s.launch.can_cancel_update()
        });
        // Escape closes prompts. A long download must not end with them.
        ui.enter("escape");
        assert!(ui.change(|s, _| s.launch.can_cancel_update()));
        ui.click("cancel-sign-in");
        assert!(ui.change(|s, _| s.sign_in.is_some() && !s.launch.can_cancel()));
        ui.until("the update stops", |s| s.sign_in.is_none());
        assert!(ui.change(|s, _| !s.alert && !s.launch.can_fallback()));

        sign_in(&mut ui);
        ui.until("the sign-in fails", |s| s.sign_in.is_none());
        assert!(ui.change(|s, _| s.alert && s.launch.can_fallback()));
    });
}

#[test]
fn close_while_signing_out() {
    isolated("close_while_signing_out", |home| {
        let mut ui = Ui::open(companion(home));
        // The first companion can't remove an account, so the launcher has to remember to
        // ask for one, and to tell the player before the window closes.
        for removed in [false, true] {
            ui.change(|s, cx| s.request_sign_out(cx));
            ui.click("confirm-sign-out");
            assert!(ui.change(|s, _| s.sign_out == Some(SignOut::Working)));
            assert!(!ui.cx.simulate_close());
            ui.until("nothing is left to save", |s| !s.settings.writing());
            let settings = home.join("ffxiv-native-launcher/config.toml");
            let saved = fs::read_to_string(settings).unwrap();
            assert_eq!(saved.contains("ask_for_account = true"), !removed);
            assert!(ui.change(|s, _| s.alert != removed && s.settings.closing == removed));
        }
    });
}

#[test]
fn the_accent_follows_the_picture() {
    isolated("the_accent_follows_the_picture", |home| {
        let mut ui = Ui::open(|cfg| cfg.artwork = Some(Artwork::Kugane));
        let turns = |ui: &mut Ui, accent: u32| {
            let start = Instant::now();
            loop {
                // The test platform doesn't ask for the frames of a fade.
                ui.change(|_, cx| cx.notify());
                let shown = ui.cx.update(|_, cx| cx.global::<theme::Palette>().accent);
                if shown == accent {
                    return;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(10),
                    "{shown:06x} instead of {accent:06x}"
                );
                thread::sleep(Duration::from_millis(20));
            }
        };
        turns(&mut ui, 0xf0b46a);
        ui.click("slide-5");
        turns(&mut ui, 0xa473e8);
        ui.change(|s, cx| s.set_cfg(|cfg| cfg.theme = Theme::Light, cx));
        turns(&mut ui, 0x8847e1);

        // The player's own picture comes first.
        let path = home.join("art.png");
        let pixels = image::RgbImage::from_pixel(32, 24, image::Rgb([48, 155, 218]));
        pixels.save(&path).unwrap();
        let custom = aethergate_core::artwork::load_custom(&path).unwrap().accent;
        ui.change(|s, cx| s.set_cfg(|cfg| cfg.custom_artwork = Some(path), cx));
        turns(&mut ui, custom.light);
        ui.click("slide-7");
        turns(&mut ui, 0x9d5e10);
        ui.click("slide-0");
        turns(&mut ui, custom.light);
    });
}

#[test]
fn patch_notes_open_in_place() {
    isolated("patch_notes_open_in_place", |home| {
        const ID: &str = "0000000000000000000000000000000000000000";
        let saved = home.join(".cache/ffxiv-native-launcher/news");
        fs::create_dir_all(saved.join("notes")).unwrap();
        let link = format!("<a href='/lodestone/topics/detail/{ID}/'>Patch 7.5 Notes</a>");
        let list = format!("<li class='major_patch'>{link}</li>");
        fs::write(saved.join("patches.html"), list).unwrap();
        let notes = include_bytes!(
            "../../../crates/aethergate-core/tests/fixtures/lodestone/patch_notes.html"
        );
        let file = saved.join(format!("notes/{ID}.html"));

        let mut ui = Ui::open(|_| ());
        ui.resize(1280., 4000.);
        ui.until("the patches are listed", |s| {
            !s.promotions.patches.is_empty()
        });
        let url = ui.change(|s, _| s.promotions.patches[0].url.clone());
        ui.change(|s, cx| s.navigate(Page::Patches, cx));
        assert!(ui.find("patch-section-0").is_none());
        // They were never read before.
        ui.click("patch-0");
        ui.until("the notes fail", |s| s.notes.get(&url).unwrap().failed);
        assert!(ui.find("patch-site-0").is_some() && ui.find("retry-patch-0").is_none());
        ui.click("patch-0");
        assert!(!ui.change(|s, _| s.notes.get(&url).unwrap().open));

        fs::write(file, notes).unwrap();
        ui.click("patch-0");
        ui.until("the notes are there", |s| {
            s.notes.get(&url).unwrap().notes.is_some()
        });
        ui.until("the pictures fail", |s| {
            s.notes.get(&url).unwrap().missing().count() == 2
        });
        // The fourth section has a long table.
        ui.click("whole-table-30000");
        assert!(ui.change(|s, _| s.notes.get(&url).unwrap().shows_all(3, 0)));
        ui.click("patch-section-10000");
        let shown = |s: &Launcher| s.notes.get(&url).unwrap().sections().count();
        assert_eq!(ui.change(|s, _| shown(s)), 3);
        let below = ui.find("patch-section-30000").unwrap().y;
        ui.click("patch-section-0");
        assert!(ui.find("patch-section-30000").unwrap().y < below);

        // A headline about the patch opens it as well.
        ui.click("patch-0");
        ui.change(|s, cx| s.navigate(Page::Home, cx));
        ui.change(|s, cx| s.read(&url, cx));
        assert!(ui.change(|s, _| s.page == Page::Patches && shown(s) == 4));
    });
}

/// Patch notes with every kind of block for each of these texts.
fn notes(texts: &[&str]) -> lodestone::notes::Notes {
    use lodestone::notes::{Block, Notes, Section, Table, Text};
    let blocks = |text: &str| {
        let text = text.to_owned();
        let cells = |columns| vec![text.clone(); columns];
        vec![
            Block::Heading {
                text: text.clone(),
                needs: Some("Dawntrail"),
            },
            Block::Subheading(text.clone()),
            Block::Text(Text {
                text: text.clone(),
                level: 9,
                bullet: true,
                aside: false,
            }),
            Block::Link {
                label: text.clone(),
                url: String::new(),
            },
            Block::Picture(String::new()),
            Block::Table(Table {
                head: cells(3),
                rows: vec![cells(3); 30],
                widths: vec![1., 50., 100.],
            }),
        ]
    };
    let section = |text: &&str| Section {
        title: (*text).into(),
        group: Some((*text).into()),
        blocks: blocks(text),
    };
    Notes {
        intro: blocks(texts[1]),
        sections: texts.iter().map(section).collect(),
    }
}

/// Tiling desktops can force any size, and the Lodestone can send any text.
#[test]
fn every_page_at_every_size() {
    isolated("every_page_at_every_size", |_| {
        let long = "word ".repeat(80);
        let titles = [
            "",
            "日本語のとても長い題名 😀👩‍👩‍👧‍👦",
            "\u{202e}rtl\u{301}\n\ttabs",
            &long,
        ];
        for (interface_size, filled) in [(70, false), (100, true)] {
            let mut ui = Ui::open(|cfg| {
                cfg.interface_size = interface_size;
                cfg.pinned_world = Some("Missing World".into());
            });
            if filled {
                ui.change(|s, _| {
                    let url = "https://na.finalfantasyxiv.com/lodestone/";
                    let art = |height| artwork::render_image(image::RgbaImage::new(720, height));
                    let features = titles.iter().zip([1, 90, 180, 360]);
                    s.promotions.features = features
                        .map(|(title, height)| lodestone::Feature {
                            category: "EVENT",
                            title: (*title).into(),
                            url: url.into(),
                            art: Some(art(height)),
                            full_bleed: height > 90,
                        })
                        .collect();
                    s.events = artwork::events(&s.promotions.features);
                    let stories = titles.iter().map(|title| bulletin::Story {
                        title: (*title).into(),
                        url: url.into(),
                        date: "not a date".into(),
                        category: "Topics".into(),
                    });
                    s.feed.finish(Ok((stories.collect(), false)), false);
                    s.promotions.patches = vec![lodestone::PublishedPatch {
                        title: titles[1].into(),
                        url: url.into(),
                    }];
                    s.notes.open(url);
                    s.notes.finish(url, Ok((notes(&titles), true)));
                });
            }
            use HomeLayout::*;
            for draft in [Current, PlayFirst, NewsDesk, CompactConsole]
                .map(Some)
                .into_iter()
                .chain([None])
            {
                for page in [
                    Page::Home,
                    Page::News,
                    Page::Patches,
                    Page::Manage,
                    Page::GameSettings,
                    Page::Worlds,
                    Page::Character,
                    Page::Settings,
                ] {
                    ui.change(|s, cx| {
                        s.layout_draft = draft;
                        s.navigate(page, cx);
                    });
                    for (width, height) in [
                        (1., 1.),
                        (60., 900.),
                        (900., 40.),
                        (760., 470.),
                        (1243., 1340.),
                        (3840., 2160.),
                    ] {
                        ui.resize(width, height);
                    }
                }
            }
        }
    });
}
