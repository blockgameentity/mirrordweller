//! Self-contained Vulkan (`ash`) 2D instanced GPU renderer for `OverlayScene`.
//!
//! Renders rounded rectangles, inset borders, 5-point stars, monochrome/color glyph-atlas quads,
//! and circular/rounded-rect avatar images directly into a target `vk::Image` using a
//! `COLOR_ATTACHMENT_OPTIMAL` render pass — zero CPU framebuffer rasterization and zero full-frame
//! staging-buffer memcpy.

use std::collections::HashMap;
use std::ffi::c_void;

use ash::vk;
use bytemuck::{Pod, Zeroable};
use vrcx_0_vr_overlay::{AtlasRegion, AvatarBitmap, DrawQuad, GlyphAtlasSnapshot, OverlayScene, QuadKind};

const MAX_FRAMES_IN_FLIGHT_INSTANCES: usize = 4096;
const DESCRIPTOR_POOL_MAX_SETS: u32 = 64;

/// WGSL shader source for all overlay 2D primitives, compiled to SPIR-V via `naga` at pipeline init.
pub const OVERLAY_2D_WGSL: &str = r#"
struct Push {
    viewport: vec2<f32>,
    scale: f32,
    is_srgb: f32,
};

var<immediate> push: Push;

@group(0) @binding(0) var alpha_atlas: texture_2d<f32>;
@group(0) @binding(1) var color_atlas: texture_2d<f32>;
@group(0) @binding(2) var image_tex: texture_2d<f32>;
@group(0) @binding(3) var atlas_sampler: sampler;
@group(0) @binding(4) var linear_sampler: sampler;

struct InstanceIn {
    @location(0) rect: vec4<f32>,
    @location(1) clip: vec4<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) params: vec4<f32>, // radius, border_width, clip_radius, kind
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local_px: vec2<f32>,
    @location(1) size_px: vec2<f32>,
    @location(2) world_px: vec2<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) clip_px: vec4<f32>,
    @location(6) params_px: vec4<f32>, // radius_px, border_px, clip_radius_px, kind
};

fn corner_from_index(idx: u32) -> vec2<f32> {
    if (idx == 0u) { return vec2<f32>(0.0, 0.0); }
    if (idx == 1u) { return vec2<f32>(1.0, 0.0); }
    if (idx == 2u) { return vec2<f32>(1.0, 1.0); }
    if (idx == 3u) { return vec2<f32>(0.0, 0.0); }
    if (idx == 4u) { return vec2<f32>(1.0, 1.0); }
    return vec2<f32>(0.0, 1.0);
}

@vertex
fn vs_main(@builtin(vertex_index) vidx: u32, inst: InstanceIn) -> VsOut {
    let corner = corner_from_index(vidx);
    let kind = inst.params.w;
    let expand = select(0.0, 1.5, kind < 1.5);
    let size_px = inst.rect.zw * push.scale;
    let origin_px = inst.rect.xy * push.scale;
    let local_px = corner * (size_px + vec2<f32>(expand * 2.0)) - vec2<f32>(expand);
    let world_px = origin_px + local_px;

    let ndc_x = (world_px.x / push.viewport.x) * 2.0 - 1.0;
    let ndc_y = (world_px.y / push.viewport.y) * 2.0 - 1.0;

    var out: VsOut;
    out.pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.local_px = local_px;
    out.size_px = size_px;
    out.world_px = world_px;
    out.uv = mix(inst.uv.xy, inst.uv.zw, corner);
    out.color = inst.color;
    out.clip_px = inst.clip * push.scale;
    out.params_px = vec4<f32>(
        inst.params.x * push.scale,
        inst.params.y * push.scale,
        inst.params.z * push.scale,
        kind,
    );
    return out;
}

