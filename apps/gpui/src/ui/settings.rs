use std::{cell::Cell, rc::Rc};

use super::*;

/// Widest that one column of settings gets. Longer rows pull a label and its
/// control apart.
pub(super) const COLUMN: f32 = 760.;
/// Narrowest column that fits four choices in a row.
const FOUR_ACROSS: f32 = 560.;

/// The width of the settings in the given room, and whether they form two columns.
pub(super) fn fit(room: f32) -> (f32, bool) {
    if room < 2. * FOUR_ACROSS {
        (room.min(COLUMN), false)
    } else {
        (room.min(news::WIDTH), true)
    }
}

/// Arrow keys move the interface size by this many percent.
const SIZE_STEP: u16 = 5;

impl Palette {
    /// An on/off setting. The whole row flips the switch.
    pub(super) fn toggle(&self, label: &'static str, on: bool) -> Stateful<Div> {
        let (track, edge, knob) = if on {
            (self.accent, self.accent, self.accent_ink)
        } else {
            (self.raised, self.rule, self.muted)
        };
        self.control(label)
            // Room for the hover fill, without moving the text.
            .mx(px(-8.))
            .px(px(7.))
            .min_h(px(36.))
            .flex()
            .items_center()
            .gap_3()
            .hover(|s| s.bg(rgb(self.hover)))
            .child(text(label, 14., self.ink).flex_1().min_w(px(0.)))
            .child(
                div()
                    .flex_none()
                    .w(px(38.))
                    .h(px(22.))
                    .p(px(3.))
                    .flex()
                    .when(on, |track| track.justify_end())
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(edge))
                    .bg(rgb(track))
                    .child(div().size(px(14.)).rounded_full().bg(rgb(knob))),
            )
    }

    /// A button that turns into a dimmed label while it has nothing to do.
    pub(super) fn button_if(
        &self,
        enabled: bool,
        id: &'static str,
        label: &'static str,
        run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let button = self.button(id, label).flex_none();
        if enabled {
            button.on_click(run)
        } else {
            inactive(button)
        }
    }
}

