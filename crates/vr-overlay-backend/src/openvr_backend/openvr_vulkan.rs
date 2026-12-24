//! Zero-copy Vulkan rendering & `SetOverlayTexture` submission for OpenVR overlays.
//!
//! Creates a Vulkan instance/device matching `IVRCompositor`'s required extensions, renders each
//! `OverlayScene` directly into a persistent double-buffered `vk::Image` via
//! `VulkanOverlayRenderer`, and submits it to SteamVR with `ETextureType_TextureType_Vulkan` —
//! zero CPU rasterization and zero `set_raw_data` memcpy.

use std::collections::HashMap;
use std::ffi::{c_void, CStr, CString};

use ash::vk::{self, Handle};
use openvr::overlay::OverlayHandle;
use vrcx_0_vr_overlay::{OverlayScene, OverlaySurfaceId};

use super::super::gpu_renderer::VulkanOverlayRenderer;
use super::super::openvr_helpers::load_overlay_fn_table;

const OVERLAY_VK_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

fn load_compositor_fn_table() -> Result<&'static openvr_sys::VR_IVRCompositor_FnTable, String> {
    let mut magic = Vec::from(b"FnTable:".as_slice());
    magic.extend(openvr_sys::IVRCompositor_Version);
    let mut error = openvr_sys::EVRInitError_VRInitError_None;
    let table = unsafe {
        openvr_sys::VR_GetGenericInterface(magic.as_ptr().cast(), &mut error)
            as *const openvr_sys::VR_IVRCompositor_FnTable
    };
    if error != openvr_sys::EVRInitError_VRInitError_None {
        return Err(format!("OpenVR compositor fn table unavailable: {error:?}"));
    }
    if table.is_null() {
        return Err("OpenVR compositor fn table pointer is null".to_string());
    }
    Ok(unsafe { &*table })
}

fn parse_space_separated_extensions(raw: &str) -> Vec<CString> {
    raw.split_whitespace()
        .filter(|s| !s.is_empty())
        .filter_map(|s| CString::new(s).ok())
        .collect()
}

fn query_instance_extensions(compositor: &openvr_sys::VR_IVRCompositor_FnTable) -> Vec<CString> {
    let Some(get_exts) = compositor.GetVulkanInstanceExtensionsRequired else {
        return Vec::new();
    };
    let len = unsafe { get_exts(std::ptr::null_mut(), 0) };
    if len == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u8; len as usize];
    unsafe { get_exts(buf.as_mut_ptr().cast(), len) };
    let text = CStr::from_bytes_until_nul(&buf)
        .ok()
        .and_then(|c| c.to_str().ok())
        .unwrap_or("");
    parse_space_separated_extensions(text)
}

fn query_device_extensions(
    compositor: &openvr_sys::VR_IVRCompositor_FnTable,
    physical_device: vk::PhysicalDevice,
) -> Vec<CString> {
    let Some(get_exts) = compositor.GetVulkanDeviceExtensionsRequired else {
        return Vec::new();
    };
    let raw_pd = physical_device.as_raw() as usize as *mut openvr_sys::VkPhysicalDevice_T;
    let len = unsafe { get_exts(raw_pd, std::ptr::null_mut(), 0) };
    if len == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u8; len as usize];
    unsafe { get_exts(raw_pd, buf.as_mut_ptr().cast(), len) };
    let text = CStr::from_bytes_until_nul(&buf)
        .ok()
        .and_then(|c| c.to_str().ok())
        .unwrap_or("");
    parse_space_separated_extensions(text)
}

struct PersistentImage {
    image: vk::Image,
    memory: vk::DeviceMemory,
    width: u32,
    height: u32,
}

pub(super) struct OpenVrVulkanState {
    renderer: Option<VulkanOverlayRenderer>,
    surface_images: HashMap<OverlaySurfaceId, [Option<PersistentImage>; 2]>,
    queue: vk::Queue,
    queue_family_index: u32,
    device: ash::Device,
    physical_device: vk::PhysicalDevice,
    memory_properties: vk::PhysicalDeviceMemoryProperties,
    instance: ash::Instance,
    _entry: ash::Entry,
}

unsafe impl Send for OpenVrVulkanState {}

