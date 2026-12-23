use super::DesktopRuntimeHostState;

impl DesktopRuntimeHostState {
    pub fn record_telemetry_events(
        &self,
        events: Vec<vrcx_0_application::telemetry::TelemetryClientEvent>,
    ) {
        self.desktop.telemetry.record_events(events);
    }

    pub async fn shutdown_telemetry_flush(&self) {
        self.desktop.telemetry.shutdown_flush().await;
    }
}