fn srgb_channel_to_linear(c: f32) -> f32 {
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn maybe_srgb_to_linear(rgb: vec3<f32>) -> vec3<f32> {
    if (push.is_srgb > 0.5) {
        return vec3<f32>(
            srgb_channel_to_linear(rgb.r),
            srgb_channel_to_linear(rgb.g),
            srgb_channel_to_linear(rgb.b),
        );
    }
    return rgb;
}

fn sd_rounded_box(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - half_size + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn sd_star_24(p: vec2<f32>) -> f32 {
    var v: array<vec2<f32>, 10> = array<vec2<f32>, 10>(
        vec2<f32>(12.0, 2.0),
        vec2<f32>(15.09, 8.26),
        vec2<f32>(22.0, 9.27),
        vec2<f32>(17.0, 14.14),
        vec2<f32>(18.18, 21.0),
        vec2<f32>(12.0, 17.77),
        vec2<f32>(5.82, 21.0),
        vec2<f32>(7.0, 14.14),
        vec2<f32>(2.0, 9.27),
        vec2<f32>(8.91, 8.26),
    );
    var d_sq = dot(p - v[0], p - v[0]);
    var s = 1.0;
    var j = 9u;
    for (var i = 0u; i < 10u; i = i + 1u) {
        let a = v[i];
        let b = v[j];
        let e = b - a;
        let w = p - a;
        let proj = clamp(dot(w, e) / max(dot(e, e), 1e-6), 0.0, 1.0);
        let seg = w - e * proj;
        d_sq = min(d_sq, dot(seg, seg));
        let c0 = p.y >= a.y;
        let c1 = p.y < b.y;
        let c2 = e.x * w.y > e.y * w.x;
        if ((c0 && c1 && c2) || (!c0 && !c1 && !c2)) {
            s = -s;
        }
        j = i;
    }
    return s * sqrt(d_sq);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var clip_cov = 1.0;
    if (in.clip_px.z > 0.0 && in.clip_px.w > 0.0) {
        let ch = in.clip_px.zw * 0.5;
        let cp = in.world_px - (in.clip_px.xy + ch);
        let cd = sd_rounded_box(cp, ch, in.params_px.z);
        clip_cov = clamp(0.5 - cd, 0.0, 1.0);
        if (clip_cov <= 0.001) {
            discard;
        }
    }

    let kind = u32(in.params_px.w + 0.5);
    var rgb = in.color.rgb;
    var alpha = in.color.a;

    if (kind == 0u) {
        // RoundedRect (fill or inset stroke)
        let half_size = in.size_px * 0.5;
        let p = in.local_px - half_size;
        let outer_d = sd_rounded_box(p, half_size, in.params_px.x);
        let bw = in.params_px.y;
        var cov = 0.0;
        if (bw > 0.0) {
            let inner_half = max(half_size - vec2<f32>(bw), vec2<f32>(0.0));
            let inner_r = max(in.params_px.x - bw, 0.0);
            let inner_d = sd_rounded_box(p, inner_half, inner_r);
            cov = clamp(0.5 - outer_d, 0.0, 1.0) * clamp(0.5 + inner_d, 0.0, 1.0);
        } else {
            cov = clamp(0.5 - outer_d, 0.0, 1.0);
        }
        alpha = alpha * cov;
    } else if (kind == 1u) {
        // 5-point star in 24x24 viewBox
        let s = max(min(in.size_px.x, in.size_px.y), 1.0);
        let p = (in.local_px / s) * 24.0;
        let d = sd_star_24(p) * (s / 24.0);
        alpha = alpha * clamp(0.5 - d, 0.0, 1.0);
    } else if (kind == 2u) {
        // Monochrome alpha glyph
        let a = textureSampleLevel(alpha_atlas, atlas_sampler, in.uv, 0.0).r;
        alpha = alpha * a;
    } else if (kind == 3u) {
        // Straight RGBA color glyph
        let tex = textureSampleLevel(color_atlas, atlas_sampler, in.uv, 0.0);
        rgb = tex.rgb;
        alpha = tex.a * in.color.a;
    } else if (kind == 4u) {
        // Rounded/circle-clipped avatar image
        let tex = textureSampleLevel(image_tex, linear_sampler, in.uv, 0.0);
        rgb = tex.rgb;
        alpha = tex.a * in.color.a;
        if (in.params_px.x > 0.01) {
            let half_size = in.size_px * 0.5;
            let p = in.local_px - half_size;
            let d = sd_rounded_box(p, half_size, in.params_px.x);
            alpha = alpha * clamp(0.5 - d, 0.0, 1.0);
        }
    }

    alpha = alpha * clip_cov;
    if (alpha <= 0.001) {
        discard;
    }
    let out_rgb = maybe_srgb_to_linear(rgb);
    return vec4<f32>(out_rgb * alpha, alpha);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct QuadInstance {
    rect: [f32; 4],
    clip: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    params: [f32; 4],
}

impl QuadInstance {
    fn from_quad(quad: &DrawQuad) -> Self {
        Self {
            rect: [quad.rect.x, quad.rect.y, quad.rect.w, quad.rect.h],
            clip: [quad.clip.x, quad.clip.y, quad.clip.w, quad.clip.h],
            uv: quad.uv,
            color: [
                f32::from(quad.color.r) / 255.0,
                f32::from(quad.color.g) / 255.0,
                f32::from(quad.color.b) / 255.0,
                f32::from(quad.color.a) / 255.0,
            ],
            params: [
                quad.radius,
                quad.border_width,
                quad.clip_radius,
                quad.kind as u32 as f32,
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct PushConstants {
    viewport_w: f32,
    viewport_h: f32,
    scale: f32,
    is_srgb: f32,
}

/// Compile the overlay WGSL shader into validated Vulkan SPIR-V words via `naga`.
pub fn compile_overlay_shader_spirv() -> Result<Vec<u32>, String> {
    let module = naga::front::wgsl::parse_str(OVERLAY_2D_WGSL)
        .map_err(|error| format!("WGSL parse failed: {}", error.emit_to_string(OVERLAY_2D_WGSL)))?;
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    let info = validator
        .validate(&module)
        .map_err(|error| format!("WGSL validation failed: {error:?}"))?;
    let options = naga::back::spv::Options {
        lang_version: (1, 3),
        ..Default::default()
    };
    naga::back::spv::write_vec(&module, &info, &options, None)
        .map_err(|error| format!("SPIR-V codegen failed: {error:?}"))
}

fn is_srgb_format(format: vk::Format) -> bool {
    matches!(
        format,
        vk::Format::R8G8B8A8_SRGB | vk::Format::B8G8R8A8_SRGB | vk::Format::A8B8G8R8_SRGB_PACK32
    )
}

struct GpuBuffer {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    capacity: vk::DeviceSize,
    mapped: *mut c_void,
}

struct GpuTexture {
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    width: u32,
    height: u32,
}

struct FormatPipeline {
    render_pass: vk::RenderPass,
    pipeline: vk::Pipeline,
}

struct ImageTargetCache {
    image_view: vk::ImageView,
    framebuffer: vk::Framebuffer,
    format: vk::Format,
    width: u32,
    height: u32,
}

struct CachedAvatarTexture {
    fingerprint: (u32, u32, usize, u64),
    texture: GpuTexture,
    descriptor_set: vk::DescriptorSet,
}

pub struct VulkanOverlayRenderer {
    device: ash::Device,
    memory_properties: vk::PhysicalDeviceMemoryProperties,
    queue: vk::Queue,
    command_pool: vk::CommandPool,
    command_buffer: vk::CommandBuffer,
    fence: vk::Fence,

    shader_module: vk::ShaderModule,
    descriptor_set_layout: vk::DescriptorSetLayout,
    pipeline_layout: vk::PipelineLayout,
    descriptor_pool: vk::DescriptorPool,
    atlas_sampler: vk::Sampler,
    linear_sampler: vk::Sampler,

    format_pipelines: HashMap<vk::Format, FormatPipeline>,
    target_cache: HashMap<u64, ImageTargetCache>,

    instance_buffer: Option<GpuBuffer>,
    upload_staging: Option<GpuBuffer>,

    alpha_atlas: GpuTexture,
    color_atlas: GpuTexture,
    fallback_image: GpuTexture,
    fallback_descriptor_set: vk::DescriptorSet,
    avatar_cache: HashMap<u32, CachedAvatarTexture>,

    atlas_generation: u64,
    uploaded_alpha_count: usize,
    uploaded_color_count: usize,
}

unsafe impl Send for VulkanOverlayRenderer {}

impl VulkanOverlayRenderer {
    pub fn new(
        instance: &ash::Instance,
        physical_device: vk::PhysicalDevice,
        device: ash::Device,
        queue: vk::Queue,
        queue_family_index: u32,
    ) -> Result<Self, String> {
        let memory_properties =
            unsafe { instance.get_physical_device_memory_properties(physical_device) };
        let spirv = compile_overlay_shader_spirv()?;

        let command_pool = unsafe {
            device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                    .queue_family_index(queue_family_index),
                None,
            )
        }
        .map_err(|error| format!("vkCreateCommandPool failed: {error}"))?;

        let command_buffer = unsafe {
            device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(command_pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )
        }
        .map_err(|error| format!("vkAllocateCommandBuffers failed: {error}"))?[0];

        let fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }
            .map_err(|error| format!("vkCreateFence failed: {error}"))?;

        let shader_module = unsafe {
            device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spirv), None)
        }
        .map_err(|error| format!("vkCreateShaderModule failed: {error}"))?;

        let bindings = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(1)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(2)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(3)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(4)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        ];
        let descriptor_set_layout = unsafe {
            device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )
        }
        .map_err(|error| format!("vkCreateDescriptorSetLayout failed: {error}"))?;

        let push_ranges = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
            .offset(0)
            .size(std::mem::size_of::<PushConstants>() as u32)];
        let set_layouts = [descriptor_set_layout];
        let pipeline_layout = unsafe {
            device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&set_layouts)
                    .push_constant_ranges(&push_ranges),
                None,
            )
        }
        .map_err(|error| format!("vkCreatePipelineLayout failed: {error}"))?;

        let pool_sizes = [
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(DESCRIPTOR_POOL_MAX_SETS * 3),
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::SAMPLER)
                .descriptor_count(DESCRIPTOR_POOL_MAX_SETS * 2),
        ];
        let descriptor_pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .flags(vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET)
                    .max_sets(DESCRIPTOR_POOL_MAX_SETS)
                    .pool_sizes(&pool_sizes),
                None,
            )
        }
        .map_err(|error| format!("vkCreateDescriptorPool failed: {error}"))?;

        let atlas_sampler = create_sampler(&device, vk::Filter::NEAREST)?;
        let linear_sampler = create_sampler(&device, vk::Filter::LINEAR)?;

        let alpha_atlas = create_texture(
            &device,
            &memory_properties,
            512,
            512,
            vk::Format::R8_UNORM,
        )?;
        let color_atlas = create_texture(
            &device,
            &memory_properties,
            256,
            256,
            vk::Format::R8G8B8A8_UNORM,
        )?;
        let fallback_image = create_texture(
            &device,
            &memory_properties,
            1,
            1,
            vk::Format::R8G8B8A8_UNORM,
        )?;

        let fallback_descriptor_set = allocate_descriptor_set(
            &device,
            descriptor_pool,
            descriptor_set_layout,
        )?;
        write_descriptor_set(
            &device,
            fallback_descriptor_set,
            alpha_atlas.view,
            color_atlas.view,
            fallback_image.view,
            atlas_sampler,
            linear_sampler,
        );

        let mut renderer = Self {
            device,
            memory_properties,
            queue,
            command_pool,
            command_buffer,
            fence,
            shader_module,
            descriptor_set_layout,
            pipeline_layout,
            descriptor_pool,
            atlas_sampler,
            linear_sampler,
            format_pipelines: HashMap::new(),
            target_cache: HashMap::new(),
            instance_buffer: None,
            upload_staging: None,
            alpha_atlas,
            color_atlas,
            fallback_image,
            fallback_descriptor_set,
            avatar_cache: HashMap::new(),
            atlas_generation: 0,
            uploaded_alpha_count: 0,
            uploaded_color_count: 0,
        };
        renderer.initialize_empty_textures()?;
        Ok(renderer)
    }

    pub fn invalidate_target(&mut self, image: vk::Image) {
        let key = vk::Handle::as_raw(image);
        if let Some(cached) = self.target_cache.remove(&key) {
            unsafe {
                self.device.destroy_framebuffer(cached.framebuffer, None);
                self.device.destroy_image_view(cached.image_view, None);
            }
        }
    }

    /// Clear all cached target image views/framebuffers (e.g. before swapchain recreation).
    pub fn clear_target_cache(&mut self) {
        for (_, cached) in self.target_cache.drain() {
            unsafe {
                self.device.destroy_framebuffer(cached.framebuffer, None);
                self.device.destroy_image_view(cached.image_view, None);
            }
        }
    }

    /// Render an `OverlayScene` directly into `target_image` on the GPU.
    ///
    /// Transitions `target_image` from `initial_layout` → `COLOR_ATTACHMENT_OPTIMAL` for rendering,
    /// and then to `final_layout` after the render pass.
    #[allow(clippy::too_many_arguments)]
    pub fn render_to_image(
        &mut self,
        target_image: vk::Image,
        format: vk::Format,
        width: u32,
        height: u32,
        initial_layout: vk::ImageLayout,
        final_layout: vk::ImageLayout,
        scene: &OverlayScene,
        wait_semaphore: Option<vk::Semaphore>,
        signal_semaphore: Option<vk::Semaphore>,
    ) -> Result<(), String> {
        if width == 0 || height == 0 {
            return Ok(());
        }

        self.sync_atlases(&scene.atlas)?;
        let image_sets = self.sync_avatar_images(&scene.images)?;
        self.ensure_format_pipeline(format)?;
        self.ensure_target_framebuffer(target_image, format, width, height)?;

        let instances: Vec<QuadInstance> = scene.quads.iter().map(QuadInstance::from_quad).collect();
        let instance_bytes = bytemuck::cast_slice(&instances);
        if !instance_bytes.is_empty() {
            self.ensure_instance_buffer(instance_bytes.len() as vk::DeviceSize)?;
            let buf = self.instance_buffer.as_ref().unwrap();
            unsafe {
                std::ptr::copy_nonoverlapping(
                    instance_bytes.as_ptr(),
                    buf.mapped.cast::<u8>(),
                    instance_bytes.len(),
                );
            }
        }

        let format_pipeline = self
            .format_pipelines
            .get(&format)
            .ok_or_else(|| "missing format pipeline".to_string())?;
        let target_key = vk::Handle::as_raw(target_image);
        let framebuffer = self
            .target_cache
            .get(&target_key)
            .ok_or_else(|| "missing target framebuffer".to_string())?
            .framebuffer;

        let device = &self.device;
        unsafe {
            device
                .reset_command_buffer(self.command_buffer, vk::CommandBufferResetFlags::empty())
                .map_err(|error| format!("vkResetCommandBuffer failed: {error}"))?;
            device
                .begin_command_buffer(
                    self.command_buffer,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .map_err(|error| format!("vkBeginCommandBuffer failed: {error}"))?;

            let subresource_range = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(0)
                .level_count(1)
                .base_array_layer(0)
                .layer_count(1);

            if initial_layout != vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL {
                let to_color = vk::ImageMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::empty())
                    .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                    .old_layout(initial_layout)
                    .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(target_image)
                    .subresource_range(subresource_range);
                device.cmd_pipeline_barrier(
                    self.command_buffer,
                    vk::PipelineStageFlags::TOP_OF_PIPE,
                    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[to_color],
                );
            }

            let clear_values = [vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [0.0, 0.0, 0.0, 0.0],
                },
            }];
            let rp_begin = vk::RenderPassBeginInfo::default()
                .render_pass(format_pipeline.render_pass)
                .framebuffer(framebuffer)
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: vk::Extent2D { width, height },
                })
                .clear_values(&clear_values);
            device.cmd_begin_render_pass(
                self.command_buffer,
                &rp_begin,
                vk::SubpassContents::INLINE,
            );

            if !instances.is_empty() {
                device.cmd_bind_pipeline(
                    self.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    format_pipeline.pipeline,
                );
                let viewport = vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: width as f32,
                    height: height as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                };
                let scissor = vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: vk::Extent2D { width, height },
                };
                device.cmd_set_viewport(self.command_buffer, 0, &[viewport]);
                device.cmd_set_scissor(self.command_buffer, 0, &[scissor]);

                let scale = if scene.scale.is_finite() && scene.scale > 0.0 {
                    scene.scale
                } else {
                    1.0
                };
                let push = PushConstants {
                    viewport_w: width as f32,
                    viewport_h: height as f32,
                    scale,
                    is_srgb: if is_srgb_format(format) { 1.0 } else { 0.0 },
                };
                device.cmd_push_constants(
                    self.command_buffer,
                    self.pipeline_layout,
                    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    0,
                    bytemuck::bytes_of(&push),
                );

                let vb = self.instance_buffer.as_ref().unwrap().buffer;
                device.cmd_bind_vertex_buffers(self.command_buffer, 0, &[vb], &[0]);

                let mut start = 0usize;
                let mut current_set = self.descriptor_set_for_quad(
                    &scene.quads[0],
                    &image_sets,
                );
                for i in 1..=scene.quads.len() {
                    let next_set = if i < scene.quads.len() {
                        Some(self.descriptor_set_for_quad(&scene.quads[i], &image_sets))
                    } else {
                        None
                    };
                    if next_set != Some(current_set) {
                        device.cmd_bind_descriptor_sets(
                            self.command_buffer,
                            vk::PipelineBindPoint::GRAPHICS,
                            self.pipeline_layout,
                            0,
                            &[current_set],
                            &[],
                        );
                        device.cmd_draw(
                            self.command_buffer,
                            6,
                            (i - start) as u32,
                            0,
                            start as u32,
                        );
                        start = i;
                        if let Some(set) = next_set {
                            current_set = set;
                        }
                    }
                }
            }

            device.cmd_end_render_pass(self.command_buffer);

            if final_layout != vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL {
                let to_final = vk::ImageMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                    .dst_access_mask(final_access_mask(final_layout))
                    .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .new_layout(final_layout)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(target_image)
                    .subresource_range(subresource_range);
                device.cmd_pipeline_barrier(
                    self.command_buffer,
                    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                    final_stage_mask(final_layout),
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[to_final],
                );
            }

            device
                .end_command_buffer(self.command_buffer)
                .map_err(|error| format!("vkEndCommandBuffer failed: {error}"))?;

            let wait_sems: Vec<vk::Semaphore> = wait_semaphore.into_iter().collect();
            let wait_stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let signal_sems: Vec<vk::Semaphore> = signal_semaphore.into_iter().collect();
            let command_buffers = [self.command_buffer];
            let mut submit = vk::SubmitInfo::default().command_buffers(&command_buffers);
            if !wait_sems.is_empty() {
                submit = submit
                    .wait_semaphores(&wait_sems)
                    .wait_dst_stage_mask(&wait_stages);
            }
            if !signal_sems.is_empty() {
                submit = submit.signal_semaphores(&signal_sems);
            }

            device
                .queue_submit(self.queue, &[submit], self.fence)
                .map_err(|error| format!("vkQueueSubmit failed: {error}"))?;
            let wait_result = device.wait_for_fences(&[self.fence], true, 2_000_000_000);
            let reset_result = device.reset_fences(&[self.fence]);
            wait_result.map_err(|error| format!("vkWaitForFences failed: {error}"))?;
            reset_result.map_err(|error| format!("vkResetFences failed: {error}"))?;
        }

        Ok(())
    }

    fn descriptor_set_for_quad(
        &self,
        quad: &DrawQuad,
        image_sets: &[vk::DescriptorSet],
    ) -> vk::DescriptorSet {
        if quad.kind == QuadKind::Image {
            if let Some(set) = image_sets.get(quad.image_index as usize) {
                return *set;
            }
        }
        self.fallback_descriptor_set
    }

    fn initialize_empty_textures(&mut self) -> Result<(), String> {
        let zeros_alpha = vec![0u8; 4];
        let (alpha_img, alpha_w, alpha_h) = (
            self.alpha_atlas.image,
            self.alpha_atlas.width,
            self.alpha_atlas.height,
        );
        self.upload_regions_to_texture(
            &alpha_img,
            alpha_w,
            alpha_h,
            vk::Format::R8_UNORM,
            &[],
            true,
        )?;
        let (color_img, color_w, color_h) = (
            self.color_atlas.image,
            self.color_atlas.width,
            self.color_atlas.height,
        );
        self.upload_regions_to_texture(
            &color_img,
            color_w,
            color_h,
            vk::Format::R8G8B8A8_UNORM,
            &[],
            true,
        )?;
        let pixel = AtlasRegion {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
            data: std::sync::Arc::from(zeros_alpha),
        };
        let fallback_img = self.fallback_image.image;
        self.upload_regions_to_texture(
            &fallback_img,
            1,
            1,
            vk::Format::R8G8B8A8_UNORM,
            &[pixel],
            true,
        )?;
        Ok(())
    }

    fn sync_atlases(&mut self, snapshot: &GlyphAtlasSnapshot) -> Result<(), String> {
        let mut need_rewrite_descriptors = false;
        let reset = self.atlas_generation != snapshot.generation;
        if reset {
            self.atlas_generation = snapshot.generation;
            self.uploaded_alpha_count = 0;
            self.uploaded_color_count = 0;
        }

        let (aw, ah) = snapshot.alpha_size;
        let alpha_resized = aw != self.alpha_atlas.width || ah != self.alpha_atlas.height;
        if alpha_resized {
            let new_tex = create_texture(
                &self.device,
                &self.memory_properties,
                aw.max(1),
                ah.max(1),
                vk::Format::R8_UNORM,
            )?;
            let old = std::mem::replace(&mut self.alpha_atlas, new_tex);
            destroy_texture(&self.device, old);
            self.uploaded_alpha_count = 0;
            need_rewrite_descriptors = true;
        }

        let (cw, ch) = snapshot.color_size;
        let color_resized = cw != self.color_atlas.width || ch != self.color_atlas.height;
        if color_resized {
            let new_tex = create_texture(
                &self.device,
                &self.memory_properties,
                cw.max(1),
                ch.max(1),
                vk::Format::R8G8B8A8_UNORM,
            )?;
            let old = std::mem::replace(&mut self.color_atlas, new_tex);
            destroy_texture(&self.device, old);
            self.uploaded_color_count = 0;
            need_rewrite_descriptors = true;
        }

        if need_rewrite_descriptors {
            self.rewrite_all_descriptors();
        }

        if self.uploaded_alpha_count > snapshot.alpha_regions.len() {
            self.uploaded_alpha_count = 0;
        }
        if self.uploaded_alpha_count < snapshot.alpha_regions.len() || alpha_resized || reset {
            let start = self.uploaded_alpha_count;
            let regions = &snapshot.alpha_regions[start..];
            if !regions.is_empty() || alpha_resized || reset {
                let (alpha_img, alpha_w, alpha_h) = (
                    self.alpha_atlas.image,
                    self.alpha_atlas.width,
                    self.alpha_atlas.height,
                );
                self.upload_regions_to_texture(
                    &alpha_img,
                    alpha_w,
                    alpha_h,
                    vk::Format::R8_UNORM,
                    regions,
                    alpha_resized || reset,
                )?;
            }
            self.uploaded_alpha_count = snapshot.alpha_regions.len();
        }

        if self.uploaded_color_count > snapshot.color_regions.len() {
            self.uploaded_color_count = 0;
        }
        if self.uploaded_color_count < snapshot.color_regions.len() || color_resized || reset {
            let start = self.uploaded_color_count;
            let regions = &snapshot.color_regions[start..];
            if !regions.is_empty() || color_resized || reset {
                let (color_img, color_w, color_h) = (
                    self.color_atlas.image,
                    self.color_atlas.width,
                    self.color_atlas.height,
                );
                self.upload_regions_to_texture(
                    &color_img,
                    color_w,
                    color_h,
                    vk::Format::R8G8B8A8_UNORM,
                    regions,
                    color_resized || reset,
                )?;
            }
            self.uploaded_color_count = snapshot.color_regions.len();
        }

        Ok(())
    }

    fn rewrite_all_descriptors(&self) {
        write_descriptor_set(
            &self.device,
            self.fallback_descriptor_set,
            self.alpha_atlas.view,
            self.color_atlas.view,
            self.fallback_image.view,
            self.atlas_sampler,
            self.linear_sampler,
        );
        for cached in self.avatar_cache.values() {
            write_descriptor_set(
                &self.device,
                cached.descriptor_set,
                self.alpha_atlas.view,
                self.color_atlas.view,
                cached.texture.view,
                self.atlas_sampler,
                self.linear_sampler,
            );
        }
    }

    fn sync_avatar_images(
        &mut self,
        images: &[AvatarBitmap],
    ) -> Result<Vec<vk::DescriptorSet>, String> {
        let mut sets = Vec::with_capacity(images.len());
        for (idx, avatar) in images.iter().enumerate() {
            let expected = avatar
                .width
                .checked_mul(avatar.height)
                .and_then(|p| p.checked_mul(4))
                .map(|b| b as usize);
            if avatar.width == 0 || avatar.height == 0 || expected != Some(avatar.rgba.len()) {
                sets.push(self.fallback_descriptor_set);
                continue;
            }
            let fp = avatar_fingerprint(avatar);
            let slot = idx as u32;
            let needs_upload = self
                .avatar_cache
                .get(&slot)
                .is_none_or(|c| c.fingerprint != fp);
            if needs_upload {
                let tex = create_texture(
                    &self.device,
                    &self.memory_properties,
                    avatar.width,
                    avatar.height,
                    vk::Format::R8G8B8A8_UNORM,
                )?;
                let region = AtlasRegion {
                    x: 0,
                    y: 0,
                    width: avatar.width,
                    height: avatar.height,
                    data: std::sync::Arc::from(avatar.rgba.clone()),
                };
                self.upload_regions_to_texture(
                    &tex.image,
                    avatar.width,
                    avatar.height,
                    vk::Format::R8G8B8A8_UNORM,
                    &[region],
                    true,
                )?;
                if let Some(old) = self.avatar_cache.remove(&slot) {
                    destroy_texture(&self.device, old.texture);
                    unsafe {
                        let _ = self
                            .device
                            .free_descriptor_sets(self.descriptor_pool, &[old.descriptor_set]);
                    }
                }
                let descriptor_set = allocate_descriptor_set(
                    &self.device,
                    self.descriptor_pool,
                    self.descriptor_set_layout,
                )?;
                write_descriptor_set(
                    &self.device,
                    descriptor_set,
                    self.alpha_atlas.view,
                    self.color_atlas.view,
                    tex.view,
                    self.atlas_sampler,
                    self.linear_sampler,
                );
                self.avatar_cache.insert(
                    slot,
                    CachedAvatarTexture {
                        fingerprint: fp,
                        texture: tex,
                        descriptor_set,
                    },
                );
            }
            sets.push(self.avatar_cache[&slot].descriptor_set);
        }
        Ok(sets)
    }

    fn upload_regions_to_texture(
        &mut self,
        image: &vk::Image,
        _tex_w: u32,
        _tex_h: u32,
        _format: vk::Format,
        regions: &[AtlasRegion],
        from_undefined: bool,
    ) -> Result<(), String> {
        let total_bytes: usize = regions.iter().map(|r| r.data.len()).sum();
        if total_bytes > 0 {
            self.ensure_upload_staging(total_bytes as vk::DeviceSize)?;
            let staging = self.upload_staging.as_ref().unwrap();
            let mut offset = 0usize;
            for region in regions {
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        region.data.as_ptr(),
                        staging.mapped.cast::<u8>().add(offset),
                        region.data.len(),
                    );
                }
                offset += region.data.len();
            }
        }

        let device = &self.device;
        unsafe {
            device
                .reset_command_buffer(self.command_buffer, vk::CommandBufferResetFlags::empty())
                .map_err(|error| format!("vkResetCommandBuffer failed: {error}"))?;
            device
                .begin_command_buffer(
                    self.command_buffer,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .map_err(|error| format!("vkBeginCommandBuffer failed: {error}"))?;

            let subresource_range = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(0)
                .level_count(1)
                .base_array_layer(0)
                .layer_count(1);
            let old_layout = if from_undefined {
                vk::ImageLayout::UNDEFINED
            } else {
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
            };
            let to_dst = vk::ImageMemoryBarrier::default()
                .src_access_mask(if from_undefined {
                    vk::AccessFlags::empty()
                } else {
                    vk::AccessFlags::SHADER_READ
                })
                .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .old_layout(old_layout)
                .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(*image)
                .subresource_range(subresource_range);
            device.cmd_pipeline_barrier(
                self.command_buffer,
                if from_undefined {
                    vk::PipelineStageFlags::TOP_OF_PIPE
                } else {
                    vk::PipelineStageFlags::FRAGMENT_SHADER
                },
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_dst],
            );

            if total_bytes > 0 {
                let staging_buf = self.upload_staging.as_ref().unwrap().buffer;
                let mut offset = 0u64;
                let mut copies = Vec::with_capacity(regions.len());
                for region in regions {
                    if region.width == 0 || region.height == 0 {
                        continue;
                    }
                    copies.push(
                        vk::BufferImageCopy::default()
                            .buffer_offset(offset)
                            .image_subresource(
                                vk::ImageSubresourceLayers::default()
                                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                                    .mip_level(0)
                                    .base_array_layer(0)
                                    .layer_count(1),
                            )
                            .image_offset(vk::Offset3D {
                                x: region.x as i32,
                                y: region.y as i32,
                                z: 0,
                            })
                            .image_extent(vk::Extent3D {
                                width: region.width,
                                height: region.height,
                                depth: 1,
                            }),
                    );
                    offset += region.data.len() as u64;
                }
                if !copies.is_empty() {
                    device.cmd_copy_buffer_to_image(
                        self.command_buffer,
                        staging_buf,
                        *image,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        &copies,
                    );
                }
            }

            let to_read = vk::ImageMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::SHADER_READ)
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(*image)
                .subresource_range(subresource_range);
            device.cmd_pipeline_barrier(
                self.command_buffer,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_read],
            );

            device
                .end_command_buffer(self.command_buffer)
                .map_err(|error| format!("vkEndCommandBuffer failed: {error}"))?;

            let command_buffers = [self.command_buffer];
            let submit = vk::SubmitInfo::default().command_buffers(&command_buffers);
            device
                .queue_submit(self.queue, &[submit], self.fence)
                .map_err(|error| format!("vkQueueSubmit (upload) failed: {error}"))?;
            let wait_result = device.wait_for_fences(&[self.fence], true, 2_000_000_000);
            let reset_result = device.reset_fences(&[self.fence]);
            wait_result.map_err(|error| format!("vkWaitForFences failed: {error}"))?;
            reset_result.map_err(|error| format!("vkResetFences failed: {error}"))?;
        }
        Ok(())
    }

    fn ensure_instance_buffer(&mut self, byte_len: vk::DeviceSize) -> Result<(), String> {
        if self
            .instance_buffer
            .as_ref()
            .is_some_and(|b| b.capacity >= byte_len)
        {
            return Ok(());
        }
        if let Some(old) = self.instance_buffer.take() {
            destroy_buffer(&self.device, old);
        }
        let capacity = byte_len
            .next_power_of_two()
            .max((MAX_FRAMES_IN_FLIGHT_INSTANCES * std::mem::size_of::<QuadInstance>()) as u64);
        self.instance_buffer = Some(create_host_buffer(
            &self.device,
            &self.memory_properties,
            capacity,
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?);
        Ok(())
    }

    fn ensure_upload_staging(&mut self, byte_len: vk::DeviceSize) -> Result<(), String> {
        if self
            .upload_staging
            .as_ref()
            .is_some_and(|b| b.capacity >= byte_len)
        {
            return Ok(());
        }
        if let Some(old) = self.upload_staging.take() {
            destroy_buffer(&self.device, old);
        }
        let capacity = byte_len.next_power_of_two().max(64 * 1024);
        self.upload_staging = Some(create_host_buffer(
            &self.device,
            &self.memory_properties,
            capacity,
            vk::BufferUsageFlags::TRANSFER_SRC,
        )?);
        Ok(())
    }

    fn ensure_format_pipeline(&mut self, format: vk::Format) -> Result<(), String> {
        if self.format_pipelines.contains_key(&format) {
            return Ok(());
        }

        let attachment = vk::AttachmentDescription::default()
            .format(format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .final_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        let color_ref = vk::AttachmentReference::default()
            .attachment(0)
            .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        let subpass = vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(std::slice::from_ref(&color_ref));
        let dependency = vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);
        let render_pass = unsafe {
            self.device.create_render_pass(
                &vk::RenderPassCreateInfo::default()
                    .attachments(std::slice::from_ref(&attachment))
                    .subpasses(std::slice::from_ref(&subpass))
                    .dependencies(std::slice::from_ref(&dependency)),
                None,
            )
        }
        .map_err(|error| format!("vkCreateRenderPass failed: {error}"))?;

        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(self.shader_module)
                .name(c"vs_main"),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(self.shader_module)
                .name(c"fs_main"),
        ];

        let binding_desc = [vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(std::mem::size_of::<QuadInstance>() as u32)
            .input_rate(vk::VertexInputRate::INSTANCE)];
        let attr_descs = [
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(0)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(1)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(16),
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(2)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(32),
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(3)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(48),
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(4)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(64),
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&binding_desc)
            .vertex_attribute_descriptions(&attr_descs);
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let rasterizer = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let multisampling = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let color_blend_attachment = vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::ONE)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA);
        let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(std::slice::from_ref(&color_blend_attachment));
        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic_state =
            vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);

        let create_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport_state)
            .rasterization_state(&rasterizer)
            .multisample_state(&multisampling)
            .color_blend_state(&color_blend)
            .dynamic_state(&dynamic_state)
            .layout(self.pipeline_layout)
            .render_pass(render_pass)
            .subpass(0);

        let pipelines = unsafe {
            self.device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[create_info], None)
        }
        .map_err(|(_, error)| {
            unsafe { self.device.destroy_render_pass(render_pass, None) };
            format!("vkCreateGraphicsPipelines failed: {error}")
        })?;
        self.format_pipelines.insert(
            format,
            FormatPipeline {
                render_pass,
                pipeline: pipelines[0],
            },
        );
        Ok(())
    }

    fn ensure_target_framebuffer(
        &mut self,
        image: vk::Image,
        format: vk::Format,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let key = vk::Handle::as_raw(image);
        if let Some(existing) = self.target_cache.get(&key) {
            if existing.format == format && existing.width == width && existing.height == height {
                return Ok(());
            }
            self.invalidate_target(image);
        }
        let render_pass = self
            .format_pipelines
            .get(&format)
            .ok_or_else(|| "missing render pass for target format".to_string())?
            .render_pass;
        let image_view = unsafe {
            self.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .base_mip_level(0)
                            .level_count(1)
                            .base_array_layer(0)
                            .layer_count(1),
                    ),
                None,
            )
        }
        .map_err(|error| format!("vkCreateImageView (target) failed: {error}"))?;
        let attachments = [image_view];
        let framebuffer = unsafe {
            self.device.create_framebuffer(
                &vk::FramebufferCreateInfo::default()
                    .render_pass(render_pass)
                    .attachments(&attachments)
                    .width(width)
                    .height(height)
                    .layers(1),
                None,
            )
        }
        .map_err(|error| {
            unsafe { self.device.destroy_image_view(image_view, None) };
            format!("vkCreateFramebuffer failed: {error}")
        })?;
        self.target_cache.insert(
            key,
            ImageTargetCache {
                image_view,
                framebuffer,
                format,
                width,
                height,
            },
        );
        Ok(())
    }
}

