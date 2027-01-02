//! First-class WayVR embedded Wayland+Vulkan compositor backend (Linux only).
//!
//! Discovery:
//! - WayVR IPC v6 socket at `/tmp/wayvr_ipc.sock` (filesystem or Linux abstract namespace)
//! - WayVR embedded Wayland display index at `$XDG_RUNTIME_DIR/wayvr.disp` -> `wayland-{N}`
//!
//! Each overlay surface opens an `xdg_toplevel` surface inside WayVR's embedded Wayland server
//! backed by a `VK_KHR_wayland_surface` swapchain rendered directly on GPU by
//! `VulkanOverlayRenderer` (zero CPU rasterization, zero staging-buffer frame copies).

use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ash::vk;
use vrcx_0_vr_overlay::{OverlayScene, OverlaySurfaceId, RgbaFrame};
use wayland_client::protocol::{wl_compositor, wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use super::actor::{OverlayBackend, TickOutcome};
use super::gpu_renderer::VulkanOverlayRenderer;
use super::types::{
    BackendStartError, OverlayPlacement, OverlaySurfaceConfig, VrDeviceRole, VrDeviceSnapshot,
    VrDeviceStatus,
};
use super::wayvr_ipc::{
    probe_socket, WayVrIpcClient, WlxHand, WlxPositioning, WlxWindowStateField, WlxWindowStateValue,
};

const INPUT_POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Locate the Unix socket path for WayVR's embedded Wayland display from `$XDG_RUNTIME_DIR/wayvr.disp`.
pub fn discover_wayvr_wayland_socket() -> Result<PathBuf, String> {
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| "XDG_RUNTIME_DIR is not set".to_string())?;
    let disp_file = runtime_dir.join("wayvr.disp");
    let raw = std::fs::read_to_string(&disp_file)
        .map_err(|error| format!("failed to read {}: {error}", disp_file.display()))?;
    let index: u32 = raw.trim().parse().map_err(|error| {
        format!(
            "invalid display index '{}' in wayvr.disp: {error}",
            raw.trim()
        )
    })?;
    let sock_path = runtime_dir.join(format!("wayland-{index}"));
    if !sock_path.exists() {
        return Err(format!(
            "WayVR Wayland socket {} does not exist",
            sock_path.display()
        ));
    }
    Ok(sock_path)
}

/// Probe whether WayVR is running (IPC v6 socket reachable and embedded Wayland display present).
pub fn probe_runtime() -> Result<(), String> {
    if !probe_socket() {
        return Err("WayVR IPC socket is not reachable".to_string());
    }
    let _ = discover_wayvr_wayland_socket()?;
    Ok(())
}

