use std::time::Duration;

use vrcx_0_application_core::{RuntimeEventBus, TaskSupervisor};
use vrcx_0_contracts::RuntimeEventPayload;
use vrcx_0_host_desktop::auto_launch::{AppLauncherSnapshot, AutoAppLaunchManager};

const APP_LAUNCHER_SNAPSHOT_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppLauncherSnapshotEvent {
    pub snapshot: AppLauncherSnapshot,
}

impl RuntimeEventPayload for AppLauncherSnapshotEvent {
    const EVENT_NAME: &'static str = "appLauncherSnapshot";
}

pub(crate) fn start_app_launcher_snapshot_events(
    manager: AutoAppLaunchManager,
    event_bus: RuntimeEventBus,
    tasks: TaskSupervisor,
) {
    tasks
        .clone()
        .spawn_cancellable(move |stop_token| async move {
            let change_notify = manager.change_notify();
            let mut last_seq = manager.change_sequence();
            let mut previous = manager.snapshot();
            loop {
                let notified = change_notify.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                if manager.change_sequence() == last_seq {
                    if manager.has_active_runs() {
                        tokio::select! {
                            () = stop_token.cancelled() => break,
                            () = notified => {}
                            () = tokio::time::sleep(APP_LAUNCHER_SNAPSHOT_INTERVAL) => {}
                        }
                    } else {
                        tokio::select! {
                            () = stop_token.cancelled() => break,
                            () = notified => {}
                        }
                    }
                }
                if stop_token.is_stop_requested() {
                    break;
                }
                last_seq = manager.change_sequence();
                let snapshot = manager.snapshot();
                if snapshot == previous {
                    continue;
                }
                previous = snapshot.clone();
                event_bus.emit(AppLauncherSnapshotEvent { snapshot });
            }
        });
}