impl Drop for VulkanOverlayRenderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
        }
        self.clear_target_cache();
        for (_, fp) in self.format_pipelines.drain() {
            unsafe {
                self.device.destroy_pipeline(fp.pipeline, None);
                self.device.destroy_render_pass(fp.render_pass, None);
            }
        }
        if let Some(buf) = self.instance_buffer.take() {
            destroy_buffer(&self.device, buf);
        }
        if let Some(buf) = self.upload_staging.take() {
            destroy_buffer(&self.device, buf);
        }
        for (_, cached) in self.avatar_cache.drain() {
            destroy_texture(&self.device, cached.texture);
        }
        let alpha = std::mem::replace(
            &mut self.alpha_atlas,
            GpuTexture {
                image: vk::Image::null(),
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
                width: 0,
                height: 0,
            },
        );
        destroy_texture(&self.device, alpha);
        let color = std::mem::replace(
            &mut self.color_atlas,
            GpuTexture {
                image: vk::Image::null(),
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
                width: 0,
                height: 0,
            },
        );
        destroy_texture(&self.device, color);
        let fb = std::mem::replace(
            &mut self.fallback_image,
            GpuTexture {
                image: vk::Image::null(),
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
                width: 0,
                height: 0,
            },
        );
        destroy_texture(&self.device, fb);
        unsafe {
            self.device.destroy_sampler(self.atlas_sampler, None);
            self.device.destroy_sampler(self.linear_sampler, None);
            self.device
                .destroy_descriptor_pool(self.descriptor_pool, None);
            self.device
                .destroy_pipeline_layout(self.pipeline_layout, None);
            self.device
                .destroy_descriptor_set_layout(self.descriptor_set_layout, None);
            self.device.destroy_shader_module(self.shader_module, None);
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.command_pool, None);
        }
    }
}