#[derive(Default)]
struct WaylandState {
    compositor: Option<wl_compositor::WlCompositor>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    configured_surfaces: HashMap<String, bool>,
    closed_surfaces: Vec<String>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for WaylandState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "xdg_wm_base" => {
                    state.wm_base = Some(registry.bind(name, version.min(2), qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_compositor::WlCompositor,
        _event: wl_compositor::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_surface::WlSurface,
        _event: wl_surface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, String> for WaylandState {
    fn event(
        state: &mut Self,
        xdg_surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        surface_key: &String,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            xdg_surface.ack_configure(serial);
            state.configured_surfaces.insert(surface_key.clone(), true);
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, String> for WaylandState {
    fn event(
        state: &mut Self,
        _toplevel: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        surface_key: &String,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Close = event {
            state.closed_surfaces.push(surface_key.clone());
        }
    }
}

struct WayVrVulkan {
    entry: ash::Entry,
    instance: ash::Instance,
    wayland_surface_ext: ash::khr::wayland_surface::Instance,
    physical_device: vk::PhysicalDevice,
    device: ash::Device,
    swapchain_ext: ash::khr::swapchain::Device,
    queue: vk::Queue,
    acquire_semaphore: vk::Semaphore,
    render_finished_semaphore: vk::Semaphore,
    renderer: Option<VulkanOverlayRenderer>,
}

impl WayVrVulkan {
    fn new() -> Result<Self, BackendStartError> {
        let entry = unsafe { ash::Entry::load() }.map_err(|error| {
            BackendStartError::permanent(format!("Vulkan loader unavailable: {error}"))
        })?;
        let app_info = vk::ApplicationInfo::default()
            .application_name(c"Mirrordweller")
            .api_version(vk::API_VERSION_1_1);
        let inst_exts = [
            ash::khr::surface::NAME.as_ptr(),
            ash::khr::wayland_surface::NAME.as_ptr(),
        ];
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&app_info)
                    .enabled_extension_names(&inst_exts),
                None,
            )
        }
        .map_err(|error| {
            BackendStartError::transient(format!("vkCreateInstance (WayVR) failed: {error}"))
        })?;
        let wayland_surface_ext = ash::khr::wayland_surface::Instance::new(&entry, &instance);

        let physical_devices =
            unsafe { instance.enumerate_physical_devices() }.map_err(|error| {
                unsafe { instance.destroy_instance(None) };
                BackendStartError::transient(format!("vkEnumeratePhysicalDevices failed: {error}"))
            })?;
        let physical_device = physical_devices.into_iter().next().ok_or_else(|| {
            unsafe { instance.destroy_instance(None) };
            BackendStartError::permanent("no Vulkan physical device available")
        })?;

        let queue_family_index =
            unsafe { instance.get_physical_device_queue_family_properties(physical_device) }
                .iter()
                .position(|props| props.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .ok_or_else(|| {
                    unsafe { instance.destroy_instance(None) };
                    BackendStartError::permanent("no Vulkan graphics queue family available")
                })? as u32;

        let dev_exts = [ash::khr::swapchain::NAME.as_ptr()];
        let queue_priorities = [1.0f32];
        let queue_infos = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family_index)
            .queue_priorities(&queue_priorities)];
        let device = unsafe {
            instance.create_device(
                physical_device,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queue_infos)
                    .enabled_extension_names(&dev_exts),
                None,
            )
        }
        .map_err(|error| {
            unsafe { instance.destroy_instance(None) };
            BackendStartError::transient(format!("vkCreateDevice (WayVR) failed: {error}"))
        })?;
        let swapchain_ext = ash::khr::swapchain::Device::new(&instance, &device);
        let queue = unsafe { device.get_device_queue(queue_family_index, 0) };
        let acquire_semaphore =
            unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }.map_err(
                |error| {
                    unsafe {
                        device.destroy_device(None);
                        instance.destroy_instance(None);
                    }
                    BackendStartError::transient(format!("vkCreateSemaphore failed: {error}"))
                },
            )?;
        let render_finished_semaphore =
            unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }.map_err(
                |error| {
                    unsafe {
                        device.destroy_semaphore(acquire_semaphore, None);
                        device.destroy_device(None);
                        instance.destroy_instance(None);
                    }
                    BackendStartError::transient(format!("vkCreateSemaphore failed: {error}"))
                },
            )?;
        let renderer = VulkanOverlayRenderer::new(
            &instance,
            physical_device,
            device.clone(),
            queue,
            queue_family_index,
        )
        .map_err(|error| {
            unsafe {
                device.destroy_semaphore(render_finished_semaphore, None);
                device.destroy_semaphore(acquire_semaphore, None);
                device.destroy_device(None);
                instance.destroy_instance(None);
            }
            BackendStartError::transient(error)
        })?;

        Ok(Self {
            entry,
            instance,
            wayland_surface_ext,
            physical_device,
            device,
            swapchain_ext,
            queue,
            acquire_semaphore,
            render_finished_semaphore,
            renderer: Some(renderer),
        })
    }
}

