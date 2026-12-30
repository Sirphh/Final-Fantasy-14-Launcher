use super::*;
use crate::artwork::Bundled;
use ffxiv_native_launcher::core::Theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Menu {
    Account,
    Game,
}

pub(crate) struct OpenMenu {
    kind: Menu,
    trigger: FocusHandle,
    items: Vec<FocusHandle>,
}

/// Where a selector's menu opens, measured from the far edge of its button.
struct Drop {
    offset: f32,
    scale: f32,
    above: bool,
}

/// Look of a selector that sits directly on Home's artwork.
pub(super) struct Bare {
    pub scale: f32,
    pub height: f32,
    pub color: u32,
    pub plate: Option<Rgba>,
    /// Open the menu upward, for a selector near the foot of the window.
    pub above: bool,
}

/// Tab metrics. Home has its own, the other pages follow the window width.
struct Tabs {
    height: f32,
    inset: f32,
    gap: f32,
    size: f32,
    /// Moves the label down from the middle.
    lower: f32,
    underline: f32,
    underline_color: u32,
    /// Distance from the tab's edges to the underline.
    underline_inset: f32,
    weights: [FontWeight; 2],
}

impl OpenMenu {
    pub(super) fn step(&self, backwards: bool, window: &mut Window) {
        let len = self.items.len();
        let current = self
            .items
            .iter()
            .position(|item| item.is_focused(window))
            .unwrap_or(0);
        let step = if backwards { len - 1 } else { 1 };
        window.focus(&self.items[(current + step) % len]);
    }
}

impl Menu {
    fn options(self, integrated: bool) -> &'static [(&'static str, Edition, Option<bool>)] {
        use Edition::*;
        match self {
            Self::Account => &[
                ("Steam", Steam, None),
                ("Square Enix Windows", Windows, None),
            ],
            Self::Game if integrated => &[
                ("Steam · Full Game", Steam, Some(false)),
                ("Steam · Free Trial", Steam, Some(true)),
                ("Windows · Full Game", Windows, Some(false)),
                ("Windows · Free Trial", Windows, Some(true)),
            ],
            Self::Game => &[
                ("Steam · Full Game", Steam, Some(false)),
                ("Steam · Free Trial", Steam, Some(true)),
                ("Windows Edition", Windows, None),
            ],
        }
    }
}

pub(super) fn draggable() -> Div {
    div()
        .on_mouse_down(MouseButton::Left, |e, window, _| {
            if e.click_count == 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |e, window, _| {
            window.show_window_menu(e.position)
        })
}

pub(super) fn resize_handles() -> impl Iterator<Item = Div> {
    use ResizeEdge::*;
    use gpui::px; // The grips keep their size when the interface shrinks.
    let edge = || div().absolute().occlude();
    let corner = || edge().size(px(10.));
    [
        (Top, edge().top_0().w_full().h(px(5.))),
        (Bottom, edge().bottom_0().w_full().h(px(5.))),
        (Left, edge().left_0().h_full().w(px(5.))),
        (Right, edge().right_0().h_full().w(px(5.))),
        (TopLeft, corner().top_0().left_0()),
        (TopRight, corner().top_0().right_0()),
        (BottomLeft, corner().bottom_0().left_0()),
        (BottomRight, corner().bottom_0().right_0()),
    ]
    .into_iter()
    .map(|(side, handle)| {
        handle
            .cursor(match side {
                Left | Right => CursorStyle::ResizeLeftRight,
                Top | Bottom => CursorStyle::ResizeUpDown,
                TopLeft | BottomRight => CursorStyle::ResizeUpLeftDownRight,
                TopRight | BottomLeft => CursorStyle::ResizeUpRightDownLeft,
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.start_window_resize(side);
            })
    })
}

pub(super) fn icon(path: &str, size: f32, color: u32) -> impl IntoElement {
    // GPUI fades partly covered pixels, so strokes under about 1.4 pixels can all
    // but vanish. A smaller interface keeps them that wide.
    let zoom = zoom::zoom();
    let edge = (64. * zoom).round();
    let stroke = (1.4 * 24. / (size * zoom)).clamp(1.9, 1.9 / zoom);
    let svg = format!(
        r##"<svg width="{edge}" height="{edge}" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg"><path d="{path}" stroke="#{color:06x}" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"##
    );
    img(Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        svg.into_bytes(),
    )))
    .size(px(size))
    .flex_none()
}

