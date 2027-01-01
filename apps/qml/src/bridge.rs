#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        include!("cxx-qt-lib/qimage.h");
        include!("cxx-qt-lib/qurl.h");
        include!("aethergate-qml/src/host.h");
        type QString = cxx_qt_lib::QString;
        type QUrl = cxx_qt_lib::QUrl;
        type QImage = cxx_qt_lib::QImage;
        fn run(offline: bool, drafts: bool, root: &QString) -> i32;
        #[rust_name = "copy_report"]
        fn copyReport(text: &QString);
        include!("aethergate-qml/src/paint.h");
        fn drawable(image: QImage) -> QImage;
        fn share(image: &QImage) -> QImage;
    }

    extern "Rust" {
        fn pixels(id: u64) -> QImage;
    }

    extern "RustQt" {
        #[qobject]
        #[qproperty(QString, state, READ, NOTIFY)]
        #[qproperty(QString, settings, READ, NOTIFY)]
        #[qproperty(QString, content, READ, NOTIFY)]
        #[qproperty(QString, notes, READ, NOTIFY)]
        #[qproperty(QString, reading, READ, NOTIFY)]
        #[qproperty(QString, setup, READ, NOTIFY)]
        #[qproperty(QString, updates, READ, NOTIFY)]
        type Backend = super::BackendRust;

        #[qsignal]
        fn ready(self: Pin<&mut Backend>);
        #[qsignal]
        fn effect(self: Pin<&mut Backend>, action: QString, value: QString);
        fn initialize(self: Pin<&mut Backend>, offline: bool, drafts: bool);
        fn tick(self: Pin<&mut Backend>, active: bool);
        #[qinvokable]
        fn pictures(self: &Backend) -> QString;
        #[qinvokable]
        fn send(self: Pin<&mut Backend>, action: &QString, value: &QString);
        #[qinvokable]
        fn pick(self: Pin<&mut Backend>, action: &QString, url: &QUrl);
        #[qinvokable]
        fn submit(
            self: Pin<&mut Backend>,
            username: &QString,
            secret: &QString,
            otp: bool,
            trial: bool,
            save: bool,
        ) -> bool;
    }
    impl cxx_qt::Threading for Backend {}
}

use crate::{Model, images::pixels};
use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QString, QUrl};
use std::pin::Pin;
use zeroize::Zeroizing;

#[derive(Clone)]
pub(crate) struct Sender(CxxQtThread<ffi::Backend>);

impl Sender {
    pub(crate) fn post(&self, callback: impl FnOnce(&mut Model) + Send + 'static) -> bool {
        self.0
            .queue(move |mut backend| {
                if let Some(model) = backend.as_mut().rust_mut().get_mut().model.as_mut() {
                    callback(model);
                    backend.refresh();
                }
            })
            .is_ok()
    }
}

#[derive(Default)]
pub struct BackendRust {
    model: Option<Box<Model>>,
    state: QString,
    settings: QString,
    content: QString,
    notes: QString,
    reading: QString,
    setup: QString,
    updates: QString,
    pending: bool,
}

impl ffi::Backend {
    fn initialize(self: Pin<&mut Self>, offline: bool, drafts: bool) {
        let thread = self.qt_thread();
        crate::spawn(move || {
            let startup = aethergate_core::setup::startup();
            let updater = aethergate_core::update::Updater::new(offline);
            let _ = thread.queue(move |mut backend| {
                let model = Model::new(
                    Sender(backend.qt_thread()),
                    offline,
                    drafts,
                    startup,
                    updater,
                );
                backend.as_mut().rust_mut().get_mut().model = Some(Box::new(model));
                backend.as_mut().publish();
                backend.ready();
            });
        });
    }

    fn tick(mut self: Pin<&mut Self>, active: bool) {
        if let Some(model) = self.as_mut().rust_mut().get_mut().model.as_mut() {
            model.tick(active);
            self.refresh();
        }
    }

    /// The pictures that come with the launcher. They never change, unlike the properties.
    fn pictures(&self) -> QString {
        crate::settings::pictures().to_string().as_str().into()
    }

    fn send(mut self: Pin<&mut Self>, action: &QString, value: &QString) {
        if let Some(model) = self.as_mut().rust_mut().get_mut().model.as_mut() {
            model.command(&action.to_string(), &value.to_string());
            self.refresh();
        }
    }

    fn pick(self: Pin<&mut Self>, action: &QString, url: &QUrl) {
        if let Some(path) = url.to_local_file() {
            self.send(action, &path);
        }
    }

    fn submit(
        mut self: Pin<&mut Self>,
        username: &QString,
        secret: &QString,
        otp: bool,
        trial: bool,
        save: bool,
    ) -> bool {
        let accepted = self
            .as_mut()
            .rust_mut()
            .get_mut()
            .model
            .as_mut()
            .is_some_and(|m| {
                m.submit(
                    Zeroizing::new(username.to_string()),
                    Zeroizing::new(secret.to_string()),
                    otp,
                    trial,
                    save,
                )
            });
        self.refresh();
        accepted
    }

    // Drain every event in order, but collapse bursts into one binding refresh.
    fn refresh(mut self: Pin<&mut Self>) {
        let state = self.as_mut().rust_mut();
        let state = state.get_mut();
        if let Some(model) = state.model.as_mut() {
            model.window_effects();
        }
        if !std::mem::replace(&mut state.pending, true) {
            let _ = self.qt_thread().queue(|backend| backend.publish());
        }
    }

    fn publish(mut self: Pin<&mut Self>) {
        let state = self.as_mut().rust_mut();
        let state = state.get_mut();
        state.pending = false;
        let Some(model) = state.model.as_mut() else {
            return;
        };
        let effects = std::mem::take(&mut model.effects);
        // Publish all read-only sections before notifying QML, so a binding
        // that reads two sections never observes half of a committed change.
        let settings = replace(&mut state.settings, model.settings_view());
        let content = model
            .take_content_view()
            .is_some_and(|view| replace(&mut state.content, view));
        let notes = model
            .take_notes_view()
            .is_some_and(|view| replace(&mut state.notes, view));
        let reading = model
            .take_reading_view()
            .is_some_and(|view| replace(&mut state.reading, view));
        let setup = replace(&mut state.setup, model.setup_view());
        let updates = replace(&mut state.updates, model.update_view());
        let changed = replace(&mut state.state, model.state_view());
        if settings {
            self.as_mut().settings_changed();
        }
        if content {
            self.as_mut().content_changed();
        }
        if notes {
            self.as_mut().notes_changed();
        }
        if reading {
            self.as_mut().reading_changed();
        }
        if setup {
            self.as_mut().setup_changed();
        }
        if updates {
            self.as_mut().updates_changed();
        }
        if changed {
            self.as_mut().state_changed();
        }
        for (action, value) in effects {
            self.as_mut().effect(action.into(), value.as_str().into());
        }
    }
}

fn replace(slot: &mut QString, view: serde_json::Value) -> bool {
    let next = QString::from(view.to_string().as_str());
    if *slot == next {
        return false;
    }
    *slot = next;
    true
}
