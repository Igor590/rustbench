//! wgpu renderer: offscreen target with depth, sampled by egui as an image.

use std::collections::HashMap;

use eframe::egui;
use eframe::egui_wgpu;
use eframe::egui_wgpu::wgpu;
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::anim::{AnimatedRegion, apply_animated_regions};
use crate::model::Project;
use crate::render::scene::{Batch, LineVertex, MeshBuffers, SceneMesh, Vertex};

fn content_hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    params: [f32; 4],
}

const MESH_SHADER: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    params: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(1) @binding(0) var t_tex: texture_2d<f32>;
@group(1) @binding(1) var t_sampler: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) flags: vec4<f32>,
};
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) flags: vec2<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = u.view_proj * vec4<f32>(in.pos, 1.0);
    o.uv = in.uv;
    o.color = in.color;
    o.normal = in.normal;
    o.flags = in.flags.xy;
    return o;
}

fn shade(base: vec4<f32>, normal: vec3<f32>, glow: f32, shade_flag: f32) -> vec4<f32> {
    let n = normalize(normal);
    let l = normalize(vec3<f32>(0.35, 0.85, 0.45));
    let diff = max(dot(n, l), 0.0);
    let hemi = 0.5 + 0.5 * n.y;
    let lit = 0.64 + 0.40 * diff + 0.06 * hemi;
    let f = mix(lit, 1.0, clamp(glow + (1.0 - shade_flag), 0.0, 1.0));
    return vec4<f32>(base.rgb * f, base.a);
}

fn to_gamma(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

@fragment
fn fs_opaque(in: VsOut) -> @location(0) vec4<f32> {
    let t = textureSample(t_tex, t_sampler, in.uv);
    let a = t.a * in.color.a;
    if (a < 0.999) { discard; }
    let c = shade(vec4<f32>(t.rgb * in.color.rgb, a), in.normal, in.flags.x, in.flags.y);
    return vec4<f32>(to_gamma(c.rgb), 1.0);
}

@fragment
fn fs_translucent(in: VsOut) -> @location(0) vec4<f32> {
    let t = textureSample(t_tex, t_sampler, in.uv);
    let a = t.a * in.color.a;
    if (a < 0.01 || a >= 0.999) { discard; }
    let c = shade(vec4<f32>(t.rgb * in.color.rgb, a), in.normal, in.flags.x, in.flags.y);
    return vec4<f32>(to_gamma(c.rgb), a);
}
"#;

const BG_SHADER: &str = r#"
@vertex
fn vs_bg(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    let xy = p[vi];
    return vec4<f32>(xy, 0.0, 1.0);
}

@fragment
fn fs_bg(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let cell = 18.0;
    let cx = i32(floor(pos.x / cell));
    let cy = i32(floor(pos.y / cell));
    let odd = ((cx + cy) & 1) == 1;
    let c1 = vec3<f32>(0.0627, 0.0745, 0.0863);
    let c2 = vec3<f32>(0.0863, 0.0980, 0.1137);
    return vec4<f32>(select(c1, c2, odd), 1.0);
}
"#;

const LINE_SHADER: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    params: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_line(in: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = u.view_proj * vec4<f32>(in.pos, 1.0);
    o.color = in.color;
    return o;
}

@fragment
fn fs_line(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}
"#;

struct Target {
    size: [u32; 2],
    _color: wgpu::Texture,
    _depth: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    tex_id: egui::TextureId,
}

struct GpuBuffers {
    vertices: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
}

struct GpuMesh {
    opaque: GpuBuffers,
    opaque_batches: Vec<Batch>,
    translucent: GpuBuffers,
    translucent_batches: Vec<Batch>,
    lines: Option<wgpu::Buffer>,
    line_count: u32,
}

fn make_buffers(device: &wgpu::Device, mb: &MeshBuffers) -> GpuBuffers {
    let vertices = if mb.vertices.is_empty() {
        None
    } else {
        Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rustbench vertices"),
            contents: bytemuck::cast_slice(&mb.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }))
    };
    let indices = if mb.indices.is_empty() {
        None
    } else {
        Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rustbench indices"),
            contents: bytemuck::cast_slice(&mb.indices),
            usage: wgpu::BufferUsages::INDEX,
        }))
    };
    GpuBuffers { vertices, indices }
}

/// The wgpu scene renderer. Lives alongside the egui app.
pub struct SceneRenderer {
    bg_pipeline: wgpu::RenderPipeline,
    opaque_pipeline: wgpu::RenderPipeline,
    translucent_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    uniform_bg: wgpu::BindGroup,
    tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white_bg: wgpu::BindGroup,
    texture_bind_groups: HashMap<String, wgpu::BindGroup>,
    uploaded_textures: Vec<(String, u64, u64)>,
    target: Option<Target>,
    mesh: Option<GpuMesh>,
    pub last_render_us: f32,
    pub uploaded_mesh_id: u64,
    pub uploaded_texture_rev: u64,
}