fn final_access_mask(layout: vk::ImageLayout) -> vk::AccessFlags {
    match layout {
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL => vk::AccessFlags::TRANSFER_READ,
        vk::ImageLayout::PRESENT_SRC_KHR => vk::AccessFlags::empty(),
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL => vk::AccessFlags::SHADER_READ,
        _ => vk::AccessFlags::MEMORY_READ,
    }
}

fn final_stage_mask(layout: vk::ImageLayout) -> vk::PipelineStageFlags {
    match layout {
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL => vk::PipelineStageFlags::TRANSFER,
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL => vk::PipelineStageFlags::FRAGMENT_SHADER,
        _ => vk::PipelineStageFlags::BOTTOM_OF_PIPE,
    }
}

fn avatar_fingerprint(avatar: &AvatarBitmap) -> (u32, u32, usize, u64) {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    avatar.rgba.hash(&mut h);
    (avatar.width, avatar.height, avatar.rgba.len(), h.finish())
}

fn find_memory_type(
    props: &vk::PhysicalDeviceMemoryProperties,
    type_bits: u32,
    required: vk::MemoryPropertyFlags,
) -> Option<u32> {
    (0..props.memory_type_count).find(|&i| {
        type_bits & (1 << i) != 0
            && props.memory_types[i as usize]
                .property_flags
                .contains(required)
    })
}

