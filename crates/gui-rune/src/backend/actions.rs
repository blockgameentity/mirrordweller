//! What the runtime asks of the window: focus, the tray and auth recovery.

use rune::AppHandle;
use vrcx_0_application_core::RuntimeVrchatAuthFailurePayload;
use vrcx_0_runtime_host_desktop::RuntimeHostActions;
use vrcx_0_runtime_host_desktop::notification::DesktopNotificationAction;

use crate::features::desktop;
use crate::state::State;

pub(super) struct WindowActions(pub AppHandle<State>);

impl RuntimeHostActions for WindowActions {
    fn focus_main_window(&self) {
        self.0.open();
    }

    fn set_tray_icon_notification(&self, notify: bool) {
        self.0.update(move |s, _tx| {
            s.ui.tray.unseen = notify;
            desktop::app::refresh_tray(s);
        });
    }

    fn vrchat_auth_failed(&self, failure: &RuntimeVrchatAuthFailurePayload) {
        let failure = failure.clone();
        self.0.update(move |s, tx| {
            if let Some(host) = s.backend.host().cloned() {
                let _entered = s.backend.runtime_handle().map(|tasks| tasks.enter());
                desktop::app::auth_failed(&host, &failure);
            }
            crate::features::login::auth_failed(s, &failure, tx);
        });
    }

    fn refresh_tray_menu(&self) {
        self.0.update(|s, _tx| {
            s.ui.tray.revision += 1;
            desktop::app::refresh_tray(s);
        });
    }

    fn open_activity_target(&self, action: DesktopNotificationAction) {
        self.0.update(move |s, tx| {
            desktop::app::show_and_activate(s, &action, tx);
        });
    }
}