impl SceneRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rustbench uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rustbench uniform layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let uniform_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rustbench uniform bg"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() }],
        });
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rustbench texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rustbench sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        // 1x1 white fallback texture for untextured / color cubes.
        let white_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rustbench white 1x1"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &white_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255u8, 255, 255, 255],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
        let white_view = white_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let white_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rustbench white bg"),
            layout: &tex_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&white_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });

        let mesh_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rustbench mesh pipeline layout"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let line_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rustbench line pipeline layout"),
            bind_group_layouts: &[Some(&uniform_layout)],
            immediate_size: 0,
        });

        let mesh_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rustbench mesh shader"),
            source: wgpu::ShaderSource::Wgsl(MESH_SHADER.into()),
        });
        let line_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rustbench line shader"),
            source: wgpu::ShaderSource::Wgsl(LINE_SHADER.into()),
        });
        let bg_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rustbench background shader"),
            source: wgpu::ShaderSource::Wgsl(BG_SHADER.into()),
        });
        let bg_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rustbench background pipeline"),
            layout: Some(&line_layout),
            vertex: wgpu::VertexState {
                module: &bg_shader,
                entry_point: Some("vs_bg"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &bg_shader,
                entry_point: Some("fs_bg"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: OFFSCREEN_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 24, shader_location: 2 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 3 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 48, shader_location: 4 },
            ],
        };

        let make_mesh_pipeline = |entry: &str, blend: Option<wgpu::BlendState>, depth_write: bool, label: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&mesh_layout),
                vertex: wgpu::VertexState {
                    module: &mesh_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(vertex_layout.clone())],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &mesh_shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: OFFSCREEN_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let opaque_pipeline = make_mesh_pipeline("fs_opaque", None, true, "rustbench opaque pipeline");
        let translucent_pipeline = make_mesh_pipeline(
            "fs_translucent",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            "rustbench translucent pipeline",
        );

        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rustbench line pipeline"),
            layout: Some(&line_layout),
            vertex: wgpu::VertexState {
                module: &line_shader,
                entry_point: Some("vs_line"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<LineVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 12, shader_location: 1 },
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &line_shader,
                entry_point: Some("fs_line"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: OFFSCREEN_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            bg_pipeline,
            opaque_pipeline,
            translucent_pipeline,
            line_pipeline,
            uniform_buf,
            uniform_bg,
            tex_layout,
            sampler,
            white_bg,
            texture_bind_groups: HashMap::new(),
            uploaded_textures: Vec::new(),
            target: None,
            mesh: None,
            last_render_us: 0.0,
            uploaded_mesh_id: 0,
            uploaded_texture_rev: 0,
        }
    }

    /// Uploads the project textures, skipping ones whose revision and
    /// composited CPM animated-texture frame are unchanged.
    pub fn upload_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &Project,
        texture_rev: u64,
        regions: &HashMap<String, Vec<AnimatedRegion>>,
        anim_time_ms: f64,
    ) {
        let mut live: Vec<(String, u64, u64)> = Vec::new();
        for t in &project.textures {
            let (w, h) = (t.width.max(1), t.height.max(1));
            let expected = (w * h * 4) as usize;
            if t.rgba.len() != expected {
                continue;
            }
            let regs = regions
                .get(&t.name)
                .or_else(|| regions.get(&t.uuid))
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let composited = if regs.is_empty() {
                None
            } else {
                Some(apply_animated_regions(&t.rgba, w, h, regs, anim_time_ms))
            };
            let pixels: &[u8] = composited.as_deref().unwrap_or(&t.rgba);
            let key = if composited.is_some() { content_hash(pixels) } else { 0 };
            live.push((t.uuid.clone(), texture_rev, key));
            let already = self
                .uploaded_textures
                .iter()
                .any(|(id, rev, k)| id == &t.uuid && *rev == texture_rev && *k == key);
            if already && self.texture_bind_groups.contains_key(&t.uuid) {
                continue;
            }
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("rustbench project texture"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                pixels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rustbench project texture bg"),
                layout: &self.tex_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            self.texture_bind_groups.insert(t.uuid.clone(), bg);
        }
        self.texture_bind_groups.retain(|k, _| live.iter().any(|(id, _, _)| id == k));
        self.uploaded_textures = live;
        self.uploaded_texture_rev = texture_rev;
    }

    /// Uploads a freshly built scene mesh (only call when the scene changed).
    pub fn upload_mesh(&mut self, device: &wgpu::Device, mesh: &SceneMesh, mesh_id: u64) {
        let lines = if mesh.lines.is_empty() {
            None
        } else {
            Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("rustbench lines"),
                contents: bytemuck::cast_slice(&mesh.lines),
                usage: wgpu::BufferUsages::VERTEX,
            }))
        };
        self.mesh = Some(GpuMesh {
            opaque: make_buffers(device, &mesh.opaque),
            opaque_batches: mesh.opaque.batches.clone(),
            translucent: make_buffers(device, &mesh.translucent),
            translucent_batches: mesh.translucent.batches.clone(),
            lines,
            line_count: mesh.lines.len() as u32,
        });
        self.uploaded_mesh_id = mesh_id;
    }

    /// Ensures the offscreen render target matches `size` (physical pixels) and
    /// returns the egui texture id to display it.
    pub fn ensure_target(
        &mut self,
        device: &wgpu::Device,
        renderer: &mut egui_wgpu::Renderer,
        size: [u32; 2],
    ) -> egui::TextureId {
        let size = [size[0].max(1), size[1].max(1)];
        if let Some(t) = &self.target {
            if t.size == size {
                return t.tex_id;
            }
        }
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rustbench offscreen color"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OFFSCREEN_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rustbench offscreen depth"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let tex_id = match self.target.as_ref().map(|t| t.tex_id) {
            Some(existing) => {
                renderer.update_egui_texture_from_wgpu_texture(device, &color_view, wgpu::FilterMode::Linear, existing);
                existing
            }
            None => renderer.register_native_texture(device, &color_view, wgpu::FilterMode::Linear),
        };
        self.target = Some(Target { size, _color: color, _depth: depth, color_view, depth_view, tex_id });
        tex_id
    }

    pub fn target_size(&self) -> Option<[u32; 2]> {
        self.target.as_ref().map(|t| t.size)
    }

    /// Renders the uploaded mesh into the offscreen target. When `checker` is
    /// set a subtle Blockbench-style checkerboard is drawn behind the scene.
    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, view_proj: Mat4, eye: Vec3, clear: [f32; 4], checker: bool) {
        let Some(target) = &self.target else { return };
        let Some(mesh) = &self.mesh else { return };
        let t0 = std::time::Instant::now();
        let uniforms = Uniforms {
            view_proj: view_proj.to_cols_array_2d(),
            eye: [eye.x, eye.y, eye.z, 1.0],
            params: [0.0; 4],
        };
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("rustbench encoder") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rustbench scene pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear[0] as f64,
                            g: clear[1] as f64,
                            b: clear[2] as f64,
                            a: clear[3] as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.uniform_bg, &[]);
            if checker {
                pass.set_pipeline(&self.bg_pipeline);
                pass.draw(0..3, 0..1);
            }
            let bg_for = |tex: &Option<String>| -> &wgpu::BindGroup {
                match tex.as_ref().and_then(|id| self.texture_bind_groups.get(id)) {
                    Some(bg) => bg,
                    None => &self.white_bg,
                }
            };
            // Opaque pass.
            if let (Some(vb), Some(ib)) = (&mesh.opaque.vertices, &mesh.opaque.indices) {
                pass.set_pipeline(&self.opaque_pipeline);
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                for b in &mesh.opaque_batches {
                    if b.index_count == 0 {
                        continue;
                    }
                    pass.set_bind_group(1, bg_for(&b.texture), &[]);
                    pass.draw_indexed(b.first_index..b.first_index + b.index_count, 0, 0..1);
                }
            }
            // Translucent pass.
            if let (Some(vb), Some(ib)) = (&mesh.translucent.vertices, &mesh.translucent.indices) {
                pass.set_pipeline(&self.translucent_pipeline);
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                for b in &mesh.translucent_batches {
                    if b.index_count == 0 {
                        continue;
                    }
                    pass.set_bind_group(1, bg_for(&b.texture), &[]);
                    pass.draw_indexed(b.first_index..b.first_index + b.index_count, 0, 0..1);
                }
            }
            // Lines (grid + outlines).
            if let Some(lb) = &mesh.lines {
                if mesh.line_count > 0 {
                    pass.set_pipeline(&self.line_pipeline);
                    pass.set_vertex_buffer(0, lb.slice(..));
                    pass.draw(0..mesh.line_count, 0..1);
                }
            }
        }
        queue.submit(Some(encoder.finish()));
        self.last_render_us = t0.elapsed().as_secs_f32() * 1e6;
    }
}