fn create_host_buffer(
    device: &ash::Device,
    mem_props: &vk::PhysicalDeviceMemoryProperties,
    capacity: vk::DeviceSize,
    usage: vk::BufferUsageFlags,
) -> Result<GpuBuffer, String> {
    let buffer = unsafe {
        device.create_buffer(
            &vk::BufferCreateInfo::default()
                .size(capacity)
                .usage(usage)
                .sharing_mode(vk::SharingMode::EXCLUSIVE),
            None,
        )
    }
    .map_err(|error| format!("vkCreateBuffer failed: {error}"))?;
    let reqs = unsafe { device.get_buffer_memory_requirements(buffer) };
    let mem_type = find_memory_type(
        mem_props,
        reqs.memory_type_bits,
        vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
    )
    .ok_or_else(|| {
        unsafe { device.destroy_buffer(buffer, None) };
        "no host-visible memory type".to_string()
    })?;
    let memory = unsafe {
        device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(reqs.size)
                .memory_type_index(mem_type),
            None,
        )
    }
    .map_err(|error| {
        unsafe { device.destroy_buffer(buffer, None) };
        format!("vkAllocateMemory failed: {error}")
    })?;
    let mapped = unsafe {
        device
            .bind_buffer_memory(buffer, memory, 0)
            .and_then(|()| device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()))
    }
    .map_err(|error| {
        unsafe {
            device.destroy_buffer(buffer, None);
            device.free_memory(memory, None);
        }
        format!("vkBindBufferMemory/map failed: {error}")
    })?;
    Ok(GpuBuffer {
        buffer,
        memory,
        capacity,
        mapped,
    })
}