impl Launcher {
    pub(super) fn window_controls(&self, color: u32, p: &Palette) -> Div {
        self.window_buttons(34., 18., "M4 12h16", color, p)
    }

    fn window_buttons(
        &self,
        cell: f32,
        glyph: f32,
        minimize: &'static str,
        color: u32,
        p: &Palette,
    ) -> Div {
        div().flex().items_center().children(
            [
                ("Minimize", minimize),
                ("Maximize or restore", "M5 5h14v14H5z"),
                ("Close", "M5 5l14 14M19 5L5 19"),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (name, path))| {
                p.control(name)
                    .size(px(cell))
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(move |s| {
                        s.bg(if i == 2 {
                            rgb(0xb23643)
                        } else {
                            translucent(color, 0.14)
                        })
                    })
                    .child(icon(path, glyph, color))
                    .tooltip(character::hint(self.cfg.theme, name, vec![]))
                    .on_click(move |_, w, _| match i {
                        0 => w.minimize_window(),
                        1 => w.zoom_window(),
                        _ => w.remove_window(),
                    })
            }),
        )
    }

    pub(super) fn dismiss_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.take() {
            window.focus(&menu.trigger);
            cx.notify();
        }
    }

    fn game_label(&self) -> &'static str {
        match self.cfg.edition {
            Edition::Steam if self.cfg.steam_trial => "Steam · Free Trial",
            Edition::Steam => "Steam · Full Game",
            Edition::Windows if !self.cfg.uses_integrated_sign_in() => "Windows Edition",
            Edition::Windows if self.cfg.windows_trial => "Windows · Free Trial",
            Edition::Windows => "Windows · Full Game",
        }
    }

    fn selector_label(&self, menu: Menu) -> &'static str {
        match (menu, self.cfg.edition) {
            (Menu::Account, Edition::Steam) => "Steam Account",
            (Menu::Account, Edition::Windows) => "Square Enix Account",
            (Menu::Game, _) => self.game_label(),
        }
    }

    fn selector_locked(&self) -> bool {
        self.busy || self.sign_in.is_some() || self.session.blocks_play()
    }

    pub(super) fn selector(
        &self,
        menu: Menu,
        scale: f32,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let account = menu == Menu::Account;
        let color = if account { 0xf5f7ff } else { p.ink };
        let label = self.selector_label(menu);
        let trigger = p
            .control(if account { "accounts" } else { "game-version" })
            .h(px(38. * scale))
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .when(!account, |b| {
                b.bg(rgb(p.raised)).border_color(translucent(p.muted, 0.34))
            })
            .when(account, |b| {
                b.child(icon(
                    "M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M4 21v-2a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v2z",
                    18.,
                    color,
                ))
            })
            .child(text(label, scale * if account { 14. } else { 15. }, color).whitespace_nowrap())
            .when(!self.selector_locked(), |b| {
                // An automatic margin cancels the gaps, so only push the caret
                // to the end where the button is wider than its label.
                let caret = div().when(!account, |caret| caret.ml_auto());
                b.child(caret.child(icon("M5 9l7 7 7-7", 16., color)))
                    .hover(|s| s.bg(translucent(color, 0.11)))
            });
        let drop = Drop {
            offset: 38. * scale + 4.,
            scale,
            above: false,
        };
        self.with_menu(menu, trigger, drop, p, cx)
    }

    /// A selector on Home's artwork: a centered label and a small caret.
    pub(super) fn bare_selector(
        &self,
        menu: Menu,
        look: Bare,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let Bare {
            scale: s,
            height,
            color,
            plate,
            above,
        } = look;
        let trigger = p
            .control(if menu == Menu::Account {
                "accounts"
            } else {
                "game-version"
            })
            .h(px(height))
            .pl(px(15. * s))
            .pr(px(11. * s))
            .rounded(px(8. * s))
            .flex()
            .items_center()
            .justify_center()
            .when_some(plate, |b, plate| b.bg(plate))
            .child(text(self.selector_label(menu), 14. * s, color).whitespace_nowrap())
            .when(!self.selector_locked(), |b| {
                b.child(icon("M9 11.5h6l-3 4.5zM12 13v0", 12. * s, color))
                    .hover(|b| {
                        b.bg(match plate {
                            Some(_) => rgb(p.raised),
                            None => translucent(color, 0.11),
                        })
                    })
            });
        let drop = Drop {
            offset: height + 4.,
            scale: s,
            above,
        };
        self.with_menu(menu, trigger, drop, p, cx)
    }

    /// Add a selector's menu to the button that opens it.
    fn with_menu(
        &self,
        menu: Menu,
        trigger: Stateful<Div>,
        drop: Drop,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let account = menu == Menu::Account;
        let options = menu.options(self.cfg.uses_integrated_sign_in());
        let popup = self.menu.as_ref().filter(|m| m.kind == menu);
        let open = popup.is_some();
        let steam = self.cfg.edition == Edition::Steam;
        let locked = self.selector_locked();
        let trigger = trigger
            .when(!locked, |b| {
                b.when(open, |s| s.border_color(rgb(p.accent)))
                    .on_click(cx.listener(move |s, _, window, cx| {
                        if open {
                            s.dismiss_menu(window, cx);
                            return;
                        }
                        let trigger = window.focused(cx).unwrap_or_else(|| s.root_focus.clone());
                        // The account menu also contains the Mog Station link.
                        let items: Vec<_> = (0..options.len() + usize::from(account))
                            .map(|_| cx.focus_handle().tab_index(0))
                            .collect();
                        window.focus(&items[0]);
                        s.menu = Some(OpenMenu {
                            kind: menu,
                            trigger,
                            items,
                        });
                        cx.notify();
                    }))
            })
            .when(locked, |b| b.tab_stop(false).cursor_default());
        div()
            .relative()
            .child(trigger)
            .when_some(popup.filter(|_| !locked), |body, popup| {
                // Include the trigger in the outside-click boundary, so a
                // second click closes the menu instead of reopening it.
                let bounds = div()
                    .absolute()
                    .right_0()
                    .when(drop.above, |s| s.bottom_0().pb(px(drop.offset)))
                    .when(!drop.above, |s| s.top_0().pt(px(drop.offset)))
                    .w(px(228. * drop.scale))
                    .when(!account, |s| s.w_full())
                    .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                        s.menu = None;
                        cx.notify();
                    }));
                let mut list = p.card().p_1().gap_1().shadow_lg().occlude();
                for (i, &(title, edition, trial)) in options.iter().enumerate() {
                    let selected = edition == self.cfg.edition
                        && trial.is_none_or(|t| {
                            t == if steam {
                                self.cfg.steam_trial
                            } else {
                                self.cfg.windows_trial
                            }
                        });
                    list = list.child(
                        p.control(("selector-item", i))
                            .track_focus(&popup.items[i])
                            .px_2()
                            .py_2()
                            .flex()
                            .items_center()
                            .when(selected, |b| b.bg(rgb(p.selected)))
                            .hover(|s| s.bg(rgb(p.hover)))
                            .child(text(title, 13., p.ink))
                            .when(selected, |b| b.child(text("✓", 13., p.link).ml_auto()))
                            .on_click(cx.listener(move |s, _, window, cx| {
                                s.dismiss_menu(window, cx);
                                if !selected {
                                    s.set_cfg(
                                        |c| {
                                            c.edition = edition;
                                            if let Some(trial) = trial {
                                                match edition {
                                                    Edition::Steam => c.steam_trial = trial,
                                                    Edition::Windows => c.windows_trial = trial,
                                                }
                                            }
                                        },
                                        cx,
                                    );
                                }
                                cx.notify();
                            })),
                    );
                }
                if account {
                    list = list.child(p.line()).child(
                        p.link(
                            "account-service",
                            "Mog Station  ↗",
                            "https://www.mogstation.com/",
                        )
                        .track_focus(&popup.items[options.len()])
                        .on_click(cx.listener(|s, _, w, cx| s.dismiss_menu(w, cx))),
                    );
                }
                body.child(deferred(bounds.child(list)))
            })
    }

    fn tabs(&self, style: Tabs, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut tabs = div().flex().items_center().gap(px(style.gap));
        for (name, page) in [
            ("Home", Page::Home),
            ("News", Page::News),
            ("Patch Notes", Page::Patches),
            ("Worlds", Page::Worlds),
            ("Character", Page::Character),
            ("Settings", Page::Settings),
        ] {
            let selected = self.page == page
                || (page == Page::Settings
                    && matches!(self.page, Page::Manage | Page::GameSettings));
            let disabled = self.sign_in.is_some() && page == Page::Character;
            tabs = tabs.child(
                p.control(("nav", page as usize))
                    .relative()
                    .flex()
                    .items_center()
                    .px(px(style.inset))
                    .pt(px(2. * style.lower))
                    .h(px(style.height))
                    .whitespace_nowrap()
                    .text_size(px(style.size))
                    .font_weight(style.weights[0])
                    .text_color(rgb(if selected { 0xffffff } else { 0xd3d6e3 }))
                    // The regular label sets the width, so the bold one doesn't
                    // move the other tabs.
                    .child(div().when(selected, |label| label.invisible()).child(name))
                    .when(selected, |b| {
                        b.child(
                            div()
                                .absolute()
                                .inset_0()
                                .pt(px(2. * style.lower))
                                .flex()
                                .items_center()
                                .justify_center()
                                .font_weight(style.weights[1])
                                .child(name),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom(px(style.underline_inset))
                                .left(px(style.underline_inset))
                                .right(px(style.underline_inset))
                                .rounded_t(px(2.))
                                .h(px(style.underline))
                                .bg(rgb(style.underline_color)),
                        )
                    })
                    .when(disabled, |b| {
                        b.cursor_default().tab_stop(false).opacity(0.5)
                    })
                    .when(!disabled, |b| {
                        b.hover(|s| s.bg(rgba(0xffffff16)).text_color(gpui::white()))
                            .on_click(cx.listener(move |s, event, window, cx| {
                                if matches!(event, ClickEvent::Mouse(_)) {
                                    window.focus(&s.root_focus);
                                }
                                s.navigate(page, cx);
                            }))
                    }),
            );
        }
        tabs
    }

    pub(super) fn masthead(
        &self,
        width: f32,
        height: f32,
        client: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let small = width < 1050.;
        let nav_height = (height * 0.33).clamp(35., 56.);
        let logo_height = ((height - nav_height) * 0.78).min(width * 0.069);
        let pad = (width * 0.036).clamp(18., 68.);
        let tabs = self
            .tabs(
                Tabs {
                    height: nav_height,
                    inset: (width * 0.014).clamp(9., 27.),
                    gap: if small { 4. } else { 10. },
                    size: (width * 0.013).clamp(14., 21.),
                    lower: 0.,
                    underline: 2.5,
                    underline_color: match self.cfg.theme {
                        Theme::Dark | Theme::Light => 0x67caff,
                        _ => p.primary_top,
                    },
                    underline_inset: 0.,
                    weights: [FontWeight::MEDIUM, FontWeight::SEMIBOLD],
                },
                p,
                cx,
            )
            .pl(px(pad));
        let control_scale = (nav_height / 51.).clamp(1., 1.2);
        // On compact pages the account and window controls sit over the
        // draggable artwork. Keep pointer presses out of the drag handler.
        let controls = div()
            .occlude()
            .flex()
            .items_center()
            .gap_1()
            .pr_2()
            .py(px(2.))
            .bg(rgba(0x090e1bdc))
            .rounded_l(px(8.))
            .child(self.selector(Menu::Account, control_scale, p, cx))
            .when(client, |bar| {
                bar.child(div().h(px(20.)).w(px(1.)).bg(rgba(0xffffff29)))
                    .child(self.window_controls(0xe5e9f3, p))
            });
        let bottom = !small && nav_height >= 44.;
        let picture = width / zoom::zoom() * 0.5625;
        div()
            .relative()
            .flex_none()
            .h(px(height))
            .bg(rgb(0x0d1320))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .child(
                        img(self.artwork.header.clone())
                            .absolute()
                            .w_full()
                            .h(px(picture))
                            .top(px((height - picture) * 0.165)),
                    )
                    .child(div().absolute().inset_0().bg(linear_gradient(
                        90.,
                        linear_color_stop(rgba(0x060b15fa), 0.22),
                        linear_color_stop(rgba(0x0b101c03), 0.72),
                    )))
                    .child(div().absolute().inset_0().bg(linear_gradient(
                        0.,
                        linear_color_stop(rgba(0x080c19cf), 0.),
                        linear_color_stop(rgba(0x0b112000), 0.62),
                    ))),
            )
            .child(
                draggable()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom(px(nav_height))
                    .pl(px(pad))
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        img(self.game_logo.clone())
                            .w(px(logo_height * 3.2))
                            .h(px(logo_height))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(
                        div()
                            .h(px(logo_height * 0.56))
                            .w(px(1.))
                            .bg(rgba(0xffffff55)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(img(self.emblem.clone()).size(px((logo_height * 0.44).max(21.))))
                            .child(serif(
                                "Aethergate",
                                (logo_height * 0.33).clamp(17., 27.),
                                0xf1f3fa,
                            )),
                    ),
            )
            .child(div().absolute().bottom_0().left_0().child(tabs))
            .child(
                div()
                    .absolute()
                    .right_0()
                    .when(bottom, |s| s.bottom(px(5.)))
                    .when(!bottom, |s| {
                        s.top(px(((height - nav_height - 42.) / 2.).max(2.)))
                    })
                    .child(controls),
            )
    }

    /// Home's header sits on the artwork: the wordmarks over the tabs, with the
    /// account menu and window buttons in the corner. `s` scales the mockup's sizes.
    pub(super) fn home_header(
        &self,
        width: f32,
        s: f32,
        client: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        // The wordmarks give way to the account menu in the narrowest windows.
        let brand = s * if width < 820. { 0.76 } else { 1. };
        let x = |mock: f32| px(32. * s + (mock - 32.) * brand);
        let y = |mock: f32| px(49. * s + (mock - 49.) * brand);
        let tabs = self.tabs(
            Tabs {
                height: 48. * s,
                // Controls carry a border of 1.
                inset: 22. * s - 1.,
                gap: 0.,
                size: 17. * s,
                lower: s,
                underline: 3. * s,
                underline_color: if p.is_light() { 0x75c7ff } else { p.accent },
                underline_inset: -1.,
                weights: [FontWeight::NORMAL, FontWeight::BOLD],
            },
            p,
            cx,
        );
        div()
            .relative()
            .flex_none()
            .h(px(144. * s))
            .child(
                draggable()
                    .absolute()
                    .inset_0()
                    .child(
                        Bundled::GameLogo
                            .image(232. * brand, 72.5 * brand)
                            .absolute()
                            .left(x(32.))
                            .top(y(16.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(x(286.))
                            .top(y(28.))
                            .w(px(1.))
                            .h(px(44. * brand))
                            .bg(rgba(0xffffff38)),
                    )
                    .child(
                        Bundled::Crystal
                            .image(27. * brand, 27. * brand)
                            .absolute()
                            .left(x(311.5))
                            .top(y(35.5)),
                    )
                    .child(
                        self.home_serif("Aethergate", 23. * brand, 0xf3f5fb)
                            .absolute()
                            .left(x(351.))
                            .top(y(34.))
                            .line_height(px(32. * brand))
                            .whitespace_nowrap(),
                    ),
            )
            // Keep pointer presses on the controls out of the drag handler.
            .child(
                div()
                    .absolute()
                    .left(px(32. * s))
                    .bottom_0()
                    .occlude()
                    .child(tabs),
            )
            .child(
                div()
                    .absolute()
                    .top(px(16. * s))
                    .right(px(16. * s))
                    .occlude()
                    .flex()
                    .items_center()
                    .rounded(px(8. * s))
                    .bg(translucent(p.scene(), 0.78))
                    .child(self.bare_selector(
                        Menu::Account,
                        Bare {
                            scale: s,
                            height: 44. * s,
                            color: 0xffffff,
                            plate: None,
                            above: false,
                        },
                        p,
                        cx,
                    ))
                    .when(client, |bar| {
                        bar.child(self.window_buttons(
                            44. * s,
                            23. * s,
                            "M6.5 11.5h11",
                            0xf3f5fb,
                            p,
                        ))
                    }),
            )
    }
}
