use std::{cell::Cell, rc::Rc};

use super::*;

/// Arrow keys move the interface size by this many percent.
const SIZE_STEP: u16 = 5;

impl Palette {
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
            button.opacity(0.55).tab_stop(false).cursor_default()
        }
    }
}

impl Launcher {
    pub(super) fn interface_size(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let at = self
            .size_drag
            .unwrap_or_else(|| zoom::position(self.cfg.interface_size));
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
                            .bg(rgb(p.play)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(relative(at))
                            .top(px(-6.))
                            .ml(px(-9.))
                            .size(px(18.))
                            .rounded_full()
                            .border_2()
                            .border_color(rgb(p.play_edge))
                            .bg(rgb(p.play)),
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
                let size = s.cfg.interface_size.clamp(zoom::SMALLEST, zoom::DEFAULT);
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

    fn resize_interface(&mut self, percent: u16, cx: &mut Context<Self>) {
        let percent = percent.clamp(zoom::SMALLEST, zoom::DEFAULT);
        self.size_drag = None;
        if percent != self.cfg.interface_size {
            self.set_cfg(move |cfg| cfg.interface_size = percent, cx);
        }
        cx.notify();
    }
}
