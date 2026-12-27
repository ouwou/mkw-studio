//! Draws models into offscreen pictures, one per view.
use std::collections::HashMap;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::brres::{Material, Model, Vert};
use crate::tev;
use crate::tex::Image;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Style { Rendered, FullBright, Light, Wire, Collision }
#[derive(Clone, Copy)]
pub struct View { pub clip: Mat4, pub look: Mat4, pub eye: Vec3, pub style: Style, pub cut: f32, pub back: [f32; 4] }
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Inst { pub m: Mat4, pub mark: [f32; 4] }
/// Flat-coloured triangles: overlay lines, collision.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Flat { pub p: Vec3, pub c: [u8; 4] }
pub struct Item { pub model: usize, pub at: Vec<Inst>, pub sky: bool }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewU { clip: Mat4, look: Mat4, eye: [f32; 4], opt: [f32; 4], fog: [f32; 4], fogc: [f32; 4], from: [[f32; 4]; 16], light: [[f32; 4]; 16], around: [[f32; 4]; 16] }
/// The air of a track: its fog, its lights and its glow.
#[derive(Clone, Copy, Default)]
pub struct Scene {
    /// How it thickens, where it starts and where it's full; then its colour.
    pub fog: [f32; 4], pub fog_colour: [f32; 4],
    /// Place, or the way to the light with a last value of 1; colour; surrounding light and how far the light reaches.
    pub lights: Option<[[[f32; 4]; 16]; 3]>,
    /// From which brightness, colour, then strength and width three times.
    pub glow: Option<[f32; 10]>,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MatU { reg: [[f32; 4]; 4], kon: [[f32; 4]; 4], mat: [[f32; 4]; 2], amb: [[f32; 4]; 2], tm: [[f32; 4]; 24], ind: [[f32; 4]; 6], misc: [f32; 4] }
struct GpuMat { buf: wgpu::Buffer, bind: wgpu::BindGroup, tex: Option<wgpu::BindGroup>, pipe: Option<[wgpu::RenderPipeline; 2]>, layout: wgpu::BindGroupLayout, samplers: Vec<wgpu::Sampler>, wears: Vec<String> }
struct GpuModel { model: Arc<Model>, verts: wgpu::Buffer, index: wgpu::Buffer, edges: wgpu::Buffer, edge_n: u32, nodes: wgpu::BindGroup, node_buf: wgpu::Buffer, mats: Vec<GpuMat>, order: Vec<usize> }
struct Pane { glow: Option<Glow>, size: [u32; 2], msaa: wgpu::TextureView, depth: wgpu::TextureView, out: wgpu::Texture, buf: wgpu::Buffer, bind: wgpu::BindGroup }
struct Glow { bright: wgpu::TextureView, buf: wgpu::Buffer, binds: [wgpu::BindGroup; 2] }
pub struct Renderer {
    pub scene: Scene,
    /// Materials the graphics card refused, which should never happen.
    pub bad: Vec<String>,
    glow: Option<([wgpu::RenderPipeline; 2], wgpu::BindGroupLayout)>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    views: wgpu::BindGroupLayout,
    nodes: wgpu::BindGroupLayout,
    mats: wgpu::BindGroupLayout,
    models: Vec<GpuModel>,
    pictures: HashMap<usize, (Arc<Image>, wgpu::TextureView)>,
    panes: HashMap<usize, Pane>,
    flat: [wgpu::RenderPipeline; 3],
}
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

const GLOW: &str = r#"
struct G { a: vec4<f32>, b: vec4<f32>, c: vec4<f32> };
@group(0) @binding(0) var<uniform> g: G;
@group(0) @binding(1) var t: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
struct V { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let uv = vec2<f32>(f32(i << 1u & 2u), f32(i & 2u)); return V(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv); }
@fragment fn bright(i: V) -> @location(0) vec4<f32> {
  let d = 1.0 / vec2<f32>(textureDimensions(t));
  let c = (textureSampleLevel(t, s, i.uv + d * vec2<f32>(-1.0, -1.0), 0.0) + textureSampleLevel(t, s, i.uv + d * vec2<f32>(1.0, -1.0), 0.0) + textureSampleLevel(t, s, i.uv + d * vec2<f32>(-1.0, 1.0), 0.0) + textureSampleLevel(t, s, i.uv + d, 0.0)) * 0.25;
  return vec4<f32>(max(c.rgb - g.a.x, vec3<f32>(0.0)), 1.0);
}
@fragment fn spread(i: V) -> @location(0) vec4<f32> {
  var sum = vec3<f32>(0.0);
  let width = array<vec2<f32>, 3>(g.b.xy, g.b.zw, g.c.xy);
  for (var k = 0; k < 3; k++) {
    var c = vec3<f32>(0.0);
    var all = 0.0;
    for (var n = 0; n < 24; n++) {
      let r = sqrt((f32(n) + 0.5) / 24.0);
      let a = f32(n) * 2.39996;
      let w = exp(-2.0 * r * r);
      c += textureSampleLevel(t, s, i.uv + vec2<f32>(cos(a) / g.c.z, sin(a)) * r * width[k].y * 0.02, 0.0).rgb * w;
      all += w;
    }
    sum += c / all * width[k].x;
  }
  return vec4<f32>(sum * g.a.yzw, 0.0);
}
"#;
fn factor(v: u32, src: bool) -> wgpu::BlendFactor {
    use wgpu::BlendFactor::*;
    match (v, src) { (0, _) => Zero, (1, _) => One, (2, true) => Dst, (3, true) => OneMinusDst, (2, false) => Src, (3, false) => OneMinusSrc, (4, _) => SrcAlpha, (5, _) => OneMinusSrcAlpha, (6, _) => DstAlpha, _ => OneMinusDstAlpha }
}
fn uniform_layout(d: &wgpu::Device, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayout {
    d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }, count: None }] })
}
impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        use wgpu::BufferBindingType as T;
        let views = uniform_layout(device, T::Uniform);
        let nodes = uniform_layout(device, T::Storage { read_only: true });
        let mats = uniform_layout(device, T::Uniform);
        let sh = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl("struct View { clip: mat4x4<f32>, look: mat4x4<f32>, eye: vec4<f32>, opt: vec4<f32> };\n@group(0) @binding(0) var<uniform> view: View;\nstruct O { @builtin(position) p: vec4<f32>, @location(0) c: vec4<f32>, @location(1) w: vec3<f32> };\n@vertex fn vs(@location(0) p: vec3<f32>, @location(1) c: vec4<f32>) -> O { var o: O; o.p = view.clip * vec4<f32>(p, 1.0); o.c = c; o.w = p; return o; }\n@fragment fn fs(i: O) -> @location(0) vec4<f32> { return i.c; }\n@fragment fn hidden(i: O) -> @location(0) vec4<f32> { return vec4<f32>(i.c.rgb, i.c.a * 0.2); }\n@fragment fn solid(i: O) -> @location(0) vec4<f32> { if (i.w.y > view.opt.y) { discard; } let n = normalize(cross(dpdx(i.w), dpdy(i.w))); return vec4<f32>(i.c.rgb * (0.62 + 0.38 * abs(n.y) + 0.12 * n.x), i.c.a); }".into()) });
        let lay = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&views)], immediate_size: 0 });
        let make = |fs: &str, cmp: wgpu::CompareFunction, write: bool, bias: i32| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None, layout: Some(&lay),
            vertex: wgpu::VertexState { module: &sh, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4] })] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(cmp), stencil: Default::default(), bias: wgpu::DepthBiasState { constant: bias, slope_scale: bias as f32, clamp: 0. } }),
            multisample: wgpu::MultisampleState { count: 4, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &sh, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: COLOR, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None, cache: None,
        });
        use wgpu::CompareFunction as C;
        let flat = [make("fs", C::GreaterEqual, false, 2), make("hidden", C::Less, false, 0), make("solid", C::GreaterEqual, true, 1)];
        Self { bad: vec![], scene: Scene::default(), glow: None, device: device.clone(), queue: queue.clone(), views, nodes, mats, models: vec![], pictures: HashMap::new(), panes: HashMap::new(), flat }
    }
    pub fn clear(&mut self) {
        self.models.clear();
        self.pictures.clear();
    }
    pub fn model(&self, i: usize) -> &Arc<Model> {
        &self.models[i].model
    }
    pub fn add(&mut self, model: Arc<Model>) -> usize {
        let d = self.device.clone();
        let buf = |b: &[u8], usage| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: if b.is_empty() { &[0; 16] } else { b }, usage });
        let mut edges = std::collections::HashSet::new();
        let key = |i: u32| { let v = &model.verts[i as usize]; (v.node, v.pos.map(|x| (x * 8.) as i32)) };
        let mut lines = vec![];
        for t in model.draws.iter().flat_map(|d| model.index[d.first as usize..(d.first + d.count) as usize].chunks_exact(3)) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (x, y) = (key(a), key(b));
                if x != y && edges.insert(if x < y { (x, y) } else { (y, x) }) { lines.extend([a, b]); }
            }
        }
        let nb = buf(cast_slice(&model.nodes), wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        let nodes = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.nodes, entries: &[wgpu::BindGroupEntry { binding: 0, resource: nb.as_entire_binding() }] });
        let mats = model.materials.iter().map(|m| self.material(&model, m)).collect();
        let mut order: Vec<usize> = (0..model.draws.len()).collect();
        order.sort_by_key(|&i| (model.draws[i].see_through, model.draws[i].priority, i));
        self.models.push(GpuModel { verts: buf(cast_slice(&model.verts), wgpu::BufferUsages::VERTEX), index: buf(cast_slice(&model.index), wgpu::BufferUsages::INDEX), edges: buf(cast_slice(&lines), wgpu::BufferUsages::INDEX), edge_n: lines.len() as u32, nodes, node_buf: nb, mats, order, model });
        self.models.len() - 1
    }
    fn picture(&mut self, i: &Arc<Image>) -> wgpu::TextureView {
        let key = Arc::as_ptr(i) as usize;
        if let Some(x) = self.pictures.get(&key) { return x.1.clone(); }
        let levels = i.w.max(i.h).ilog2() + 1;
        let t = self.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: i.w, height: i.h, depth_or_array_layers: 1 }, mip_level_count: levels, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: COLOR, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        let (mut w, mut h, mut px) = (i.w, i.h, i.rgba.clone());
        for l in 0..levels {
            self.queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &t, mip_level: l, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, &px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let mut n = Vec::with_capacity((nw * nh * 4) as usize);
            for y in 0..nh { for x in 0..nw { for c in 0..4 {
                let g = |x: u32, y: u32| px[((y.min(h - 1) * w + x.min(w - 1)) * 4 + c) as usize] as u32;
                n.push(((g(x * 2, y * 2) + g(x * 2 + 1, y * 2) + g(x * 2, y * 2 + 1) + g(x * 2 + 1, y * 2 + 1)) / 4) as u8);
            } } }
            (w, h, px) = (nw, nh, n);
        }
        let v = t.create_view(&Default::default());
        self.pictures.insert(key, (i.clone(), v.clone()));
        v
    }
    fn material(&mut self, model: &Model, m: &Material) -> GpuMat {
        let d = self.device.clone();
        let buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: size_of::<MatU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.mats, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }] });
        let grey = Arc::new(Image { w: 1, h: 1, rgba: vec![255; 4] });
        let mut le = vec![];
        let mut res = vec![];
        for (i, l) in m.layers.iter().enumerate() {
            let v = self.picture(model.images.get(&l.texture).unwrap_or(&grey));
            let w = |x| match x { 0 => wgpu::AddressMode::ClampToEdge, 2 => wgpu::AddressMode::MirrorRepeat, _ => wgpu::AddressMode::Repeat };
            let (near, lin) = (wgpu::FilterMode::Nearest, wgpu::FilterMode::Linear);
            let s = d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: w(l.wrap[0]), address_mode_v: w(l.wrap[1]), mag_filter: if l.mag == 0 { near } else { lin }, min_filter: if matches!(l.min, 0 | 2 | 4) { near } else { lin }, mipmap_filter: if l.min >= 4 { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest }, lod_max_clamp: if l.min < 2 { 0. } else { 32. }, ..Default::default() });
            let vis = wgpu::ShaderStages::FRAGMENT;
            le.push(wgpu::BindGroupLayoutEntry { binding: i as u32 * 2, visibility: vis, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None });
            le.push(wgpu::BindGroupLayoutEntry { binding: i as u32 * 2 + 1, visibility: vis, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None });
            res.push((v, s));
        }
        let tl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &le });
        let en: Vec<_> = res.iter().enumerate().flat_map(|(i, (v, s))| [wgpu::BindGroupEntry { binding: i as u32 * 2, resource: wgpu::BindingResource::TextureView(v) }, wgpu::BindGroupEntry { binding: i as u32 * 2 + 1, resource: wgpu::BindingResource::Sampler(s) }]).collect();
        let tex = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &tl, entries: &en });
        let guard = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let sh = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(&m.name), source: wgpu::ShaderSource::Wgsl(tev::wgsl(m).into()) });
        let lay = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&self.views), Some(&self.nodes), Some(&self.mats), Some(&tl)], immediate_size: 0 });
        let (z, bm) = (m.bp[0x40], m.bp[0x41]);
        use wgpu::CompareFunction as C;
        // the Wii's near is small; here near is large
        let cmp = if z & 1 == 0 { C::Always } else { [C::Never, C::Greater, C::Equal, C::GreaterEqual, C::Less, C::NotEqual, C::LessEqual, C::Always][(z >> 1 & 7) as usize] };
        let comp = |s, d, op| wgpu::BlendComponent { src_factor: s, dst_factor: d, operation: op };
        let keep = comp(wgpu::BlendFactor::Zero, wgpu::BlendFactor::One, wgpu::BlendOperation::Add);
        let blend = if bm >> 11 & 1 == 1 { Some(comp(wgpu::BlendFactor::One, wgpu::BlendFactor::One, wgpu::BlendOperation::ReverseSubtract)) } else if bm & 1 == 1 { Some(comp(factor(bm >> 8 & 7, true), factor(bm >> 5 & 7, false), wgpu::BlendOperation::Add)) } else { None };
        let blend = wgpu::BlendState { color: blend.unwrap_or(wgpu::BlendComponent::REPLACE), alpha: keep };
        
        let va = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x3, 3 => Unorm8x4, 4 => Unorm8x4, 5 => Float32x4, 6 => Float32x4];
        let ia = wgpu::vertex_attr_array![7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4];
        let make = |fs: &str, wire: bool| d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(&m.name), layout: Some(&lay),
            vertex: wgpu::VertexState { module: &sh, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &va }), Some(wgpu::VertexBufferLayout { array_stride: size_of::<Inst>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &ia })] },
            primitive: wgpu::PrimitiveState { topology: if wire { wgpu::PrimitiveTopology::LineList } else { wgpu::PrimitiveTopology::TriangleList }, front_face: wgpu::FrontFace::Cw, cull_mode: if wire { None } else { match m.cull { 1 => Some(wgpu::Face::Front), 2 => Some(wgpu::Face::Back), _ => None } }, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(wire || z >> 4 & 1 == 1), depth_compare: Some(if wire { C::GreaterEqual } else { cmp }), stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: 4, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &sh, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: COLOR, blend: if wire { None } else { Some(blend) }, write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None, cache: None,
        });
        let pipe = [make("fs", false), make("wire", true)];
        let err = wait(guard.pop());
        if let Some(e) = &err { eprintln!("material {}: {e}", m.name); self.bad.push(m.name.clone()); }
        GpuMat { buf, bind, tex: Some(tex), pipe: err.is_none().then_some(pipe), layout: tl, samplers: res.into_iter().map(|x| x.1).collect(), wears: m.layers.iter().map(|l| l.texture.clone()).collect() }
    }
    /// Takes the same model with other animations, without building it anew.
    pub fn swap_model(&mut self, model: usize, m: Arc<Model>) { if let Some(g) = self.models.get_mut(model) { g.model = m; } }
    /// Puts the pictures on that belong to this moment.
    fn dress(&mut self, model: usize, time: f32) {
        let m = self.models[model].model.clone();
        for (k, x) in m.materials.iter().enumerate() {
            let now: Vec<String> = x.layers.iter().enumerate().map(|(i, l)| m.wears(k, i, time).filter(|n| m.images.contains_key(*n)).unwrap_or(&l.texture).to_string()).collect();
            if now == self.models[model].mats[k].wears { continue; }
            let grey = Arc::new(Image { w: 1, h: 1, rgba: vec![255; 4] });
            let v: Vec<_> = now.iter().map(|n| self.picture(m.images.get(n).unwrap_or(&grey))).collect();
            let g = &mut self.models[model].mats[k];
            let en: Vec<_> = v.iter().zip(&g.samplers).enumerate().flat_map(|(i, (v, s))| [wgpu::BindGroupEntry { binding: i as u32 * 2, resource: wgpu::BindingResource::TextureView(v) }, wgpu::BindGroupEntry { binding: i as u32 * 2 + 1, resource: wgpu::BindingResource::Sampler(s) }]).collect();
            g.tex = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &g.layout, entries: &en }));
            g.wears = now;
        }
    }
    /// Draws one view. The bool says the picture is a new one (first time, or the size changed).
    pub fn draw(&mut self, pane: usize, size: [u32; 2], v: &View, items: &[Item], solid: &[Flat], over: &[Flat], time: f32) -> (wgpu::Texture, bool) {
        let size = size.map(|x| x.clamp(8, 8192));
        let d = self.device.clone();
        let fresh = self.panes.get(&pane).is_none_or(|p| p.size != size);
        if fresh {
            let t = |samples, format, usage| d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
            let att = wgpu::TextureUsages::RENDER_ATTACHMENT;
            let buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: size_of::<ViewU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let bind = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.views, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }] });
            self.panes.insert(pane, Pane { glow: None, size, msaa: t(4, COLOR, att).create_view(&Default::default()), depth: t(4, DEPTH, att).create_view(&Default::default()), out: t(1, COLOR, att | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC), buf, bind });
        }
        for i in items { self.dress(i.model, time); }
        let real = v.style == Style::Rendered;
        let sc = if real { self.scene } else { Scene::default() };
        if sc.glow.is_some() { self.make_glow(pane); }
        let p = &self.panes[&pane];
        let mode = match v.style { Style::FullBright => 1., Style::Light => 2., _ => 0. };
        self.queue.write_buffer(&p.buf, 0, bytes_of(&ViewU { clip: v.clip, look: v.look, eye: v.eye.extend(1.).into(), opt: [mode, v.cut, sc.lights.is_some() as u32 as f32, 0.], fog: sc.fog, fogc: sc.fog_colour, from: sc.lights.map_or([[0.; 4]; 16], |l| l[0]), light: sc.lights.map_or([[0.; 4]; 16], |l| l[1]), around: sc.lights.map_or([[0.; 4]; 16], |l| l[2]) }));
        let buf = |b: &[u8]| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: b, usage: wgpu::BufferUsages::VERTEX });
        let insts: Vec<_> = items.iter().map(|i| (!i.at.is_empty()).then(|| buf(cast_slice(&i.at)))).collect();
        for i in items {
            let g = &self.models[i.model];
            if let Some(n) = g.model.moving(time) { self.queue.write_buffer(&g.node_buf, 0, cast_slice(&n)); }
            for (k, m) in g.model.materials.iter().enumerate() { let t = g.model.tinted(k, time); let m = t.as_ref().unwrap_or(m); self.queue.write_buffer(&g.mats[k].buf, 0, bytes_of(&mat_u(&g.model, k, m, time))); }
        }
        let (sb, ob) = ((!solid.is_empty()).then(|| buf(cast_slice(solid))), (!over.is_empty()).then(|| buf(cast_slice(over))));
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let out = p.out.create_view(&Default::default());
            let [r, g, b, a] = v.back.map(|x| x as f64);
            let mut r = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &p.msaa, depth_slice: None, resolve_target: Some(&out), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &p.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            r.set_bind_group(0, &p.bind, &[]);
            let wire = v.style == Style::Wire;
            for (pass, xlu) in [(true, false), (true, true), (false, false), (false, true)] {
                if v.style == Style::Collision || (wire && (pass || xlu)) { continue; }
                for (i, ib) in items.iter().zip(&insts).filter(|(i, _)| i.sky == pass) {
                    let (g, Some(ib)) = (&self.models[i.model], ib) else { continue };
                    r.set_bind_group(1, &g.nodes, &[]);
                    r.set_vertex_buffer(0, g.verts.slice(..));
                    r.set_vertex_buffer(1, ib.slice(..));
                    if wire {
                        let Some((m, pipe)) = g.mats.iter().find_map(|m| Some((m, m.pipe.as_ref()?))) else { continue };
                        r.set_index_buffer(g.edges.slice(..), wgpu::IndexFormat::Uint32);
                        r.set_pipeline(&pipe[1]);
                        r.set_bind_group(2, &m.bind, &[]);
                        r.set_bind_group(3, m.tex.as_ref(), &[]);
                        r.draw_indexed(0..g.edge_n, 0, 0..i.at.len() as u32);
                        continue;
                    }
                    r.set_index_buffer(g.index.slice(..), wgpu::IndexFormat::Uint32);
                    for &k in g.order.iter().filter(|&&k| g.model.draws[k].see_through == xlu) {
                        let dr = &g.model.draws[k];
                        let m = &g.mats[dr.material];
                        let Some(pipe) = &m.pipe else { continue };
                        if g.model.materials[dr.material].cull == 3 { continue; }
                        r.set_pipeline(&pipe[0]);
                        r.set_bind_group(2, &m.bind, &[]);
                        r.set_bind_group(3, m.tex.as_ref(), &[]);
                        r.draw_indexed(dr.first..dr.first + dr.count, 0, 0..i.at.len() as u32);
                    }
                }
            }
            if let Some(b) = &sb { r.set_pipeline(&self.flat[2]); r.set_vertex_buffer(0, b.slice(..)); r.draw(0..solid.len() as u32, 0..1); }
            if let Some(b) = &ob { for k in [1, 0] { r.set_pipeline(&self.flat[k]); r.set_vertex_buffer(0, b.slice(..)); r.draw(0..over.len() as u32, 0..1); } }
        }
        if let (Some(g), Some(x), Some((pipes, _))) = (&sc.glow, &p.glow, &self.glow) {
            let n = |i: usize| g[i];
            self.queue.write_buffer(&x.buf, 0, cast_slice(&[n(0), n(1), n(2), n(3), n(4), n(5), n(6), n(7), n(8), n(9), size[0] as f32 / size[1] as f32, 0.]));
            let out = p.out.create_view(&Default::default());
            for (k, to) in [(0, &x.bright), (1, &out)] {
                let mut r = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: if k == 0 { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store } })], ..Default::default() });
                r.set_pipeline(&pipes[k]);
                r.set_bind_group(0, &x.binds[k], &[]);
                r.draw(0..3, 0..1);
            }
        }
        self.queue.submit([enc.finish()]);
        (p.out.clone(), fresh)
    }
    /// The two extra steps for glow: keep only what's bright at a quarter of the size, then add it back three times, spread out.
    fn make_glow(&mut self, pane: usize) {
        let d = self.device.clone();
        let (pipes, lay) = self.glow.get_or_insert_with(|| {
            let sh = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(GLOW.into()) });
            let vis = wgpu::ShaderStages::FRAGMENT;
            let e = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty, count: None };
            let lay = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[e(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }), e(1, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }), e(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering))] });
            let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&lay)], immediate_size: 0 });
            let one = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
            let make = |fs: &str, add: bool| d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None, layout: Some(&pl), vertex: wgpu::VertexState { module: &sh, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &sh, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: COLOR, blend: add.then_some(wgpu::BlendState { color: one, alpha: one }), write_mask: wgpu::ColorWrites::ALL })] }),
                multiview_mask: None, cache: None,
            });
            ([make("bright", false), make("spread", true)], lay)
        });
        _ = pipes;
        let p = self.panes.get_mut(&pane).unwrap();
        if p.glow.is_some() { return; }
        let bright = d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: (p.size[0] / 4).max(1), height: (p.size[1] / 4).max(1), depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: COLOR, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default());
        let buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 48, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let s = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let out = p.out.create_view(&Default::default());
        let binds = [&out, &bright].map(|t| d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: lay, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(t) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&s) }] }));
        p.glow = Some(Glow { bright, buf, binds });
    }
    pub fn read(&self, t: &wgpu::Texture) -> Result<Image, String> {
        let (w, h) = (t.width(), t.height());
        let row = (w * 4).next_multiple_of(256);
        let b = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, t.size());
        self.queue.submit([e.finish()]);
        b.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        let m = b.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
        Ok(Image { w, h, rgba: m.chunks(row as usize).flat_map(|r| { let mut r = r[..w as usize * 4].to_vec(); r.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255); r }).collect() })
    }
    /// A renderer with no window, for making preview pictures.
    pub fn headless() -> Result<Self, String> {
        let i = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let a = wait(i.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).map_err(|e| e.to_string())?;
        let (d, q) = wait(a.request_device(&wgpu::DeviceDescriptor { required_limits: a.limits(), ..Default::default() })).map_err(|e| e.to_string())?;
        Ok(Self::new(&d, &q))
    }
}
fn mat_u(model: &Model, k: usize, m: &Material, time: f32) -> MatU {
    let f = |c: [i16; 4]| c.map(|x| x as f32 / 255.);
    let c = |c: [u8; 4]| c.map(|x| x as f32 / 255.);
    let mut u = MatU { reg: m.reg.map(f), kon: m.konst.map(f), mat: m.chan.map(|x| c(x.mat)), amb: m.chan.map(|x| c(x.amb)), tm: [[0.; 4]; 24], ind: [[0.; 4]; 6], misc: [0.; 4] };
    for i in 0..8 { u.tm[i * 3] = [1., 0., 0., 0.]; u.tm[i * 3 + 1] = [0., 1., 0., 0.]; }
    for i in 0..m.layers.len() {
        let r = model.layer_rows(k, i, time);
        u.tm[i * 3] = r[0];
        u.tm[i * 3 + 1] = r[1];
    }
    for i in 0..3 {
        let r = [m.bp[6 + i * 3], m.bp[7 + i * 3], m.bp[8 + i * 3]];
        let e = (r[0] >> 22 & 3 | (r[1] >> 22 & 3) << 2 | (r[2] >> 22 & 3) << 4) as i32 - 17;
        let s = |v: u32| (((v & 0x7FF) as i32) << 21 >> 21) as f32 / 1024. * 2f32.powi(e);
        for c in 0..3 { u.ind[i * 2][c] = s(r[c]); u.ind[i * 2 + 1][c] = s(r[c] >> 11); }
    }
    u
}
/// Runs a wgpu request to its end; native ones finish without an executor.
fn wait<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(x) = f.as_mut().poll(&mut cx) { return x; }
        std::thread::yield_now();
    }
}
