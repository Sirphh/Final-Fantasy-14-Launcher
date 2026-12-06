use super::*;

const PAPER: u32 = 0xf3f2ef;
const WHITE: u32 = 0xfdfdfb;
const INK: u32 = 0x27323a;
const MUTED: u32 = 0x56636a;
const RULE: u32 = 0xd6d7d1;
const GOLD: u32 = 0x937744;
const GREEN: u32 = 0x257449;
const LINK: u32 = 0x315f75;
const NEWS: &str = "https://na.finalfantasyxiv.com/lodestone/news/";
const GUIDE: &str = "https://na.finalfantasyxiv.com/game_manual/";
const PATCHES: &str = "https://na.finalfantasyxiv.com/lodestone/special/patchnote_log/";
const WORLDS: &str = "https://na.finalfantasyxiv.com/lodestone/worldstatus/";
const DOWNLOAD: &str = "https://na.finalfantasyxiv.com/windows/download/";
const XL_GUIDE: &str = "https://goatcorp.github.io/faq/steamdeck.html";

fn text(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(s.into())
}
fn serif(s: &'static str, size: f32, color: u32) -> Div {
    text(s, size, color).font_family("Liberation Serif")
}
fn line() -> Div {
    div().h(px(1.)).w_full().flex_none().bg(rgb(RULE))
}
fn cap(s: &'static str) -> Div {
    text(s, 11., MUTED).font_weight(FontWeight::SEMIBOLD)
}
fn control(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .cursor_pointer()
        .rounded_sm()
        .focus(|s| s.border_2().border_color(rgb(0x397fa5)))
}
fn button(id: &'static str, s: &'static str) -> Stateful<Div> {
    control(id)
        .flex()
        .items_center()
        .justify_center()
        .px_3()
        .py_1()
        .min_h(px(31.))
        .bg(rgb(WHITE))
        .border_1()
        .border_color(rgb(RULE))
        .hover(|s| s.bg(rgb(0xe7eae7)))
        .child(text(s, 13., INK))
}
fn link(id: impl Into<ElementId>, s: &'static str, url: &'static str) -> Stateful<Div> {
    control(id)
        .px_1()
        .py_1()
        .text_size(px(13.))
        .text_color(rgb(LINK))
        .hover(|s| s.underline())
        .child(s)
        .on_click(move |_, _, cx| cx.open_url(url))
}
fn pair(s: &'static str, selected: bool) -> Stateful<Div> {
    control(s)
        .flex_1()
        .flex()
        .justify_center()
        .items_center()
        .min_h(px(35.))
        .border_1()
        .border_color(rgb(if selected { 0x668391 } else { RULE }))
        .bg(rgb(if selected { 0xe1eaea } else { WHITE }))
        .text_size(px(13.))
        .text_color(rgb(if selected { 0x254758 } else { MUTED }))
        .hover(|s| s.bg(rgb(0xd9e5e6)))
        .child(s)
}
fn heading(s: &'static str, sub: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(serif(s, 22., INK))
        .child(text(sub, 13., MUTED))
}

