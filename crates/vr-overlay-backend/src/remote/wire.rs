//! What the app and the overlay helper say to each other, and how it is framed.

use std::io::{self, Read, Write};
use std::sync::Arc;

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use vrcx_0_vr_overlay::{
    AtlasRegion, AvatarBitmap, DrawQuad, GlyphAtlasSnapshot, OverlayScene, OverlaySize,
    OverlaySurfaceId, RgbaFrame,
};

use crate::types::{BackendStartError, OverlaySurfaceConfig, VrDeviceSnapshot};

/// More than two full frames and both glyph atlases at their largest.
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Request {
    Probe,
    Start,
    RegisterSurface(OverlaySurfaceConfig),
    UnregisterSurface(OverlaySurfaceId),
    UpdateFrame {
        surface_id: OverlaySurfaceId,
        frame: RgbaFrame,
    },
    UpdateScene {
        surface_id: OverlaySurfaceId,
        scene: WireScene,
    },
    TriggerHaptics {
        intensity: f32,
        duration: f32,
        frequency: f32,
    },
    Show(OverlaySurfaceId),
    Hide(OverlaySurfaceId),
    SetAlpha {
        surface_id: OverlaySurfaceId,
        alpha: f32,
    },
    SnapshotDevices,
    Tick,
    Stop,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Reply {
    pub outcome: Outcome,
    pub state: BackendState,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Outcome {
    Done(Result<(), String>),
    Started(Result<(), BackendStartError>),
    Devices(Result<Vec<VrDeviceSnapshot>, String>),
    Ticked { runtime_quit: bool },
}

/// What the app may ask of the backend between two requests.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct BackendState {
    pub high_frequency_tick: bool,
    pub visible_surfaces: Vec<OverlaySurfaceId>,
    pub hmd_user_present: Option<bool>,
}

/// A scene with only the glyphs the helper has not been sent yet.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct WireScene {
    size: OverlaySize,
    scale: f32,
    quads: Vec<DrawQuad>,
    images: Vec<AvatarBitmap>,
    generation: u64,
    alpha_size: (u32, u32),
    color_size: (u32, u32),
    alpha: NewRegions,
    color: NewRegions,
}

#[derive(Debug, Serialize, Deserialize)]
struct NewRegions {
    /// How many the helper already has.
    known: usize,
    new: Vec<AtlasRegion>,
}

/// How much of one surface's glyph atlas the helper has.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SentAtlas {
    generation: u64,
    alpha: usize,
    color: usize,
}

impl SentAtlas {
    /// Packs `scene`, leaving out the glyphs sent before.
    pub fn pack(&mut self, scene: OverlayScene) -> WireScene {
        let atlas = scene.atlas;
        if self.generation != atlas.generation
            || self.alpha > atlas.alpha_regions.len()
            || self.color > atlas.color_regions.len()
        {
            *self = Self {
                generation: atlas.generation,
                ..Self::default()
            };
        }
        let new = |known: usize, regions: &[AtlasRegion]| NewRegions {
            known,
            new: regions[known..].to_vec(),
        };
        let packed = WireScene {
            size: scene.size,
            scale: scene.scale,
            quads: scene.quads,
            images: scene.images,
            generation: atlas.generation,
            alpha_size: atlas.alpha_size,
            color_size: atlas.color_size,
            alpha: new(self.alpha, &atlas.alpha_regions),
            color: new(self.color, &atlas.color_regions),
        };
        self.alpha = atlas.alpha_regions.len();
        self.color = atlas.color_regions.len();
        packed
    }
}

/// One surface's glyphs as the helper has received them.
#[derive(Debug, Default)]
pub(super) struct ReceivedAtlas {
    alpha: Arc<Vec<AtlasRegion>>,
    color: Arc<Vec<AtlasRegion>>,
}

impl ReceivedAtlas {
    /// Puts the scene back together with every glyph it needs.
    pub fn unpack(&mut self, scene: WireScene) -> Result<OverlayScene, String> {
        extend(&mut self.alpha, scene.alpha)?;
        extend(&mut self.color, scene.color)?;
        Ok(OverlayScene {
            size: scene.size,
            scale: scene.scale,
            quads: scene.quads,
            images: scene.images,
            atlas: GlyphAtlasSnapshot {
                generation: scene.generation,
                alpha_size: scene.alpha_size,
                color_size: scene.color_size,
                alpha_regions: Arc::clone(&self.alpha),
                color_regions: Arc::clone(&self.color),
            },
        })
    }
}

fn extend(have: &mut Arc<Vec<AtlasRegion>>, regions: NewRegions) -> Result<(), String> {
    if regions.known > have.len() {
        return Err("the overlay helper is missing glyphs".to_string());
    }
    if regions.known < have.len() || !regions.new.is_empty() {
        let have = Arc::make_mut(have);
        have.truncate(regions.known);
        have.extend(regions.new);
    }
    Ok(())
}

pub(super) fn send(stream: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let body = postcard::to_allocvec(message).map_err(io::Error::other)?;
    let length = u32::try_from(body.len())
        .ok()
        .filter(|_| body.len() <= MAX_MESSAGE_BYTES)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "overlay message too large"))?;
    stream.write_all(&length.to_le_bytes())?;
    stream.write_all(&body)
}

pub(super) fn receive<T: DeserializeOwned>(stream: &mut impl Read) -> io::Result<T> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "overlay message too large",
        ));
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body)?;
    postcard::from_bytes(&body).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