impl Drop for WayVrVulkan {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
        }
        drop(self.renderer.take());
        unsafe {
            self.device
                .destroy_semaphore(self.render_finished_semaphore, None);
            self.device.destroy_semaphore(self.acquire_semaphore, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

struct WayVrSurface {
    config: OverlaySurfaceConfig,
    overlay_name: String,
    ipc_overlay_handle: Option<String>,
    wl_surface: wl_surface::WlSurface,
    xdg_surface: xdg_surface::XdgSurface,
    xdg_toplevel: xdg_toplevel::XdgToplevel,
    vk_surface: vk::SurfaceKHR,
    swapchain: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    format: vk::Format,
    width: u32,
    height: u32,
    visible: bool,
    alpha: f32,
    pending_scene: Option<OverlayScene>,
}

pub struct WayVrOverlayBackend {
    ipc: Option<WayVrIpcClient>,
    wl_conn: Option<Connection>,
    wl_queue: Option<EventQueue<WaylandState>>,
    wl_state: WaylandState,
    vk: Option<WayVrVulkan>,
    surfaces: HashMap<OverlaySurfaceId, WayVrSurface>,
    last_input_poll_at: Option<Instant>,
    hmd_user_present: Option<bool>,
}

unsafe impl Send for WayVrOverlayBackend {}

impl WayVrOverlayBackend {
    pub fn new() -> Self {
        Self {
            ipc: None,
            wl_conn: None,
            wl_queue: None,
            wl_state: WaylandState::default(),
            vk: None,
            surfaces: HashMap::new(),
            last_input_poll_at: None,
            hmd_user_present: None,
        }
    }

    fn apply_ipc_surface_config(&mut self, surface_id: &OverlaySurfaceId) {
        let Some(surface) = self.surfaces.get_mut(surface_id) else {
            return;
        };
        let Some(ipc) = self.ipc.as_mut() else {
            return;
        };
        let target_name = surface
            .ipc_overlay_handle
            .clone()
            .or_else(|| find_ipc_overlay_name(ipc, &surface.overlay_name));
        let Some(name) = target_name else {
            return;
        };
        surface.ipc_overlay_handle = Some(name.clone());

        let positioning = match &surface.config.placement {
            OverlayPlacement::TrackedDeviceRelative { device_hint }
                if device_hint == "right-hand" =>
            {
                WlxPositioning::FollowHand {
                    hand: WlxHand::Right,
                    lerp: 0.0,
                }
            }
            OverlayPlacement::TrackedDeviceRelative { .. } => WlxPositioning::FollowHand {
                hand: WlxHand::Left,
                lerp: 0.0,
            },
            OverlayPlacement::HeadLocked { .. } => WlxPositioning::FollowHead { lerp: 0.15 },
        };
        let _ = ipc.set_window_state(
            &name,
            WlxWindowStateField::Positioning,
            WlxWindowStateValue::Positioning(positioning),
        );
        if matches!(
            surface.config.placement,
            OverlayPlacement::HeadLocked { .. }
        ) {
            let _ = ipc.set_window_state(
                &name,
                WlxWindowStateField::AlignToHmd,
                WlxWindowStateValue::Bool(true),
            );
        }
        let _ = ipc.set_window_state(
            &name,
            WlxWindowStateField::Interactable,
            WlxWindowStateValue::Bool(false),
        );
        let _ = ipc.set_window_state(
            &name,
            WlxWindowStateField::BlockInput,
            WlxWindowStateValue::Bool(false),
        );
        let _ = ipc.set_window_state(
            &name,
            WlxWindowStateField::Grabbable,
            WlxWindowStateValue::Bool(false),
        );
        let _ = ipc.set_window_state(
            &name,
            WlxWindowStateField::Alpha,
            WlxWindowStateValue::Float(surface.alpha),
        );
        let _ = ipc.set_overlay_visible(&name, surface.visible);
    }

    fn destroy_surface_vk(&mut self, surface: &WayVrSurface) {
        if let Some(vk) = self.vk.as_mut() {
            unsafe {
                let _ = vk.device.device_wait_idle();
            }
            if let Some(renderer) = vk.renderer.as_mut() {
                for &img in &surface.images {
                    renderer.invalidate_target(img);
                }
            }
            unsafe {
                vk.swapchain_ext.destroy_swapchain(surface.swapchain, None);
                ash::khr::surface::Instance::new(&vk.entry, &vk.instance)
                    .destroy_surface(surface.vk_surface, None);
            }
        }
        surface.xdg_toplevel.destroy();
        surface.xdg_surface.destroy();
        surface.wl_surface.destroy();
    }

    fn render_surface_scene(
        &mut self,
        surface_id: &OverlaySurfaceId,
        scene: &OverlayScene,
    ) -> Result<(), String> {
        let (swapchain, images, format, width, height) = {
            let surface = self.surfaces.get(surface_id).ok_or_else(|| {
                format!(
                    "WayVR overlay surface '{}' is not registered",
                    surface_id.as_str()
                )
            })?;
            (
                surface.swapchain,
                surface.images.clone(),
                surface.format,
                surface.width,
                surface.height,
            )
        };
        let vk = self
            .vk
            .as_mut()
            .ok_or_else(|| "WayVR Vulkan context is not started".to_string())?;
        let (index, _suboptimal) = unsafe {
            vk.swapchain_ext.acquire_next_image(
                swapchain,
                1_000_000_000,
                vk.acquire_semaphore,
                vk::Fence::null(),
            )
        }
        .map_err(|error| format!("vkAcquireNextImageKHR (WayVR) failed: {error}"))?;
        let image = images
            .get(index as usize)
            .copied()
            .ok_or_else(|| format!("WayVR swapchain image index {index} out of range"))?;

        let renderer = vk
            .renderer
            .as_mut()
            .ok_or_else(|| "WayVR Vulkan renderer unavailable".to_string())?;
        renderer.render_to_image(
            image,
            format,
            width,
            height,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::PRESENT_SRC_KHR,
            scene,
            Some(vk.acquire_semaphore),
            Some(vk.render_finished_semaphore),
        )?;

        let wait_sems = [vk.render_finished_semaphore];
        let swapchains = [swapchain];
        let indices = [index];
        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&wait_sems)
            .swapchains(&swapchains)
            .image_indices(&indices);
        unsafe { vk.swapchain_ext.queue_present(vk.queue, &present) }
            .map_err(|error| format!("vkQueuePresentKHR (WayVR) failed: {error}"))?;
        if let Some(conn) = &self.wl_conn {
            let _ = conn.flush();
        }
        Ok(())
    }
}

impl Default for WayVrOverlayBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl OverlayBackend for WayVrOverlayBackend {
    fn supports_scene(&self) -> bool {
        true
    }

    fn start(&mut self) -> Result<(), BackendStartError> {
        if self.vk.is_some() && self.wl_conn.is_some() && self.ipc.is_some() {
            return Ok(());
        }

        let wayland_socket_path =
            discover_wayvr_wayland_socket().map_err(BackendStartError::runtime_unavailable)?;
        let ipc =
            WayVrIpcClient::connect_default().map_err(BackendStartError::runtime_unavailable)?;
        tracing::info!(runtime = ipc.runtime(), "connected to WayVR IPC v6");

        let stream = UnixStream::connect(&wayland_socket_path).map_err(|error| {
            BackendStartError::runtime_unavailable(format!(
                "failed to connect to WayVR Wayland socket {}: {error}",
                wayland_socket_path.display()
            ))
        })?;
        let wl_conn = Connection::from_socket(stream).map_err(|error| {
            BackendStartError::transient(format!("failed to create Wayland connection: {error}"))
        })?;
        let mut wl_queue: EventQueue<WaylandState> = wl_conn.new_event_queue();
        let qh = wl_queue.handle();
        let _registry = wl_conn.display().get_registry(&qh, ());
        let mut wl_state = WaylandState::default();
        wl_queue.roundtrip(&mut wl_state).map_err(|error| {
            BackendStartError::transient(format!(
                "WayVR Wayland registry roundtrip failed: {error}"
            ))
        })?;
        if wl_state.compositor.is_none() || wl_state.wm_base.is_none() {
            return Err(BackendStartError::permanent(
                "WayVR Wayland server is missing wl_compositor or xdg_wm_base",
            ));
        }

        let vk = WayVrVulkan::new()?;

        self.ipc = Some(ipc);
        self.wl_conn = Some(wl_conn);
        self.wl_queue = Some(wl_queue);
        self.wl_state = wl_state;
        self.vk = Some(vk);
        self.hmd_user_present = Some(true);
        Ok(())
    }

    fn register_surface(&mut self, config: OverlaySurfaceConfig) -> Result<(), String> {
        self.start().map_err(|e| e.message)?;
        let surface_id = config.surface_id.clone();
        if self.surfaces.contains_key(&surface_id) {
            if let Some(surface) = self.surfaces.get_mut(&surface_id) {
                if surface.width == config.size.width && surface.height == config.size.height {
                    surface.config = config;
                    self.apply_ipc_surface_config(&surface_id);
                    return Ok(());
                }
            }
            self.unregister_surface(&surface_id)?;
        }

        let overlay_name = format!("vrcx-0.{}", surface_id.as_str());
        let wl_conn = self
            .wl_conn
            .as_ref()
            .ok_or_else(|| "WayVR Wayland connection unavailable".to_string())?;
        let wl_queue = self
            .wl_queue
            .as_mut()
            .ok_or_else(|| "WayVR Wayland queue unavailable".to_string())?;
        let qh = wl_queue.handle();
        let compositor = self
            .wl_state
            .compositor
            .as_ref()
            .ok_or_else(|| "wl_compositor unavailable".to_string())?;
        let wm_base = self
            .wl_state
            .wm_base
            .as_ref()
            .ok_or_else(|| "xdg_wm_base unavailable".to_string())?;

        let wl_surface = compositor.create_surface(&qh, ());
        let xdg_surface = wm_base.get_xdg_surface(&wl_surface, &qh, overlay_name.clone());
        let xdg_toplevel = xdg_surface.get_toplevel(&qh, overlay_name.clone());
        xdg_toplevel.set_app_id(overlay_name.clone());
        xdg_toplevel.set_title(format!("Mirrordweller {}", surface_id.as_str()));
        wl_surface.commit();
        let _ = wl_queue.roundtrip(&mut self.wl_state);

        let vk = self
            .vk
            .as_ref()
            .ok_or_else(|| "WayVR Vulkan context unavailable".to_string())?;
        let vk_surface = unsafe {
            vk.wayland_surface_ext.create_wayland_surface(
                &vk::WaylandSurfaceCreateInfoKHR::default()
                    .display(wl_conn.backend().display_ptr().cast())
                    .surface(wl_surface.id().as_ptr().cast()),
                None,
            )
        }
        .map_err(|error| format!("vkCreateWaylandSurfaceKHR failed: {error}"))?;

        let surface_loader = ash::khr::surface::Instance::new(&vk.entry, &vk.instance);
        let formats = unsafe {
            surface_loader.get_physical_device_surface_formats(vk.physical_device, vk_surface)
        }
        .unwrap_or_default();
        let format = formats
            .iter()
            .find(|f| {
                f.format == vk::Format::B8G8R8A8_UNORM || f.format == vk::Format::R8G8B8A8_UNORM
            })
            .or_else(|| formats.first())
            .map(|f| f.format)
            .unwrap_or(vk::Format::B8G8R8A8_UNORM);
        let color_space = formats
            .iter()
            .find(|f| f.format == format)
            .map(|f| f.color_space)
            .unwrap_or(vk::ColorSpaceKHR::SRGB_NONLINEAR);
        let caps = unsafe {
            surface_loader.get_physical_device_surface_capabilities(vk.physical_device, vk_surface)
        }
        .map_err(|error| format!("get_physical_device_surface_capabilities failed: {error}"))?;
        let composite_alpha = if caps
            .supported_composite_alpha
            .contains(vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED)
        {
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED
        } else {
            vk::CompositeAlphaFlagsKHR::OPAQUE
        };
        let min_image_count = caps.min_image_count.max(2);
        let width = config.size.width.max(1);
        let height = config.size.height.max(1);
        let swapchain = unsafe {
            vk.swapchain_ext.create_swapchain(
                &vk::SwapchainCreateInfoKHR::default()
                    .surface(vk_surface)
                    .min_image_count(min_image_count)
                    .image_format(format)
                    .image_color_space(color_space)
                    .image_extent(vk::Extent2D { width, height })
                    .image_array_layers(1)
                    .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                    .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .pre_transform(caps.current_transform)
                    .composite_alpha(composite_alpha)
                    .present_mode(vk::PresentModeKHR::FIFO)
                    .clipped(true),
                None,
            )
        }
        .map_err(|error| format!("vkCreateSwapchainKHR (WayVR) failed: {error}"))?;
        let images = unsafe { vk.swapchain_ext.get_swapchain_images(swapchain) }
            .map_err(|error| format!("vkGetSwapchainImagesKHR (WayVR) failed: {error}"))?;

        self.surfaces.insert(
            surface_id.clone(),
            WayVrSurface {
                config,
                overlay_name,
                ipc_overlay_handle: None,
                wl_surface,
                xdg_surface,
                xdg_toplevel,
                vk_surface,
                swapchain,
                images,
                format,
                width,
                height,
                visible: false,
                alpha: 1.0,
                pending_scene: None,
            },
        );
        self.apply_ipc_surface_config(&surface_id);
        Ok(())
    }

    fn unregister_surface(&mut self, surface_id: &OverlaySurfaceId) -> Result<(), String> {
        if let Some(surface) = self.surfaces.remove(surface_id) {
            if let (Some(ipc), Some(name)) =
                (self.ipc.as_mut(), surface.ipc_overlay_handle.as_deref())
            {
                let _ = ipc.set_overlay_visible(name, false);
            }
            self.destroy_surface_vk(&surface);
        }
        Ok(())
    }

    fn update_frame(
        &mut self,
        _surface_id: &OverlaySurfaceId,
        _frame: RgbaFrame,
    ) -> Result<(), String> {
        // WayVR backend renders OverlayScene zero-copy via Vulkan; raw CPU RgbaFrame uploads are
        // intentionally ignored if a scene wasn't supplied.
        Ok(())
    }

    fn update_scene(
        &mut self,
        surface_id: &OverlaySurfaceId,
        scene: OverlayScene,
    ) -> Result<(), String> {
        let visible = self
            .surfaces
            .get(surface_id)
            .ok_or_else(|| {
                format!(
                    "WayVR overlay surface '{}' is not registered",
                    surface_id.as_str()
                )
            })?
            .visible;
        if visible {
            self.render_surface_scene(surface_id, &scene)?;
        } else if let Some(surface) = self.surfaces.get_mut(surface_id) {
            surface.pending_scene = Some(scene);
        }
        Ok(())
    }

    fn trigger_haptics(
        &mut self,
        intensity: f32,
        duration: f32,
        frequency: f32,
    ) -> Result<(), String> {
        let Some(ipc) = self.ipc.as_mut() else {
            return Ok(());
        };
        let _ = ipc.device_haptics(0, intensity, duration, frequency);
        let _ = ipc.device_haptics(1, intensity, duration, frequency);
        Ok(())
    }

    fn show(&mut self, surface_id: &OverlaySurfaceId) -> Result<(), String> {
        let pending = {
            let surface = self.surfaces.get_mut(surface_id).ok_or_else(|| {
                format!(
                    "WayVR overlay surface '{}' is not registered",
                    surface_id.as_str()
                )
            })?;
            surface.visible = true;
            surface.pending_scene.take()
        };
        if let Some(scene) = pending {
            self.render_surface_scene(surface_id, &scene)?;
        }
        self.apply_ipc_surface_config(surface_id);
        Ok(())
    }

    fn hide(&mut self, surface_id: &OverlaySurfaceId) -> Result<(), String> {
        if let Some(surface) = self.surfaces.get_mut(surface_id) {
            surface.visible = false;
            surface.pending_scene = None;
            if let (Some(ipc), Some(name)) =
                (self.ipc.as_mut(), surface.ipc_overlay_handle.as_deref())
            {
                let _ = ipc.set_overlay_visible(name, false);
            }
        }
        Ok(())
    }

    fn set_alpha(&mut self, surface_id: &OverlaySurfaceId, alpha: f32) -> Result<(), String> {
        let alpha = alpha.clamp(0.0, 1.0);
        if let Some(surface) = self.surfaces.get_mut(surface_id) {
            surface.alpha = alpha;
            if let (Some(ipc), Some(name)) =
                (self.ipc.as_mut(), surface.ipc_overlay_handle.as_deref())
            {
                let _ = ipc.set_window_state(
                    name,
                    WlxWindowStateField::Alpha,
                    WlxWindowStateValue::Float(alpha),
                );
            }
        }
        Ok(())
    }

    fn visible_surface_ids(&self) -> Vec<OverlaySurfaceId> {
        self.surfaces
            .iter()
            .filter(|(_, s)| s.visible)
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn hmd_user_present(&self) -> Option<bool> {
        self.hmd_user_present
    }

    fn snapshot_devices(&mut self) -> Result<Vec<VrDeviceSnapshot>, String> {
        let mut devices = Vec::new();
        if let Some(ipc) = self.ipc.as_mut() {
            if let Ok(input) = ipc.input_state() {
                let valid = |p: [f32; 3]| p.iter().all(|v| v.is_finite());
                devices.push(VrDeviceSnapshot {
                    label: "HMD".to_string(),
                    role: VrDeviceRole::Hmd,
                    serial: None,
                    status: if valid(input.hmd_pos) {
                        VrDeviceStatus::Normal
                    } else {
                        VrDeviceStatus::TrackingWarning
                    },
                    battery_percent: None,
                });
                devices.push(VrDeviceSnapshot {
                    label: "Left".to_string(),
                    role: VrDeviceRole::LeftController,
                    serial: None,
                    status: if valid(input.left.pos) {
                        VrDeviceStatus::Normal
                    } else {
                        VrDeviceStatus::TrackingWarning
                    },
                    battery_percent: None,
                });
                devices.push(VrDeviceSnapshot {
                    label: "Right".to_string(),
                    role: VrDeviceRole::RightController,
                    serial: None,
                    status: if valid(input.right.pos) {
                        VrDeviceStatus::Normal
                    } else {
                        VrDeviceStatus::TrackingWarning
                    },
                    battery_percent: None,
                });
            }
        }
        Ok(devices)
    }

    fn tick(&mut self) -> TickOutcome {
        if let Some(queue) = self.wl_queue.as_mut() {
            if let Err(error) = queue.dispatch_pending(&mut self.wl_state) {
                tracing::warn!(error = %error, "WayVR Wayland dispatch failed");
                return TickOutcome::RuntimeQuit;
            }
        }
        if let Some(conn) = self.wl_conn.as_ref() {
            let _ = conn.flush();
        }
        let now = Instant::now();
        let poll_due = self
            .last_input_poll_at
            .is_none_or(|last| now.saturating_duration_since(last) >= INPUT_POLL_INTERVAL);
        if poll_due {
            self.last_input_poll_at = Some(now);
            if let Some(ipc) = self.ipc.as_mut() {
                match ipc.input_state() {
                    Ok(state) => {
                        self.hmd_user_present = Some(state.hmd_pos.iter().all(|v| v.is_finite()));
                    }
                    Err(error) => {
                        tracing::debug!(error = %error, "WayVR IPC input_state failed");
                        self.hmd_user_present = None;
                    }
                }
            }
            let unresolved: Vec<OverlaySurfaceId> = self
                .surfaces
                .iter()
                .filter(|(_, s)| s.ipc_overlay_handle.is_none())
                .map(|(id, _)| id.clone())
                .collect();
            for id in unresolved {
                self.apply_ipc_surface_config(&id);
            }
        }
        TickOutcome::Continue
    }

    fn stop(&mut self) {
        let ids: Vec<OverlaySurfaceId> = self.surfaces.keys().cloned().collect();
        for id in ids {
            let _ = self.unregister_surface(&id);
        }
        drop(self.vk.take());
        self.wl_queue = None;
        self.wl_conn = None;
        self.ipc = None;
        self.hmd_user_present = None;
    }
}

fn find_ipc_overlay_name(ipc: &mut WayVrIpcClient, target: &str) -> Option<String> {
    let list = ipc.list_overlays(true, true).ok()?;
    list.into_iter()
        .find(|name| name == target || name.contains(target))
}
