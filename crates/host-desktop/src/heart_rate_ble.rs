#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod native;
#[cfg(any(target_os = "android", target_os = "ios"))]
#[path = "heart_rate_ble/unavailable.rs"]
mod native;

pub use native::{
    heart_rate_bluetooth_available, HeartRateBleDevice, HeartRateBleLink, HeartRateBluetooth,
};

#[derive(Debug, thiserror::Error)]
pub enum HeartRateBleError {
    #[error("bluetooth is unavailable")]
    Unavailable,
    #[error("bluetooth permission denied")]
    PermissionDenied,
    #[error("device has no heart rate measurement")]
    Incompatible,
    #[error("{0}")]
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeartRateBleMeasurement {
    pub bpm: u16,
    pub skin_contact: Option<bool>,
}

pub fn parse_heart_rate_measurement(data: &[u8]) -> Option<HeartRateBleMeasurement> {
    let flags = *data.first()?;
    let bpm = if flags & 0b0000_0001 == 0 {
        u16::from(*data.get(1)?)
    } else {
        u16::from_le_bytes([*data.get(1)?, *data.get(2)?])
    };
    let skin_contact = (flags & 0b0000_0100 != 0).then_some(flags & 0b0000_0010 != 0);
    Some(HeartRateBleMeasurement { bpm, skin_contact })
}

pub enum HeartRateBleEvent {
    Measurement(HeartRateBleMeasurement),
    Disconnected,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_bit_value_with_contact_detected() {
        assert_eq!(
            parse_heart_rate_measurement(&[0b0000_0110, 72]),
            Some(HeartRateBleMeasurement {
                bpm: 72,
                skin_contact: Some(true),
            })
        );
    }

    #[test]
    fn sixteen_bit_value_is_little_endian() {
        assert_eq!(
            parse_heart_rate_measurement(&[0b0000_0001, 0x2C, 0x01]),
            Some(HeartRateBleMeasurement {
                bpm: 300,
                skin_contact: None,
            })
        );
    }

    #[test]
    fn contact_supported_but_not_detected() {
        assert_eq!(
            parse_heart_rate_measurement(&[0b0000_0100, 80]).map(|value| value.skin_contact),
            Some(Some(false))
        );
    }

    #[test]
    fn truncated_packets_are_ignored() {
        assert_eq!(parse_heart_rate_measurement(&[]), None);
        assert_eq!(parse_heart_rate_measurement(&[0]), None);
        assert_eq!(parse_heart_rate_measurement(&[1, 0x2C]), None);
    }
}