fn destroy_buffer(device: &ash::Device, buf: GpuBuffer) {
    unsafe {
        device.unmap_memory(buf.memory);
        device.destroy_buffer(buf.buffer, None);
        device.free_memory(buf.memory, None);
    }
}

fn create_texture(
    device: &ash::Device,
    mem_props: &vk::PhysicalDeviceMemoryProperties,
    width: u32,
    height: u32,
    format: vk::Format,
) -> Result<GpuTexture, String> {
    let image = unsafe {
        device.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D {
                    width,
                    height,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED)
                .sharing_mode(vk::SharingMode::EXCLUSIVE)
                .initial_layout(vk::ImageLayout::UNDEFINED),
            None,
        )
    }
    .map_err(|error| format!("vkCreateImage (texture) failed: {error}"))?;
    let reqs = unsafe { device.get_image_memory_requirements(image) };
    let mem_type = find_memory_type(
        mem_props,
        reqs.memory_type_bits,
        vk::MemoryPropertyFlags::DEVICE_LOCAL,
    )
    .or_else(|| find_memory_type(mem_props, reqs.memory_type_bits, vk::MemoryPropertyFlags::empty()))
    .ok_or_else(|| {
        unsafe { device.destroy_image(image, None) };
        "no suitable memory type for texture".to_string()
    })?;
    let memory = unsafe {
        device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(reqs.size)
                .memory_type_index(mem_type),
            None,
        )
    }
    .map_err(|error| {
        unsafe { device.destroy_image(image, None) };
        format!("vkAllocateMemory (texture) failed: {error}")
    })?;
    if let Err(error) = unsafe { device.bind_image_memory(image, memory, 0) } {
        unsafe {
            device.destroy_image(image, None);
            device.free_memory(memory, None);
        }
        return Err(format!("vkBindImageMemory (texture) failed: {error}"));
    }
    let view = unsafe {
        device.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .base_mip_level(0)
                        .level_count(1)
                        .base_array_layer(0)
                        .layer_count(1),
                ),
            None,
        )
    }
    .map_err(|error| {
        unsafe {
            device.destroy_image(image, None);
            device.free_memory(memory, None);
        }
        format!("vkCreateImageView (texture) failed: {error}")
    })?;
    Ok(GpuTexture {
        image,
        memory,
        view,
        width,
        height,
    })
}

