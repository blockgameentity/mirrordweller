//! Native WayVR IPC v6 client matching upstream `github.com/wayvr-org/wayvr` `wayvr-ipc`.
//!
//! Framing: 4-byte big-endian `u32` payload length followed by UTF-8 JSON payload.
//! Socket discovery: tries filesystem `/tmp/wayvr_ipc.sock`, then Linux abstract namespace
//! `\0/tmp/wayvr_ipc.sock`.

use std::io::{Read, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const WAYVR_IPC_SOCKET_PATH: &str = "/tmp/wayvr_ipc.sock";
pub const WAYVR_IPC_PROTOCOL_VERSION: u32 = 6;
pub const WAYVR_IPC_MAGIC: &str = "wayvr_ipc";
pub const WAYVR_IPC_CLIENT_NAME: &str = "vrcx-0";
const MAX_PACKET_BYTES: usize = 16 * 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(2);

pub type Serial = u32;
pub type WvrWindowHandle = u32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handshake {
    pub protocol_version: u32,
    pub magic: String,
    pub client_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandshakeSuccess {
    pub runtime: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disconnect {
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WlxOverlayListParams {
    pub visible: bool,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WlxOverlayList {
    pub list: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WlxHand {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum WlxPositioning {
    Floating,
    Anchored,
    Static,
    FollowHead {
        #[serde(default)]
        lerp: f32,
    },
    FollowHand {
        hand: WlxHand,
        #[serde(default)]
        lerp: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WlxWindowStateField {
    Alpha,
    Grabbable,
    Interactable,
    Positioning,
    Curvature,
    Additive,
    BlockInput,
    AlignToHmd,
    Global,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum WlxWindowStateValue {
    Bool(bool),
    Float(f32),
    Positioning(WlxPositioning),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WlxWindowStateGetParams {
    pub overlay: String,
    pub field: WlxWindowStateField,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WlxWindowStateSetParams {
    pub overlay: String,
    pub field: WlxWindowStateField,
    pub value: WlxWindowStateValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WlxHapticsParams {
    pub intensity: f32,
    pub duration: f32,
    pub frequency: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WlxInputStatePointer {
    pub pos: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WlxInputState {
    pub hmd_pos: [f32; 3],
    pub left: WlxInputStatePointer,
    pub right: WlxInputStatePointer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PacketClient {
    Handshake(Handshake),
    WlxOverlayList(Serial, WlxOverlayListParams),
    WlxOverlaySetVisible(String, bool),
    WlxWindowStateGet(Serial, WlxWindowStateGetParams),
    WlxWindowStateSet(WlxWindowStateSetParams),
    WlxInputState(Serial),
    WlxDeviceHaptics(usize, WlxHapticsParams),
    WvrWindowSetVisible(WvrWindowHandle, bool),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PacketServer {
    HandshakeSuccess(HandshakeSuccess),
    Disconnect(Disconnect),
    WlxOverlayListResponse(Serial, WlxOverlayList),
    WlxWindowStateGetResponse(Serial, Result<WlxWindowStateValue, String>),
    WlxInputStateResponse(Serial, WlxInputState),
}

/// Encode a JSON packet with a 4-byte big-endian length prefix.
pub fn encode_packet<T: Serialize>(packet: &T) -> Result<Vec<u8>, String> {
    let payload = serde_json::to_vec(packet)
        .map_err(|error| format!("failed to serialize WayVR IPC packet: {error}"))?;
    if payload.len() > MAX_PACKET_BYTES {
        return Err(format!(
            "WayVR IPC packet too large: {} bytes (max {MAX_PACKET_BYTES})",
            payload.len()
        ));
    }
    let mut framed = Vec::with_capacity(4 + payload.len());
    framed.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    framed.extend_from_slice(&payload);
    Ok(framed)
}

pub fn write_packet<W: Write, T: Serialize>(writer: &mut W, packet: &T) -> Result<(), String> {
    let framed = encode_packet(packet)?;
    writer
        .write_all(&framed)
        .map_err(|error| format!("failed to write WayVR IPC packet: {error}"))?;
    writer
        .flush()
        .map_err(|error| format!("failed to flush WayVR IPC packet: {error}"))
}

pub fn read_packet<R: Read, T: for<'de> Deserialize<'de>>(reader: &mut R) -> Result<T, String> {
    let mut len_buf = [0u8; 4];
    reader
        .read_exact(&mut len_buf)
        .map_err(|error| format!("failed to read WayVR IPC length header: {error}"))?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_PACKET_BYTES {
        return Err(format!("invalid WayVR IPC packet length: {len}"));
    }
    let mut payload = vec![0u8; len];
    reader
        .read_exact(&mut payload)
        .map_err(|error| format!("failed to read WayVR IPC payload ({len} bytes): {error}"))?;
    serde_json::from_slice(&payload)
        .map_err(|error| format!("failed to deserialize WayVR IPC packet: {error}"))
}

/// Probe whether a WayVR IPC v6 server appears reachable without performing a handshake.
pub fn probe_socket() -> bool {
    connect_stream(WAYVR_IPC_SOCKET_PATH).is_ok()
}

pub fn connect_stream(path: &str) -> Result<UnixStream, String> {
    if Path::new(path).exists() {
        if let Ok(stream) = UnixStream::connect(path) {
            return Ok(stream);
        }
    }
    let abstract_addr = SocketAddr::from_abstract_name(path.as_bytes())
        .map_err(|error| format!("invalid abstract socket name '{path}': {error}"))?;
    UnixStream::connect_addr(&abstract_addr).map_err(|error| {
        format!("unable to connect to WayVR IPC socket '{path}' (filesystem or abstract): {error}")
    })
}

pub struct WayVrIpcClient {
    stream: UnixStream,
    next_serial: Serial,
    runtime: String,
}

impl WayVrIpcClient {
    pub fn connect_default() -> Result<Self, String> {
        let stream = connect_stream(WAYVR_IPC_SOCKET_PATH)?;
        Self::from_stream(stream)
    }

    pub fn connect_path(path: &str) -> Result<Self, String> {
        let stream = connect_stream(path)?;
        Self::from_stream(stream)
    }

    pub fn from_stream(mut stream: UnixStream) -> Result<Self, String> {
        let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
        let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
        let handshake = PacketClient::Handshake(Handshake {
            protocol_version: WAYVR_IPC_PROTOCOL_VERSION,
            magic: WAYVR_IPC_MAGIC.to_string(),
            client_name: WAYVR_IPC_CLIENT_NAME.to_string(),
        });
        write_packet(&mut stream, &handshake)?;
        let response: PacketServer = read_packet(&mut stream)?;
        match response {
            PacketServer::HandshakeSuccess(ok) => Ok(Self {
                stream,
                next_serial: 1,
                runtime: ok.runtime,
            }),
            PacketServer::Disconnect(dc) => {
                Err(format!("WayVR IPC rejected handshake: {}", dc.reason))
            }
            other => Err(format!(
                "unexpected WayVR IPC handshake response: {other:?}"
            )),
        }
    }

    pub fn runtime(&self) -> &str {
        &self.runtime
    }

    fn alloc_serial(&mut self) -> Serial {
        let s = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1).max(1);
        s
    }

    pub fn list_overlays(&mut self, visible: bool, hidden: bool) -> Result<Vec<String>, String> {
        let serial = self.alloc_serial();
        write_packet(
            &mut self.stream,
            &PacketClient::WlxOverlayList(serial, WlxOverlayListParams { visible, hidden }),
        )?;
        self.expect_response(|packet| match packet {
            PacketServer::WlxOverlayListResponse(s, list) if s == serial => Ok(list.list),
            other => Err(format!("unexpected response to WlxOverlayList: {other:?}")),
        })
    }

    pub fn set_overlay_visible(&mut self, overlay: &str, visible: bool) -> Result<(), String> {
        write_packet(
            &mut self.stream,
            &PacketClient::WlxOverlaySetVisible(overlay.to_string(), visible),
        )
    }

    pub fn set_window_visible(
        &mut self,
        handle: WvrWindowHandle,
        visible: bool,
    ) -> Result<(), String> {
        write_packet(
            &mut self.stream,
            &PacketClient::WvrWindowSetVisible(handle, visible),
        )
    }

    pub fn get_window_state(
        &mut self,
        overlay: &str,
        field: WlxWindowStateField,
    ) -> Result<WlxWindowStateValue, String> {
        let serial = self.alloc_serial();
        write_packet(
            &mut self.stream,
            &PacketClient::WlxWindowStateGet(
                serial,
                WlxWindowStateGetParams {
                    overlay: overlay.to_string(),
                    field,
                },
            ),
        )?;
        self.expect_response(|packet| match packet {
            PacketServer::WlxWindowStateGetResponse(s, result) if s == serial => result,
            other => Err(format!(
                "unexpected response to WlxWindowStateGet: {other:?}"
            )),
        })
    }

    pub fn set_window_state(
        &mut self,
        overlay: &str,
        field: WlxWindowStateField,
        value: WlxWindowStateValue,
    ) -> Result<(), String> {
        write_packet(
            &mut self.stream,
            &PacketClient::WlxWindowStateSet(WlxWindowStateSetParams {
                overlay: overlay.to_string(),
                field,
                value,
            }),
        )
    }

    pub fn input_state(&mut self) -> Result<WlxInputState, String> {
        let serial = self.alloc_serial();
        write_packet(&mut self.stream, &PacketClient::WlxInputState(serial))?;
        self.expect_response(|packet| match packet {
            PacketServer::WlxInputStateResponse(s, state) if s == serial => Ok(state),
            other => Err(format!("unexpected response to WlxInputState: {other:?}")),
        })
    }

    pub fn device_haptics(
        &mut self,
        device_index: usize,
        intensity: f32,
        duration: f32,
        frequency: f32,
    ) -> Result<(), String> {
        write_packet(
            &mut self.stream,
            &PacketClient::WlxDeviceHaptics(
                device_index,
                WlxHapticsParams {
                    intensity: intensity.clamp(0.0, 1.0),
                    duration: duration.max(0.0),
                    frequency: frequency.max(0.0),
                },
            ),
        )
    }

    fn expect_response<T>(
        &mut self,
        mut matcher: impl FnMut(PacketServer) -> Result<T, String>,
    ) -> Result<T, String> {
        let packet: PacketServer = read_packet(&mut self.stream)?;
        if let PacketServer::Disconnect(dc) = packet {
            return Err(format!("WayVR IPC disconnected: {}", dc.reason));
        }
        matcher(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::thread;

    #[test]
    fn framing_uses_4_byte_big_endian_length_prefix() {
        let packet = PacketClient::WlxOverlaySetVisible("vrcx-wrist".to_string(), true);
        let framed = encode_packet(&packet).unwrap();
        let len = u32::from_be_bytes([framed[0], framed[1], framed[2], framed[3]]) as usize;
        assert_eq!(len, framed.len() - 4);
        let decoded: PacketClient = read_packet(&mut &framed[..]).unwrap();
        assert_eq!(decoded, packet);
    }

    #[test]
    fn handshake_json_matches_upstream_v6_schema() {
        let pkt = PacketClient::Handshake(Handshake {
            protocol_version: WAYVR_IPC_PROTOCOL_VERSION,
            magic: WAYVR_IPC_MAGIC.to_string(),
            client_name: WAYVR_IPC_CLIENT_NAME.to_string(),
        });
        let json = serde_json::to_value(&pkt).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "Handshake": {
                    "protocol_version": 6,
                    "magic": "wayvr_ipc",
                    "client_name": "vrcx-0"
                }
            })
        );
    }

    #[test]
    fn window_state_set_json_matches_upstream_schema() {
        let pkt = PacketClient::WlxWindowStateSet(WlxWindowStateSetParams {
            overlay: "vrcx-0.wrist".to_string(),
            field: WlxWindowStateField::Positioning,
            value: WlxWindowStateValue::Positioning(WlxPositioning::FollowHand {
                hand: WlxHand::Left,
                lerp: 0.25,
            }),
        });
        let json = serde_json::to_value(&pkt).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "WlxWindowStateSet": {
                    "overlay": "vrcx-0.wrist",
                    "field": "Positioning",
                    "value": {
                        "Positioning": {
                            "FollowHand": {
                                "hand": "Left",
                                "lerp": 0.25
                            }
                        }
                    }
                }
            })
        );
    }

    #[test]
    fn mock_unix_socket_roundtrip_handshake_state_input_and_haptics() {
        let sock_name = format!(
            "/tmp/vrcx-wayvr-test-{}-{}.sock",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let _ = std::fs::remove_file(&sock_name);
        let listener = UnixListener::bind(&sock_name).unwrap();
        let sock_name_server = sock_name.clone();

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();

            // 1. Handshake
            let hs: PacketClient = read_packet(&mut stream).unwrap();
            assert_eq!(
                hs,
                PacketClient::Handshake(Handshake {
                    protocol_version: 6,
                    magic: "wayvr_ipc".to_string(),
                    client_name: "vrcx-0".to_string(),
                })
            );
            write_packet(
                &mut stream,
                &PacketServer::HandshakeSuccess(HandshakeSuccess {
                    runtime: "wayvr-mock".to_string(),
                }),
            )
            .unwrap();

            // 2. OverlayList
            match read_packet::<_, PacketClient>(&mut stream).unwrap() {
                PacketClient::WlxOverlayList(serial, params) => {
                    assert!(params.visible && params.hidden);
                    write_packet(
                        &mut stream,
                        &PacketServer::WlxOverlayListResponse(
                            serial,
                            WlxOverlayList {
                                list: vec!["vrcx-0.wrist".to_string()],
                            },
                        ),
                    )
                    .unwrap();
                }
                other => panic!("unexpected packet: {other:?}"),
            }

            // 3. WindowStateSet
            match read_packet::<_, PacketClient>(&mut stream).unwrap() {
                PacketClient::WlxWindowStateSet(params) => {
                    assert_eq!(params.overlay, "vrcx-0.wrist");
                    assert_eq!(params.field, WlxWindowStateField::Alpha);
                    assert_eq!(params.value, WlxWindowStateValue::Float(0.85));
                }
                other => panic!("unexpected packet: {other:?}"),
            }

            // 4. InputState
            match read_packet::<_, PacketClient>(&mut stream).unwrap() {
                PacketClient::WlxInputState(serial) => {
                    write_packet(
                        &mut stream,
                        &PacketServer::WlxInputStateResponse(
                            serial,
                            WlxInputState {
                                hmd_pos: [0.0, 1.6, 0.0],
                                left: WlxInputStatePointer {
                                    pos: [-0.2, 1.2, -0.3],
                                },
                                right: WlxInputStatePointer {
                                    pos: [0.2, 1.2, -0.3],
                                },
                            },
                        ),
                    )
                    .unwrap();
                }
                other => panic!("unexpected packet: {other:?}"),
            }

            // 5. Haptics
            match read_packet::<_, PacketClient>(&mut stream).unwrap() {
                PacketClient::WlxDeviceHaptics(idx, params) => {
                    assert_eq!(idx, 0);
                    assert!((params.intensity - 0.7).abs() < 1e-6);
                    assert!((params.duration - 0.12).abs() < 1e-6);
                    assert!((params.frequency - 120.0).abs() < 1e-6);
                }
                other => panic!("unexpected packet: {other:?}"),
            }

            // 6. SetVisible
            match read_packet::<_, PacketClient>(&mut stream).unwrap() {
                PacketClient::WlxOverlaySetVisible(name, vis) => {
                    assert_eq!(name, "vrcx-0.wrist");
                    assert!(vis);
                }
                other => panic!("unexpected packet: {other:?}"),
            }

            let _ = std::fs::remove_file(&sock_name_server);
        });

        let mut client = WayVrIpcClient::connect_path(&sock_name).unwrap();
        assert_eq!(client.runtime(), "wayvr-mock");
        assert_eq!(
            client.list_overlays(true, true).unwrap(),
            vec!["vrcx-0.wrist".to_string()]
        );
        client
            .set_window_state(
                "vrcx-0.wrist",
                WlxWindowStateField::Alpha,
                WlxWindowStateValue::Float(0.85),
            )
            .unwrap();
        let input = client.input_state().unwrap();
        assert_eq!(input.hmd_pos, [0.0, 1.6, 0.0]);
        client.device_haptics(0, 0.7, 0.12, 120.0).unwrap();
        client.set_overlay_visible("vrcx-0.wrist", true).unwrap();

        server.join().unwrap();
    }
}
