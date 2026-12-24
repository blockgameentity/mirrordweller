//! Phones: their Bluetooth needs permissions and platform glue this app does not have.

use std::time::Duration;

use super::{HeartRateBleError, HeartRateBleEvent};

pub async fn heart_rate_bluetooth_available() -> bool {
    false
}

#[derive(Clone)]
pub struct HeartRateBleDevice {
    pub id: String,
    pub name: Option<String>,
    pub rssi: Option<i16>,
    pub system_connected: bool,
}

pub struct HeartRateBluetooth(());

impl HeartRateBluetooth {
    pub async fn open() -> Result<Self, HeartRateBleError> {
        Err(HeartRateBleError::Unavailable)
    }

    pub async fn discover(
        &self,
        _window: Duration,
        _wanted: Option<&str>,
        _cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Vec<HeartRateBleDevice>, HeartRateBleError> {
        Err(HeartRateBleError::Unavailable)
    }

    pub async fn connect(
        &self,
        _device: &HeartRateBleDevice,
    ) -> Result<HeartRateBleLink, HeartRateBleError> {
        Err(HeartRateBleError::Unavailable)
    }
}

pub struct HeartRateBleLink(());

impl HeartRateBleLink {
    pub async fn next_event(&mut self) -> HeartRateBleEvent {
        HeartRateBleEvent::Disconnected
    }

    pub async fn close(self) {}
}