fn destroy_texture(device: &ash::Device, tex: GpuTexture) {
    if tex.image == vk::Image::null() {
        return;
    }
    unsafe {
        device.destroy_image_view(tex.view, None);
        device.destroy_image(tex.image, None);
        device.free_memory(tex.memory, None);
    }
}

fn create_sampler(device: &ash::Device, filter: vk::Filter) -> Result<vk::Sampler, String> {
    unsafe {
        device.create_sampler(
            &vk::SamplerCreateInfo::default()
                .mag_filter(filter)
                .min_filter(filter)
                .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
            None,
        )
    }
    .map_err(|error| format!("vkCreateSampler failed: {error}"))
}

fn allocate_descriptor_set(
    device: &ash::Device,
    pool: vk::DescriptorPool,
    layout: vk::DescriptorSetLayout,
) -> Result<vk::DescriptorSet, String> {
    let layouts = [layout];
    unsafe {
        device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(pool)
                .set_layouts(&layouts),
        )
    }
    .map(|sets| sets[0])
    .map_err(|error| format!("vkAllocateDescriptorSets failed: {error}"))
}

fn write_descriptor_set(
    device: &ash::Device,
    set: vk::DescriptorSet,
    alpha_view: vk::ImageView,
    color_view: vk::ImageView,
    image_view: vk::ImageView,
    atlas_sampler: vk::Sampler,
    linear_sampler: vk::Sampler,
) {
    let alpha_info = [vk::DescriptorImageInfo::default()
        .image_view(alpha_view)
        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
    let color_info = [vk::DescriptorImageInfo::default()
        .image_view(color_view)
        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
    let image_info = [vk::DescriptorImageInfo::default()
        .image_view(image_view)
        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
    let atlas_sampler_info = [vk::DescriptorImageInfo::default().sampler(atlas_sampler)];
    let linear_sampler_info = [vk::DescriptorImageInfo::default().sampler(linear_sampler)];
    let writes = [
        vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
            .image_info(&alpha_info),
        vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(1)
            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
            .image_info(&color_info),
        vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(2)
            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
            .image_info(&image_info),
        vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(3)
            .descriptor_type(vk::DescriptorType::SAMPLER)
            .image_info(&atlas_sampler_info),
        vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(4)
            .descriptor_type(vk::DescriptorType::SAMPLER)
            .image_info(&linear_sampler_info),
    ];
    unsafe { device.update_descriptor_sets(&writes, &[]) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_shader_compiles_to_valid_spirv() {
        let spirv = compile_overlay_shader_spirv().expect("WGSL should compile to SPIR-V");
        assert!(spirv.len() >= 5, "SPIR-V binary too short");
        assert_eq!(spirv[0], 0x0723_0203, "invalid SPIR-V magic number");
    }

    #[test]
    fn quad_instance_layout_matches_shader_bindings() {
        assert_eq!(std::mem::size_of::<QuadInstance>(), 80);
        assert_eq!(std::mem::size_of::<PushConstants>(), 16);
    }
}