impl OpenVrVulkanState {
    pub fn new() -> Result<Self, String> {
        let compositor = load_compositor_fn_table()?;
        let entry =
            unsafe { ash::Entry::load() }.map_err(|e| format!("Vulkan loader unavailable: {e}"))?;

        let inst_ext_names = query_instance_extensions(compositor);
        let inst_ext_ptrs: Vec<*const i8> = inst_ext_names.iter().map(|s| s.as_ptr()).collect();

        let app_info = vk::ApplicationInfo::default()
            .application_name(c"Mirrordweller")
            .api_version(vk::API_VERSION_1_1);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&app_info)
                    .enabled_extension_names(&inst_ext_ptrs),
                None,
            )
        }
        .map_err(|e| format!("vkCreateInstance (OpenVR) failed: {e}"))?;

        let physical_devices = unsafe { instance.enumerate_physical_devices() }.map_err(|e| {
            unsafe { instance.destroy_instance(None) };
            format!("vkEnumeratePhysicalDevices failed: {e}")
        })?;
        let physical_device = physical_devices.into_iter().next().ok_or_else(|| {
            unsafe { instance.destroy_instance(None) };
            "no Vulkan physical device available".to_string()
        })?;

        let queue_family_index =
            unsafe { instance.get_physical_device_queue_family_properties(physical_device) }
                .iter()
                .position(|props| props.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .ok_or_else(|| {
                    unsafe { instance.destroy_instance(None) };
                    "no Vulkan graphics queue family available".to_string()
                })? as u32;

        let dev_ext_names = query_device_extensions(compositor, physical_device);
        let dev_ext_ptrs: Vec<*const i8> = dev_ext_names.iter().map(|s| s.as_ptr()).collect();

        let queue_priorities = [1.0f32];
        let queue_infos = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family_index)
            .queue_priorities(&queue_priorities)];
        let device = unsafe {
            instance.create_device(
                physical_device,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queue_infos)
                    .enabled_extension_names(&dev_ext_ptrs),
                None,
            )
        }
        .map_err(|e| {
            unsafe { instance.destroy_instance(None) };
            format!("vkCreateDevice (OpenVR) failed: {e}")
        })?;

        let queue = unsafe { device.get_device_queue(queue_family_index, 0) };
        let memory_properties =
            unsafe { instance.get_physical_device_memory_properties(physical_device) };

        let renderer = match VulkanOverlayRenderer::new(
            &instance,
            physical_device,
            device.clone(),
            queue,
            queue_family_index,
        ) {
            Ok(renderer) => renderer,
            Err(error) => {
                unsafe {
                    device.destroy_device(None);
                    instance.destroy_instance(None);
                }
                return Err(error);
            }
        };

        Ok(Self {
            renderer: Some(renderer),
            surface_images: HashMap::new(),
            queue,
            queue_family_index,
            device,
            physical_device,
            memory_properties,
            instance,
            _entry: entry,
        })
    }

    pub fn remove_surface(&mut self, surface_id: &OverlaySurfaceId) {
        if let Some(slots) = self.surface_images.remove(surface_id) {
            for slot in slots.into_iter().flatten() {
                self.destroy_image(slot);
            }
        }
    }

    pub fn render_and_submit(
        &mut self,
        surface_id: &OverlaySurfaceId,
        slot: usize,
        handle: OverlayHandle,
        scene: &OverlayScene,
    ) -> Result<(), String> {
        let slot = slot & 1;
        let width = scene.size.width;
        let height = scene.size.height;
        if width == 0 || height == 0 {
            return Ok(());
        }

        let image = self.ensure_surface_image(surface_id, slot, width, height)?;
        let renderer = self
            .renderer
            .as_mut()
            .ok_or_else(|| "OpenVR Vulkan renderer stopped".to_string())?;
        renderer.render_to_image(
            image,
            OVERLAY_VK_FORMAT,
            width,
            height,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            scene,
            None,
            None,
        )?;

        let set_overlay_texture = load_overlay_fn_table()?
            .SetOverlayTexture
            .ok_or_else(|| "OpenVR SetOverlayTexture is unavailable".to_string())?;
        let mut vk_data = openvr_sys::VRVulkanTextureData_t {
            m_nImage: image.as_raw(),
            m_pDevice: self.device.handle().as_raw() as usize as *mut openvr_sys::VkDevice_T,
            m_pPhysicalDevice: self.physical_device.as_raw() as usize
                as *mut openvr_sys::VkPhysicalDevice_T,
            m_pInstance: self.instance.handle().as_raw() as usize as *mut openvr_sys::VkInstance_T,
            m_pQueue: self.queue.as_raw() as usize as *mut openvr_sys::VkQueue_T,
            m_nQueueFamilyIndex: self.queue_family_index,
            m_nWidth: width,
            m_nHeight: height,
            m_nFormat: OVERLAY_VK_FORMAT.as_raw() as u32,
            m_nSampleCount: 1,
        };
        let mut texture = openvr_sys::Texture_t {
            handle: (&mut vk_data as *mut openvr_sys::VRVulkanTextureData_t).cast::<c_void>(),
            eType: openvr_sys::ETextureType_TextureType_Vulkan,
            eColorSpace: openvr_sys::EColorSpace_ColorSpace_Auto,
        };
        let error = unsafe { set_overlay_texture(handle.0, &mut texture) };
        if error != openvr_sys::EVROverlayError_VROverlayError_None {
            return Err(format!("SetOverlayTexture (Vulkan) failed: {error:?}"));
        }
        Ok(())
    }

    fn ensure_surface_image(
        &mut self,
        surface_id: &OverlaySurfaceId,
        slot: usize,
        width: u32,
        height: u32,
    ) -> Result<vk::Image, String> {
        let needs_recreate = self
            .surface_images
            .get(surface_id)
            .and_then(|slots| slots[slot].as_ref())
            .is_none_or(|img| img.width != width || img.height != height);
        if needs_recreate {
            if let Some(old) = self
                .surface_images
                .get_mut(surface_id)
                .and_then(|slots| slots[slot].take())
            {
                self.destroy_image(old);
            }
            let new_img = self.create_persistent_image(width, height)?;
            let handle = new_img.image;
            let slots = self
                .surface_images
                .entry(surface_id.clone())
                .or_insert([None, None]);
            slots[slot] = Some(new_img);
            return Ok(handle);
        }
        Ok(self.surface_images[surface_id][slot]
            .as_ref()
            .unwrap()
            .image)
    }

    fn create_persistent_image(&self, width: u32, height: u32) -> Result<PersistentImage, String> {
        let image = unsafe {
            self.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(OVERLAY_VK_FORMAT)
                    .extent(vk::Extent3D {
                        width,
                        height,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(
                        vk::ImageUsageFlags::COLOR_ATTACHMENT
                            | vk::ImageUsageFlags::TRANSFER_SRC
                            | vk::ImageUsageFlags::SAMPLED,
                    )
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )
        }
        .map_err(|e| format!("vkCreateImage (OpenVR overlay) failed: {e}"))?;
        let reqs = unsafe { self.device.get_image_memory_requirements(image) };
        let mem_type = (0..self.memory_properties.memory_type_count)
            .find(|&i| {
                reqs.memory_type_bits & (1 << i) != 0
                    && self.memory_properties.memory_types[i as usize]
                        .property_flags
                        .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .or_else(|| {
                (0..self.memory_properties.memory_type_count)
                    .find(|&i| reqs.memory_type_bits & (1 << i) != 0)
            })
            .ok_or_else(|| {
                unsafe { self.device.destroy_image(image, None) };
                "no suitable Vulkan memory type for OpenVR overlay image".to_string()
            })?;
        let memory = unsafe {
            self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(mem_type),
                None,
            )
        }
        .map_err(|e| {
            unsafe { self.device.destroy_image(image, None) };
            format!("vkAllocateMemory (OpenVR overlay) failed: {e}")
        })?;
        if let Err(e) = unsafe { self.device.bind_image_memory(image, memory, 0) } {
            unsafe {
                self.device.destroy_image(image, None);
                self.device.free_memory(memory, None);
            }
            return Err(format!("vkBindImageMemory (OpenVR overlay) failed: {e}"));
        }
        Ok(PersistentImage {
            image,
            memory,
            width,
            height,
        })
    }

    fn destroy_image(&mut self, img: PersistentImage) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.invalidate_target(img.image);
        }
        unsafe {
            self.device.destroy_image(img.image, None);
            self.device.free_memory(img.memory, None);
        }
    }
}

impl Drop for OpenVrVulkanState {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
        }
        let ids: Vec<OverlaySurfaceId> = self.surface_images.keys().cloned().collect();
        for id in ids {
            self.remove_surface(&id);
        }
        drop(self.renderer.take());
        unsafe {
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