impl Launcher {
    pub(super) fn settings(&self, width: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (width, split) = fit(width);
        let column = if split { width / 2. } else { width };
        let options = if column >= FOUR_ACROSS { 4 } else { 2 };
        let stack = || div().min_w(px(0.)).flex().flex_col().gap_3();
        let launcher = stack()
            .child(self.general_settings(p, cx))
            .child(self.appearance_settings(p, cx))
            .when(self.layout_draft.is_none(), |stack| {
                stack.child(self.artwork_options(options, p, cx))
            })
            .child(self.update_settings(p, cx));
        let game = self.game_options(true, p, cx).min_w(px(0.));
        let columns = if split {
            div()
                .flex()
                .items_start()
                .gap_3()
                .child(launcher.flex_1())
                .child(game.flex_1())
        } else {
            stack().child(launcher).child(game)
        };
        stack()
            .w(px(width))
            .mx_auto()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(serif("Settings", 30., p.ink))
                    .when(
                        !self.launch.busy() && !self.updates.installing(),
                        |header| {
                            header.child(
                                p.button("open-setup-wizard", "Setup wizard")
                                    .on_click(cx.listener(|s, _, _, cx| s.reopen_setup(cx))),
                            )
                        },
                    ),
            )
            .child(columns)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .items_center()
                    .child(p.link(
                        "mog-station",
                        "Mog Station ↗",
                        "https://www.mogstation.com/",
                    ))
                    .child(p.link(
                        "support",
                        "Square Enix support ↗",
                        "https://support.na.square-enix.com/",
                    ))
                    .child(p.link("community-settings", "Community ↗", COMMUNITY))
                    .child(p.link("store-settings", "Online Store ↗", STORE))
                    .child(div().flex_1())
                    .child(text("English (NA)", 11., p.muted)),
            )
    }

    fn general_settings(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let close = self.cfg.close_on_game_start;
        let minimize = self.cfg.minimize_on_game_start;
        let choice = |label, to: bool| {
            p.pair(label, minimize == to)
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.set_cfg(move |cfg| cfg.minimize_on_game_start = to, cx)
                }))
        };
        let choices = div()
            .w(px(240.))
            .flex()
            .gap_1()
            .child(choice("Stay open", false))
            .child(choice("Minimize", true));
        p.card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(serif("General", 22., p.ink))
                    .child(self.report_button("report-settings", p, cx)),
            )
            .child(
                p.toggle("Close launcher when game starts", close)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.set_cfg(|cfg| cfg.close_on_game_start = !cfg.close_on_game_start, cx)
                    })),
            )
            .when(!close, |card| {
                card.child(p.line()).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            text("When the game starts", 14., p.ink)
                                .flex_1()
                                .min_w(px(160.)),
                        )
                        .child(choices),
                )
            })
            .when(!close && minimize, |card| {
                card.child(p.line()).child(
                    p.toggle("Restore on game exit", self.cfg.restore_on_game_exit)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.set_cfg(
                                |cfg| cfg.restore_on_game_exit = !cfg.restore_on_game_exit,
                                cx,
                            )
                        })),
                )
            })
    }

    fn appearance_settings(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        p.card()
            .child(serif("Appearance", 22., p.ink))
            .child(
                div()
                    .grid()
                    .grid_cols(THEMES.len() as u16)
                    .gap_2()
                    .children(THEMES.map(|theme| {
                        let preset = Palette::neutral(theme);
                        let page = p
                            .dot(preset.canvas)
                            .size(px(11.))
                            .border_1()
                            .border_color(rgb(p.muted));
                        p.pair(preset.name, self.cfg.theme == theme)
                            .gap_2()
                            .child(page)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.set_cfg(move |c| c.theme = theme, cx)
                            }))
                    })),
            )
            .child(p.line())
            .child(self.interface_size(p, cx))
            .child(p.line())
            .child(
                p.toggle(
                    "Show primary character on Home",
                    self.cfg.characters.show_on_home,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.set_cfg(
                        |cfg| cfg.characters.show_on_home = !cfg.characters.show_on_home,
                        cx,
                    )
                })),
            )
            .when(self.qt, |card| {
                card.child(p.line()).child(self.interface_options(p, cx))
            })
    }

    /// Which of the two programs draws the window.
    fn interface_options(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let available = self.can_switch_interface();
        let choice = |label, interface| {
            p.pair(label, self.cfg.interface == interface)
                .when(!available, inactive)
                .on_click(cx.listener(move |s, _, _, cx| s.choose_interface(interface, cx)))
        };
        let choices = div()
            .w(px(300.))
            .flex()
            .gap_1()
            .child(choice("Standard (GPUI)", Interface::Standard))
            .child(choice("Qt (experimental)", Interface::Qt));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .child(text("Interface", 14., p.ink))
                    .child(text(
                        if available {
                            "Aethergate reopens with the same settings and login."
                        } else {
                            "Finish the active game, launcher or update before switching."
                        },
                        12.,
                        p.muted,
                    )),
            )
            .child(choices)
    }

    fn interface_size(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let at = self
            .size_drag
            .unwrap_or_else(|| zoom::position(self.chosen_size()));
        let size = zoom::percent(at);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(160.))
                            .child(text("Interface size", 14., p.ink))
                            .child(text(
                                "Every page changes when you let go of the bar.",
                                12.,
                                p.muted,
                            )),
                    )
                    .child(
                        text(format!("{size}%"), 16., p.ink)
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(p.button_if(
                        size != zoom::DEFAULT,
                        "reset-size",
                        "Reset to default",
                        cx.listener(|s, _, _, cx| s.resize_interface(zoom::DEFAULT, cx)),
                    )),
            )
            .child(self.size_bar(at, p, cx))
    }

    /// The sliding bar. Resizing moves the bar out from under the pointer, so a
    /// drag only shows the new size and applies it at the end.
    fn size_bar(&self, at: f32, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let view = cx.entity();
        // Set when this frame is laid out, before any of its events arrive.
        let bar = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let under = move |bar: &Cell<Bounds<Pixels>>, pointer: Point<Pixels>| {
            let bar = bar.get();
            ((pointer.x - bar.left()) / bar.size.width.max(gpui::px(1.))).clamp(0., 1.)
        };
        let track = canvas(
            {
                let bar = bar.clone();
                move |bounds, _, _| {
                    bar.set(bounds);
                    bar
                }
            },
            move |_, bar, window, _| {
                window.on_mouse_event({
                    let view = view.clone();
                    move |event: &MouseMoveEvent, phase, _, cx| {
                        view.update(cx, |s, cx| {
                            if phase == DispatchPhase::Capture && s.size_drag.is_some() {
                                // The button can also come up outside the window.
                                s.size_drag = event.dragging().then(|| under(&bar, event.position));
                                cx.notify();
                            }
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    view.update(cx, |s, cx| {
                        if phase == DispatchPhase::Capture
                            && event.button == MouseButton::Left
                            && let Some(at) = s.size_drag.take()
                        {
                            s.resize_interface(zoom::percent(at), cx);
                        }
                    });
                });
            },
        );
        p.control("interface-size")
            .active(|s| s)
            .h(px(32.))
            // At both ends the knob lines up with the text above, inside the
            // focus outline.
            .mx(px(-4.))
            .px(px(12.))
            .flex()
            .items_center()
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(rgb(p.rule))
                    .child(track.absolute().size_full())
                    .child(
                        div()
                            .h_full()
                            .w(relative(at))
                            .rounded_full()
                            .bg(rgb(p.accent)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(relative(at))
                            .top(px(-6.))
                            .ml(px(-9.))
                            .size(px(18.))
                            .rounded_full()
                            .bg(rgb(p.accent)),
                    ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                    s.size_drag = Some(under(&bar, event.position));
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                let size = s.chosen_size().clamp(zoom::SMALLEST, zoom::DEFAULT);
                match event.keystroke.key.as_str() {
                    "left" | "down" => s.resize_interface(size.saturating_sub(SIZE_STEP), cx),
                    "right" | "up" => s.resize_interface(size.saturating_add(SIZE_STEP), cx),
                    "home" => s.resize_interface(zoom::SMALLEST, cx),
                    "end" => s.resize_interface(zoom::DEFAULT, cx),
                    "escape" if s.size_drag.take().is_some() => cx.notify(),
                    _ => return,
                }
                cx.stop_propagation();
            }))
    }

    fn chosen_size(&self) -> u16 {
        self.saving_size.unwrap_or(self.cfg.interface_size)
    }

    fn resize_interface(&mut self, percent: u16, cx: &mut Context<Self>) {
        let percent = percent.clamp(zoom::SMALLEST, zoom::DEFAULT);
        self.size_drag = None;
        if percent != self.chosen_size() {
            self.set_cfg(move |cfg| cfg.interface_size = percent, cx);
            // Hold the bar there meanwhile. It would jump back for a moment.
            self.saving_size = self.settings.writing().then_some(percent);
        }
        cx.notify();
    }
}
