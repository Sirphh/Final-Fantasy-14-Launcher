//! Settings for the companion's saved login, and the question before signing out.
use super::*;

impl Launcher {
    /// Every engine except integrated sign-in keeps the account in its own window.
    pub(super) fn login_options(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let section = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(p.line())
            .child(p.cap("LOGIN"));
        if !self.cfg.uses_integrated_sign_in() {
            let owner = match Engine::selected(&self.cfg) {
                Engine::Official => "official launcher",
                _ if cfg!(windows) => "XIVLauncher window",
                _ => "XIVLauncher.Core window",
            };
            return section.child(text(
                format!("Sign in, sign out and change accounts in the {owner}."),
                13.,
                p.muted,
            ));
        }
        let ask = self.cfg.ask_for_account;
        section
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(p.pair("Use saved login", !ask).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| c.ask_for_account = false, cx)),
                    ))
                    .child(p.pair("Ask every time", ask).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| c.ask_for_account = true, cx)),
                    )),
            )
            .child(text(
                if ask {
                    "Play asks for an account each time. A saved login stays in XIVLauncher.Core until you sign out."
                } else {
                    "Play signs in with the login saved in XIVLauncher.Core, or asks for an account if there is none."
                },
                13.,
                p.muted,
            ))
            .child(
                div().flex().child(
                    p.button_if(
                        !self.launch.blocks_play() && self.sign_out.is_none(),
                        "sign-out",
                        "Sign out…",
                        cx.listener(|s, _, _, cx| s.request_sign_out(cx)),
                    ),
                ),
            )
    }

    pub(super) fn sign_out_prompt(
        &self,
        step: SignOut,
        stacked: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let body = div()
            .when(!stacked, |body| {
                body.w_full().mx_auto().max_w(px(1440.)).px_6().pt_3()
            })
            .flex()
            .flex_col()
            .gap(px(if stacked { 8. } else { 12. }));
        if step == SignOut::Working {
            return body.child(serif("Signing out…", 20., p.ink)).child(text(
                "Unlock your keyring if your desktop asks for it.",
                13.,
                p.muted,
            ));
        }
        body.child(serif("Sign out?", 20., p.ink))
            .child(text(
                "XIVLauncher.Core forgets your saved account and password. Enter them again the next time you play, or use another account.",
                13.,
                p.muted,
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        p.button("confirm-sign-out", "Sign out")
                            .when(stacked, |button| button.flex_1())
                            .on_click(cx.listener(|s, _, _, cx| s.confirm_sign_out(cx))),
                    )
                    .child(
                        p.button("cancel-sign-out", "Cancel")
                            .when(stacked, |button| button.flex_1())
                            .on_click(cx.listener(|s, _, _, cx| s.dismiss_sign_out(cx))),
                    ),
            )
    }
}