impl Launcher {
    fn header(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let mut bar = div()
            .flex()
            .items_center()
            .flex_none()
            .h(px(56.))
            .px_5()
            .gap_2()
            .bg(rgb(WHITE))
            .border_b_1()
            .border_color(rgb(RULE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .mr_3()
                    .gap_1()
                    .child(img(self.emblem.clone()).size(px(37.)))
                    .child(serif(
                        "FINAL FANTASY XIV",
                        if compact { 18. } else { 22. },
                        INK,
                    )),
            )
            .child(
                control("home")
                    .h_full()
                    .flex()
                    .items_center()
                    .px_3()
                    .border_b_2()
                    .border_color(rgb(if self.page == Page::Home { GOLD } else { WHITE }))
                    .child(text("Home", 14., INK))
                    .on_click(cx.listener(|s, _, _, cx| s.navigate(Page::Home, cx))),
            );
        for (label, url) in [
            (
                "Community",
                "https://na.finalfantasyxiv.com/lodestone/community/",
            ),
            ("Patch Notes", PATCHES),
            ("Play Guide", GUIDE),
            (
                "Online Store",
                "https://store.finalfantasyxiv.com/ffxivstore/en-us/",
            ),
        ] {
            if compact && matches!(label, "Community" | "Online Store") {
                continue;
            }
            bar = bar.child(link(label, label, url));
        }
        bar.child(div().flex_1()).child(
            control("config")
                .px_2()
                .py_1()
                .child(text(
                    "⚙  Config",
                    14.,
                    if self.page == Page::Settings {
                        LINK
                    } else {
                        INK
                    },
                ))
                .hover(|s| s.bg(rgb(PAPER)))
                .on_click(cx.listener(|s, _, _, cx| s.navigate(Page::Settings, cx))),
        )
    }
    fn banner(&self, compact: bool) -> Stateful<Div> {
        control("realm-guide")
            .relative()
            .overflow_hidden()
            .flex_none()
            .h(px(if compact { 186. } else { 220. }))
            .bg(rgb(0x26495e))
            .child(
                img(self.hero.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .pl_6()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .items_start()
                    .gap_1()
                    .child(
                        text("P L A Y   G U I D E", 11., 0xe9d7a9)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(serif(
                        "The Realm",
                        if compact { 39. } else { 48. },
                        0xfff9e8,
                    ))
                    .child(text("An adventurer’s guide to Eorzea", 14., 0xe1e9e4))
                    .child(
                        div()
                            .mt_3()
                            .border_b_1()
                            .border_color(rgb(0xc2d5ca))
                            .child(text("Open game manual  ↗", 12., 0xf8f8eb)),
                    ),
            )
            .on_click(|_, _, cx| cx.open_url(GUIDE))
    }
    fn news(&self, cx: &mut Context<Self>) -> Div {
        let mut body = div()
            .flex()
            .flex_col()
            .bg(rgb(WHITE))
            .border_1()
            .border_color(rgb(RULE))
            .px_4()
            .py_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .h(px(41.))
                    .child(serif("News & Topics", 22., INK))
                    .child(link("all-news", "The Lodestone  ↗", NEWS)),
            )
            .child(line());
        if self.offline || self.stories.is_empty() {
            let notice = if self.offline {
                "Offline mode · news updates are paused."
            } else if self.loading {
                "Loading the latest Lodestone headlines…"
            } else {
                "Live news is unavailable. You can still launch the game."
            };
            body = body.child(text(notice, 13., MUTED).my_3());
            for (label, url) in [
                ("Official notices  ↗", NEWS),
                ("Patch archives  ↗", PATCHES),
                ("World status  ↗", WORLDS),
            ] {
                body = body.child(link(label, label, url));
            }
        } else {
            for (i, item) in self.stories.iter().take(5).enumerate() {
                let url = item.url.clone();
                body = body.child(
                    control(("headline", i))
                        .min_h(px(34.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .border_b_1()
                        .border_color(rgb(0xe9e9e4))
                        .hover(|s| s.bg(rgb(PAPER)))
                        .child(text(item.date.clone(), 11., MUTED).w(px(72.)).flex_none())
                        .child(
                            text(item.category.clone(), 11., 0x6d5838)
                                .font_weight(FontWeight::SEMIBOLD)
                                .max_w(px(86.))
                                .truncate(),
                        )
                        .child(text(item.title.clone(), 13., INK).flex_1().truncate())
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                );
            }
        }
        if self.feed_error.is_some() && !self.offline && !self.loading {
            body = body.child(
                button("retry", "Retry news")
                    .mt_2()
                    .on_click(cx.listener(|s, _, _, cx| s.refresh(cx))),
            );
        }
        body
    }
    fn panel(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let steam = self.cfg.edition == Edition::Steam;
        let native = self.cfg.native_backend;
        let route = match (steam, native) {
            (true, true) => "Steam · XLCore [XLM] setup required",
            (true, false) if self.cfg.steam_trial => "Steam · Free Trial",
            (true, false) => "Steam · Full Game",
            (false, true) => "Windows · XIVLauncher.Core",
            (false, false) => "Square Enix · Wine",
        };
        let mut panel = div()
            .w(px(if compact { 262. } else { 306. }))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .py_3()
            .px_4()
            .border_1()
            .border_color(rgb(RULE))
            .bg(rgba(0xfdfdfbf4))
            .child(img(self.emblem.clone()).size(px(if compact { 42. } else { 54. })))
            .child(serif(
                "FINAL FANTASY XIV",
                if compact { 21. } else { 26. },
                INK,
            ))
            .child(text("—   O N L I N E   —", 10., GOLD))
            .child(line());
        let mut form = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .pt_2()
            .child(cap("SERVICE ACCOUNT EDITION"))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(pair("Steam", steam).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| c.edition = Edition::Steam, cx)),
                    ))
                    .child(pair("Windows", !steam).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| c.edition = Edition::Windows, cx)),
                    )),
            )
            .child(text(
                match (steam, native) {
                    (true, true) => {
                        "Choose XLCore [XLM] in the game’s Steam compatibility settings first."
                    }
                    (true, false) => {
                        "Uses the linked Steam account and your compatibility tool for FFXIV."
                    }
                    (false, true) => {
                        "Uses your separate XIVLauncher.Core installation and its saved game path."
                    }
                    (false, false) => "Uses your Square Enix Windows installation through Wine.",
                },
                13.,
                MUTED,
            ));
        form = form.child(
            div()
                .mt_1()
                .flex()
                .items_center()
                .gap_2()
                .child(div().size(px(5.)).rounded_full().bg(rgb(GOLD)))
                .child(text(route, 12., MUTED)),
        );
        let mut play = control("play")
            .h(px(46.))
            .flex()
            .justify_center()
            .items_center()
            .bg(rgb(if self.busy { 0x627469 } else { GREEN }))
            .border_1()
            .border_color(rgb(0x215d40))
            .text_color(rgb(0xffffff))
            .text_size(px(18.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(if self.busy {
                "Launcher active"
            } else {
                "▶   Play"
            });
        if !self.busy {
            play = play
                .hover(|s| s.bg(rgb(0x1d603c)))
                .on_click(cx.listener(|s, _, _, cx| s.launch(play_mode(&s.cfg), cx)));
        }
        form = form
            .child(play)
            .child(text(
                if native {
                    "Sign-in and patching take place in XIVLauncher.Core."
                } else {
                    "Sign in securely in the official launcher."
                },
                12.,
                MUTED,
            ))
            .child(line())
            .child(
                control("installation")
                    .flex()
                    .justify_between()
                    .py_1()
                    .child(text("Installation & launcher settings", 13., LINK))
                    .child(text("›", 16., LINK))
                    .on_click(cx.listener(|s, _, _, cx| s.navigate(Page::Settings, cx))),
            );
        panel = panel.child(form);
        panel.child(
            div()
                .mt_1()
                .w_full()
                .flex()
                .justify_between()
                .border_t_1()
                .pt_2()
                .border_color(rgb(RULE))
                .child(link("mog", "Mog Station  ↗", "https://www.mogstation.com/"))
                .child(link(
                    "support",
                    "Support  ↗",
                    "https://support.na.square-enix.com/",
                )),
        )
    }
    fn home(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .gap_3()
            .items_start()
            .px_4()
            .pt_4()
            .pb_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.banner(compact))
                    .child(self.news(cx)),
            )
            .child(self.panel(compact, cx))
    }
    fn field_row(
        &self,
        field: Field,
        label: &'static str,
        auto: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        let path = field.path(&self.cfg);
        let val = path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| auto.to_owned());
        let mut row = div()
            .flex()
            .items_center()
            .gap_2()
            .pt_2()
            .pb_2()
            .border_b_1()
            .border_color(rgb(RULE))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .child(text(label, 14., INK))
                    .child(text(val, 12., MUTED).truncate()),
            );
        if path.is_some() {
            row = row.child(
                control((label, 1usize))
                    .px_2()
                    .py_1()
                    .child(text("Reset", 12., LINK))
                    .on_click(
                        cx.listener(move |s, _, _, cx| s.set_cfg(|c| field.set(c, None), cx)),
                    ),
            );
        }
        row.child(
            button(label, "Browse…").on_click(cx.listener(move |s, _, _, cx| s.pick(field, cx))),
        )
    }
    fn settings(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let engine = self.cfg.native_backend;
        let cards = div().flex().gap_3();
        let cards = if compact {
            cards.flex_col()
        } else {
            cards.items_start()
        };
        let card = || {
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .border_1()
                .border_color(rgb(RULE))
                .bg(rgb(WHITE))
        };
        let left=card().child(heading("Play options","Choose who handles account verification and updates."))
          .child(cap("LAUNCHER ENGINE")).child(div().flex().gap_1().child(pair("Official",!engine).on_click(cx.listener(|s,_,_,cx|s.set_cfg(|c|c.native_backend=false,cx)))).child(pair("XIVLauncher.Core",engine).on_click(cx.listener(|s,_,_,cx|s.set_cfg(|c|c.native_backend=true,cx)))))
          .child(text("To skip the Windows launcher UI, set up XIVLauncher.Core separately. For Steam accounts, install XLM and select XLCore [XLM] in Steam.",13.,MUTED))
          .child(link("xl-help","XIVLauncher setup guide  ↗",XL_GUIDE)).child(line()).child(cap("STEAM LIBRARY ENTRY"))
          .child(div().flex().gap_1().child(pair("Full Game",!self.cfg.steam_trial).on_click(cx.listener(|s,_,_,cx|s.set_cfg(|c|c.steam_trial=false,cx)))).child(pair("Free Trial",self.cfg.steam_trial).on_click(cx.listener(|s,_,_,cx|s.set_cfg(|c|c.steam_trial=true,cx)))))
          .child(text("Select the entry you own in Steam. This setting does not convert your service account.",13.,MUTED));
        let right =
            card()
                .child(heading(
                    "Square Enix Windows edition",
                    "Use the same Wine prefix for installation and play.",
                ))
                .child(self.field_row(
                    Field::Prefix,
                    "Wine prefix",
                    "Wine default ($WINEPREFIX or ~/.wine)",
                    cx,
                ))
                .child(self.field_row(
                    Field::Boot,
                    "Installed boot executable",
                    "Detect in the standard install folder",
                    cx,
                ))
                .child(self.field_row(
                    Field::Setup,
                    "Website installer",
                    "Select your downloaded ffxivsetup.exe",
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(button("run-setup", "Run installer").on_click(
                            cx.listener(|s, _, _, cx| s.launch(LaunchMode::Installer, cx)),
                        ))
                        .child(link("download", "Official download  ↗", DOWNLOAD)),
                );
        div()
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(serif("Launcher configuration", 27., INK))
                    .child(
                        button("back", "←  Back to Home")
                            .on_click(cx.listener(|s, _, _, cx| s.navigate(Page::Home, cx))),
                    ),
            )
            .child(cards.child(left).child(right))
    }
}
impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = window.viewport_size().width < px(950.);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(PAPER))
            .font_family("Noto Sans")
            .text_size(px(14.))
            .text_color(rgb(INK))
            .track_focus(&self.root_focus)
            .tab_group()
            .on_key_down(cx.listener(
                |s, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                    "tab" => {
                        if e.keystroke.modifiers.shift {
                            w.focus_prev()
                        } else {
                            w.focus_next()
                        }
                        cx.stop_propagation()
                    }
                    "escape" if s.page == Page::Settings => s.navigate(Page::Home, cx),
                    _ => {}
                },
            ))
            .child(self.header(compact, cx))
            .child(
                div()
                    .id("page-scroll")
                    .min_h(px(0.))
                    .flex_1()
                    .overflow_y_scroll()
                    .child(match self.page {
                        Page::Home => self.home(compact, cx),
                        Page::Settings => self.settings(compact, cx),
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .px_5()
                    .py_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_t_1()
                    .border_color(rgb(RULE))
                    .bg(rgb(if self.alert { 0xfff0e9 } else { WHITE }))
                    .child(text(
                        if self.alert { "!" } else { "◆" },
                        12.,
                        if self.alert { 0x994620 } else { GOLD },
                    ))
                    .child(text(
                        self.message.clone(),
                        13.,
                        if self.alert { 0x873b1b } else { INK },
                    )),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .justify_between()
                    .px_5()
                    .py_1()
                    .bg(rgb(0x313c44))
                    .child(text(
                        "AETHERGATE    /    Unofficial Linux launcher",
                        11.,
                        0xe4e8e8,
                    ))
                    .child(text(
                        format!("English (NA)   ·   v{}", env!("CARGO_PKG_VERSION")),
                        11.,
                        0xd2dbdd,
                    )),
            )
    }
}
