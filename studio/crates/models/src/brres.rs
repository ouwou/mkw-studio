//! BRRES: the container for models, textures and animations, and its MDL0 models turned into something drawable.
use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};

use crate::anim::{self, Anims};
use crate::tex::{self, Image};

pub type Res<T> = Result<T, String>;

/// Big-endian reader that never goes out of bounds.
#[derive(Clone, Copy)]
pub struct B<'a>(pub &'a [u8]);
impl<'a> B<'a> {
    pub fn n<const N: usize>(self, at: usize) -> Res<[u8; N]> {
        self.0.get(at..at.wrapping_add(N)).map(|x| x.try_into().unwrap()).ok_or_else(|| "The model file is damaged or cut short.".into())
    }
    pub fn u8(self, at: usize) -> Res<u8> { self.n::<1>(at).map(|x| x[0]) }
    pub fn u16(self, at: usize) -> Res<usize> { self.n(at).map(|x| u16::from_be_bytes(x) as usize) }
    pub fn i16(self, at: usize) -> Res<i32> { self.n(at).map(|x| i16::from_be_bytes(x) as i32) }
    pub fn u32(self, at: usize) -> Res<u32> { self.n(at).map(u32::from_be_bytes) }
    pub fn i32(self, at: usize) -> Res<i32> { self.n(at).map(i32::from_be_bytes) }
    pub fn f32(self, at: usize) -> Res<f32> { self.n(at).map(f32::from_be_bytes) }
    pub fn v3(self, at: usize) -> Res<Vec3> { Ok(Vec3::new(self.f32(at)?, self.f32(at + 4)?, self.f32(at + 8)?)) }
    pub fn rel(self, base: usize, at: usize) -> Res<usize> { Ok((base as i64 + self.i32(at)? as i64) as usize) }
    pub fn text(self, at: usize) -> String {
        let s = self.0.get(at..).unwrap_or_default();
        String::from_utf8_lossy(&s[..s.iter().take(256).position(|c| *c == 0).unwrap_or(0)]).into_owned()
    }
    /// Name, where the name is, and where the data is, for every entry of an index.
    pub fn dict_at(self, at: usize) -> Res<Vec<(String, usize, usize)>> {
        let n = self.u32(at + 4)? as usize;
        if n > self.0.len() / 16 { return Err("The model file's index is damaged.".into()); }
        (1..=n).map(|i| { let e = at + 8 + i * 16; let t = at + self.u32(e + 8)? as usize; Ok((self.text(t), t, at + self.u32(e + 12)? as usize)) }).collect()
    }
    pub fn dict(self, at: usize) -> Res<Vec<(String, usize)>> {
        let n = self.u32(at + 4)? as usize;
        if n > self.0.len() / 16 { return Err("The model file's index is damaged.".into()); }
        (1..=n).map(|i| { let e = at + 8 + i * 16; Ok((self.text(at + self.u32(e + 8)? as usize), at + self.u32(e + 12)? as usize)) }).collect()
    }
}

/// Where one file sits inside a BRRES.
#[derive(Clone, Debug)]
pub struct Sub {
    pub folder: String,
    pub name: String,
    pub at: usize,
    pub len: usize,
}
pub struct Brres {
    pub bytes: Vec<u8>,
    pub files: Vec<Sub>,
}
#[derive(Clone, Debug)]
pub struct TexInfo {
    pub name: String,
    pub w: usize,
    pub h: usize,
    pub format: u32,
    pub mips: u32,
    data: usize,
    end: usize,
}
impl Brres {
    /// Puts a new picture in place of a texture, at the same size and format, smaller versions included.
    pub fn set_image(&mut self, name: &str, i: &Image) -> Res<()> {
        let t = self.textures().into_iter().find(|t| t.name == name).ok_or("That texture isn't in this file.")?;
        if (i.w as usize, i.h as usize) != (t.w, t.h) { return Err(format!("The picture must be {} x {}.", t.w, t.h)); }
        // a picture with a list of colours becomes one without: any picture can go there, and it needs no list
        if matches!(t.format, 8..=10) { let soft = i.rgba.chunks_exact(4).any(|p| p[3] < 250); return self.put(crate::mdl::PICTURES, name, Some(&crate::anim::new_picture_with(name, i, if soft { 5 } else { 14 }, t.mips > 1)?)); }
        let (mut at, mut px) = (t.data, i.clone());
        for _ in 0..t.mips.max(1) {
            let b = tex::encode(t.format, &px)?;
            self.bytes.get_mut(at..at + b.len()).ok_or("The texture is cut short.")?.copy_from_slice(&b);
            at += b.len();
            let (w, h) = ((px.w / 2).max(1), (px.h / 2).max(1));
            let g = |x: u32, y: u32, c: u32| px.rgba[((y.min(px.h - 1) * px.w + x.min(px.w - 1)) * 4 + c) as usize] as u32;
            let n = (0..w * h * 4).map(|k| { let (x, y, c) = (k / 4 % w * 2, k / 4 / w * 2, k % 4); ((g(x, y, c) + g(x + 1, y, c) + g(x, y + 1, c) + g(x + 1, y + 1, c)) / 4) as u8 }).collect();
            px = Image { w, h, rgba: n };
        }
        Ok(())
    }
    pub fn parse(bytes: &[u8]) -> Res<Self> {
        let b = B(bytes);
        if bytes.get(..4) != Some(b"bres") { return Err("This isn't a model file (BRRES).".into()); }
        let root = b.u16(12)? + 8;
        let mut files = vec![];
        for (folder, d) in b.dict(root)? {
            for (name, at) in b.dict(d)? {
                files.push(Sub { folder: folder.clone(), name, at, len: b.u32(at + 4)? as usize });
            }
        }
        Ok(Self { bytes: bytes.to_vec(), files })
    }
    pub fn list<'a>(&'a self, folder: &'a str) -> impl Iterator<Item = &'a Sub> {
        self.files.iter().filter(move |f| f.folder == folder)
    }
    pub fn textures(&self) -> Vec<TexInfo> {
        let b = B(&self.bytes);
        self.list("Textures(NW4R)").filter_map(|f| {
            let a = f.at;
            Some(TexInfo { name: f.name.clone(), w: b.u16(a + 0x1C).ok()?, h: b.u16(a + 0x1E).ok()?, format: b.u32(a + 0x20).ok()?, mips: b.u32(a + 0x24).ok()?, data: a + b.u32(a + 0x10).ok()? as usize, end: (a + f.len).min(self.bytes.len()) })
        }).collect()
    }
    fn palette(&self, name: &str) -> Vec<[u8; 4]> {
        let b = B(&self.bytes);
        (|| {
            let f = self.list("Palettes(NW4R)").find(|f| f.name == name)?;
            let (d, fmt, n) = (f.at + b.u32(f.at + 0x10).ok()? as usize, b.u32(f.at + 0x18).ok()?, b.u16(f.at + 0x1C).ok()?);
            Some(tex::palette(fmt, self.bytes.get(d..d + n * 2)?))
        })().unwrap_or_default()
    }
    pub fn image(&self, t: &TexInfo, palette: &str) -> Res<Image> {
        let pal = if matches!(t.format, 8..=10) { self.palette(if palette.is_empty() { &t.name } else { palette }) } else { vec![] };
        tex::decode(t.format, t.w, t.h, self.bytes.get(t.data..t.end).ok_or("The picture is cut short.")?, &pal)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vert {
    pub pos: [f32; 3],
    pub node: u32,
    pub nrm: [f32; 3],
    pub c0: [u8; 4],
    pub c1: [u8; 4],
    pub uv: [[f32; 2]; 4],
}
#[derive(Clone, Debug)]
pub struct Draw {
    pub material: usize,
    pub first: u32,
    pub count: u32,
    pub see_through: bool,
    pub priority: u8,
    pub object: String,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Srt {
    pub scale: Vec2,
    pub rot: f32,
    pub trans: Vec2,
}
impl Srt {
    /// Texture matrix rows. `mode` is the modelling program the model came from.
    pub fn rows(&self, mode: u32) -> [[f32; 4]; 2] {
        let (s, c) = self.rot.to_radians().sin_cos();
        let (x, y) = (self.scale.x, self.scale.y);
        let t = self.trans;
        match mode {
            1 => [[x * c, -y * s, 0., x * (-t.x * c - t.y * s)], [x * s, y * c, 0., y * (t.x * s - t.y * c) + 1. - y]].map(|r| r),
            2 => [[x * c, x * s, 0., x * (-c * (t.x + 0.5) + s * (t.y - 0.5)) + 0.5], [-y * s, y * c, 0., y * (s * (t.x + 0.5) + c * (t.y - 0.5)) + 0.5]],
            _ => [[x * c, x * s, 0., x * (-0.5 * c - (0.5 * s - 0.5) - t.x)], [-y * s, y * c, 0., y * (-0.5 * c + (0.5 * s - 0.5) + t.y) + 1.]],
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub texture: String,
    pub palette: String,
    pub wrap: [u32; 2],
    pub min: u32,
    pub mag: u32,
    pub lod_bias: f32,
    pub srt: Srt,
    /// 0 plain coordinates, 1 mirror-like, 2 projected, 3 and 4 from lights
    pub map: u8,
    pub effect: [[f32; 4]; 3],
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Channel {
    pub flags: u32,
    pub mat: [u8; 4],
    pub amb: [u8; 4],
    pub color: u32,
    pub alpha: u32,
}
#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    pub texgens: u8,
    pub channels: u8,
    pub stages: u8,
    pub indirect: u8,
    /// 0 both sides, 1 back only, 2 front only, 3 nothing
    pub cull: u32,
    pub see_through: bool,
    pub light_set: i8,
    pub fog: i8,
    pub tex_mode: u32,
    pub layers: Vec<Layer>,
    pub chan: [Channel; 2],
    /// Graphics registers as the material and its shader leave them.
    pub bp: Box<[u32; 256]>,
    /// The four TEV colour registers and four constants, as signed values.
    pub reg: [[i16; 4]; 4],
    pub konst: [[i16; 4]; 4],
    pub texgen: [u32; 8],
}
#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub scale: Vec3,
    pub rot: Vec3,
    pub trans: Vec3,
    pub billboard: u32,
    pub inverse: Mat4,
}
#[derive(Clone)]
pub struct Model {
    pub name: String,
    pub verts: Vec<Vert>,
    pub index: Vec<u32>,
    pub draws: Vec<Draw>,
    pub materials: Vec<Material>,
    pub bones: Vec<Bone>,
    /// One matrix per vertex group, for the pose the model was saved in.
    pub nodes: Vec<Mat4>,
    pub images: BTreeMap<String, Arc<Image>>,
    pub missing: Vec<String>,
    pub anims: Anims,
    /// The bone of every vertex group, and the groups that mix several.
    rigid: Vec<Option<usize>>, mixed: Vec<(usize, Vec<(usize, f32)>)>,
    pub min: Vec3,
    pub max: Vec3,
}

fn gx(dl: &[u8], bp: &mut [u32; 256], xf: &mut dyn FnMut(usize, u32), cp: &mut dyn FnMut(u8, u32), tev: &mut dyn FnMut(usize, u32)) {
    let mut i = 0;
    let mut mask = 0xFF_FFFF;
    let w = |i: usize| dl.get(i..i + 4).map_or(0, |x| u32::from_be_bytes(x.try_into().unwrap()));
    while i < dl.len() {
        match dl[i] {
            0x61 => {
                let v = w(i + 1);
                let (r, v) = ((v >> 24) as usize, v & 0xFF_FFFF);
                if r == 0xFE { mask = v } else {
                    if (0xE0..0xE8).contains(&r) { tev(r - 0xE0, v) } else { bp[r] = bp[r] & !mask | v & mask }
                    mask = 0xFF_FFFF;
                }
                i += 5;
            }
            0x10 => {
                let h = w(i + 1);
                let n = (h >> 16) as usize + 1;
                (0..n).for_each(|k| xf((h & 0xFFFF) as usize + k, w(i + 5 + 4 * k)));
                i += 5 + 4 * n;
            }
            0x08 => { cp(dl.get(i + 1).copied().unwrap_or(0), w(i + 2)); i += 6; }
            0 => i += 1,
            _ => break,
        }
    }
}

impl Model {
    /// `other` finds textures that live in another file.
    pub fn load(brres: &Brres, name: Option<&str>, other: &dyn Fn(&str) -> Option<Arc<Image>>) -> Res<Self> {
        let b = B(&brres.bytes);
        let f = brres.list("3DModels(NW4R)").find(|f| name.is_none_or(|n| n == f.name)).ok_or("There's no 3D model in this file.")?;
        let m = f.at;
        let ver = b.u32(m + 8)?;
        let count = match ver { 11.. => 14, 10 => 14, _ => 11 };
        let sec = |i: usize| -> Res<Vec<(String, usize)>> { match b.u32(m + 0x10 + i * 4)? { 0 => Ok(vec![]), o => b.dict(m + o as usize) } };
        let k = if ver >= 10 { [0, 1, 2, 3, 4, 5, 8, 10] } else { [0, 1, 2, 3, 4, 5, 6, 8] };
        let info = m + 0x10 + count * 4 + 4;
        let tex_mode = b.u32(info + 12)?;
        // ---- bones
        let bdict = sec(k[1])?;
        let place: BTreeMap<usize, usize> = bdict.iter().enumerate().map(|(i, x)| (x.1, i)).collect();
        let mut bones = vec![];
        for (n, o) in &bdict {
            let p = b.i32(o + 0x5C)?;
            let r = |j: usize| Ok::<_, String>(glam::vec4(b.f32(o + 0xA0 + j * 16)?, b.f32(o + 0xA4 + j * 16)?, b.f32(o + 0xA8 + j * 16)?, b.f32(o + 0xAC + j * 16)?));
            bones.push(Bone {
                name: n.clone(),
                parent: (p != 0).then(|| place.get(&((*o as i64 + p as i64) as usize)).copied()).flatten(),
                scale: b.v3(o + 0x20)?, rot: b.v3(o + 0x2C)?, trans: b.v3(o + 0x38)?,
                billboard: b.u32(o + 0x18)?,
                inverse: Mat4::from_cols(r(0)?, r(1)?, r(2)?, glam::Vec4::W).transpose(),
            });
        }
        let world = pose(&bones);
        let table = info + b.u32(info + 0x24)? as usize;
        let nn = b.u32(table)? as usize;
        if nn > 4096 { return Err("The model has too many bones.".into()); }
        let mut nodes = vec![Mat4::IDENTITY; nn.max(1)];
        let mut rigid = vec![None; nn];
        for i in 0..nn {
            let x = b.i32(table + 4 + i * 4)?;
            if x >= 0 && (x as usize) < bones.len() { nodes[i] = world[x as usize]; rigid[i] = Some(x as usize); }
        }
        // ---- what gets drawn, and mixed bones
        let mut plan = vec![];
        let mut mixed = vec![];
        for (n, o) in sec(k[0])? {
            let mut i = o;
            loop {
                match b.u8(i)? {
                    2 => i += 5,
                    3 => {
                        let (id, c) = (b.u16(i + 1)?, b.u8(i + 3)? as usize);
                        let mut sum = Mat4::ZERO;
                        let mut parts = vec![];
                        for j in 0..c {
                            let (z, w) = (b.u16(i + 4 + j * 6)?, b.f32(i + 6 + j * 6)?);
                            if let Some(Some(x)) = rigid.get(z) { sum += world[*x] * bones[*x].inverse * w; parts.push((*x, w)); }
                        }
                        if let Some(q) = nodes.get_mut(id) { *q = sum; mixed.push((id, parts)); }
                        i += 4 + c * 6;
                    }
                    4 => { plan.push((b.u16(i + 1)?, b.u16(i + 3)?, b.u8(i + 7)?, n == "DrawXlu")); i += 8; }
                    5 | 6 => i += 5,
                    _ => break,
                }
            }
        }
        // ---- vertex data
        let (vd, nd, cd, ud) = (sec(k[2])?, sec(k[3])?, sec(k[4])?, sec(k[5])?);
        let nums = |o: usize, comps: usize| -> Res<Vec<Vec<f32>>> {
            let (ty, div, stride, n) = (b.u32(o + 0x18)?, b.u8(o + 0x1C)?, b.u8(o + 0x1D)? as usize, b.u16(o + 0x1E)?);
            let d = o + b.u32(o + 8)? as usize;
            let s = 1. / (1u64 << div.min(31)) as f32;
            (0..n).map(|i| (0..comps).map(|c| { let p = d + i * stride; Ok(match ty { 0 => b.u8(p + c)? as f32 * s, 1 => b.u8(p + c)? as i8 as f32 * s, 2 => b.u16(p + c * 2)? as f32 * s, 3 => b.i16(p + c * 2)? as f32 * s, _ => b.f32(p + c * 4)? }) }).collect()).collect()
        };
        let pos: Vec<_> = vd.iter().map(|x| nums(x.1, if b.u32(x.1 + 0x14)? == 0 { 2 } else { 3 })).collect::<Res<_>>()?;
        let nrm: Vec<_> = nd.iter().map(|x| nums(x.1, 3)).collect::<Res<_>>()?;
        let uvs: Vec<_> = ud.iter().map(|x| nums(x.1, if b.u32(x.1 + 0x14)? == 0 { 1 } else { 2 })).collect::<Res<_>>()?;
        let col: Vec<Vec<[u8; 4]>> = cd.iter().map(|x| {
            let (o, ty, st, n) = (x.1, b.u32(x.1 + 0x18)?, b.u8(x.1 + 0x1C)? as usize, b.u16(x.1 + 0x1E)?);
            let d = o + b.u32(o + 8)? as usize;
            (0..n).map(|i| { let p = d + i * st; let s = |v: u32, k: u32| { let c = v >> k & 63; (c << 2 | c >> 4) as u8 }; Ok(match ty {
                0 => { let v = b.u16(p)? as u32; let (r, g, l) = (v >> 11, v >> 5 & 63, v & 31); [(r << 3 | r >> 2) as u8, (g << 2 | g >> 4) as u8, (l << 3 | l >> 2) as u8, 255] }
                1 | 2 => [b.u8(p)?, b.u8(p + 1)?, b.u8(p + 2)?, 255],
                3 => { let v = b.u16(p)?; [12, 8, 4, 0].map(|k| (v >> k & 15) as u8 * 17) }
                4 => { let v = (b.u8(p)? as u32) << 16 | b.u16(p + 1)? as u32; [s(v, 18), s(v, 12), s(v, 6), s(v, 0)] }
                _ => b.n::<4>(p)?,
            }) }).collect()
        }).collect::<Res<_>>()?;
        // ---- meshes
        let (mut verts, mut index, mut draws) = (Vec::<Vert>::new(), Vec::<u32>::new(), vec![]);
        let shapes = sec(k[7])?;
        let mut made: BTreeMap<usize, (u32, u32)> = BTreeMap::new();
        let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
        for (mat, shape, priority, xlu) in plan {
            let Some((oname, o)) = shapes.get(shape) else { continue };
            let o = *o;
            if b.u32(o + 0x34)? & 2 != 0 { continue; }
            let (first, n) = match made.get(&shape) { Some(x) => *x, None => {
                let first = index.len() as u32;
                let base = b.i32(o + 8)?;
                let (lo, hi) = layout(b, o)?;
                let id = |at: usize| Ok::<_, String>(b.i16(o + at)?);
                let get = |v: i32, len: usize| (v >= 0 && (v as usize) < len).then_some(v as usize);
                let (ip, inn) = (get(id(0x48)?, pos.len()), get(id(0x4A)?, nrm.len()));
                let ic = [get(id(0x4C)?, col.len()), get(id(0x4E)?, col.len())];
                let mut it = [None; 8];
                for (j, x) in it.iter_mut().enumerate() { *x = get(id(0x50 + j * 2)?, uvs.len()); }
                let dl = o + 0x24 + b.u32(o + 0x2C)? as usize;
                let end = (dl + b.u32(o + 0x28)? as usize).min(brres.bytes.len());
                let mut slot = [0u32; 32];
                let mut i = dl;
                while i < end {
                    let op = b.u8(i)?;
                    match op {
                        0x20 => { let (x, a) = (b.u16(i + 1)?, b.u16(i + 3)? & 0xFFF); if let Some(s) = slot.get_mut(a / 12) { *s = x as u32; } i += 5; }
                        0x28 | 0x30 | 0x38 => i += 5,
                        0x08 => i += 6,
                        0x61 => i += 5,
                        0x80..=0xBF => {
                            let n = b.u16(i + 1)?;
                            i += 3;
                            let start = verts.len() as u32;
                            for _ in 0..n {
                                let mut v = Vert { c0: [255; 4], c1: [255; 4], node: base.max(0) as u32, nrm: [0., 1., 0.], ..Default::default() };
                                if lo & 1 == 1 { v.node = slot[(b.u8(i)? as usize / 3).min(31)]; i += 1; }
                                for t in 1..9 { i += (lo >> t & 1) as usize; }
                                let mut idx = |ty: u32| -> Res<Option<usize>> { Ok(match ty { 0 => None, 2 => { i += 1; Some(b.u8(i - 1)? as usize) } 3 => { i += 2; Some(b.u16(i - 2)?) } _ => return Err("This model stores its points in a way the studio can't read yet.".into()) }) };
                                if let (Some(x), Some(a)) = (idx(lo >> 9 & 3)?, ip) { if let Some(p) = pos[a].get(x) { v.pos = [p[0], p[1], p.get(2).copied().unwrap_or(0.)]; } }
                                if let (Some(x), Some(a)) = (idx(lo >> 11 & 3)?, inn) { if let Some(p) = nrm[a].get(x) { v.nrm = [p[0], p[1], p[2]]; } }
                                if let (Some(x), Some(a)) = (idx(lo >> 13 & 3)?, ic[0]) { if let Some(p) = col[a].get(x) { v.c0 = *p; } }
                                if let (Some(x), Some(a)) = (idx(lo >> 15 & 3)?, ic[1]) { if let Some(p) = col[a].get(x) { v.c1 = *p; } }
                                for t in 0..8 { if let (Some(x), Some(a)) = (idx(hi >> (t * 2) & 3)?, it[t]) { if let (Some(p), true) = (uvs[a].get(x), t < 4) { v.uv[t] = [p[0], p.get(1).copied().unwrap_or(0.)]; } } }
                                if v.node as usize >= nodes.len() { v.node = 0; }
                                let w = nodes[v.node as usize].transform_point3(v.pos.into());
                                min = min.min(w); max = max.max(w);
                                verts.push(v);
                            }
                            let n = n as u32;
                            let mut t = |a: u32, b: u32, c: u32| index.extend([start + a, start + b, start + c]);
                            match op & 0xF8 {
                                0x80 | 0x88 => (0..n / 4).for_each(|q| { t(q * 4, q * 4 + 1, q * 4 + 2); t(q * 4, q * 4 + 2, q * 4 + 3) }),
                                0x90 => (0..n / 3).for_each(|q| t(q * 3, q * 3 + 1, q * 3 + 2)),
                                0x98 => (2..n).for_each(|q| if q % 2 == 0 { t(q - 2, q - 1, q) } else { t(q - 1, q - 2, q) }),
                                0xA0 => (2..n).for_each(|q| t(0, q - 1, q)),
                                _ => {}
                            }
                        }
                        0 => i += 1,
                        _ => return Err("This model has drawing commands the studio can't read.".into()),
                    }
                }
                let r = (first, index.len() as u32 - first);
                made.insert(shape, r);
                r
            } };
            draws.push(Draw { material: mat, first, count: n, see_through: xlu, priority, object: oname.clone() });
        }
        // ---- materials
        let mut materials = vec![];
        for (name, o) in sec(k[6])? {
            let mut bp = Box::new([0u32; 256]);
            let (mut reg, mut konst, mut texgen) = ([[0i16; 4]; 4], [[0i16; 4]; 4], [0u32; 8]);
            let mut tev = |r: usize, v: u32| {
                let s = |x: u32| ((x & 0x7FF) as i16) << 5 >> 5;
                let to = if v >> 23 & 1 == 1 { &mut konst } else { &mut reg }.get_mut(r / 2).unwrap();
                if r % 2 == 0 { to[0] = s(v); to[3] = s(v >> 12); } else { to[2] = s(v); to[1] = s(v >> 12); }
            };
            let sh = b.rel(o, o + 0x28)?;
            gx(brres.bytes.get(sh + 0x20..(sh + 0x200).min(brres.bytes.len())).unwrap_or_default(), &mut bp, &mut |_, _| {}, &mut |_, _| {}, &mut |_, _| {});
            let d = o + b.u32(o + if ver >= 10 { 0x3C } else { 0x38 })? as usize;
            gx(brres.bytes.get(d..(d + 0x180).min(brres.bytes.len())).unwrap_or_default(), &mut bp, &mut |r, v| if (0x1040..0x1048).contains(&r) { texgen[r - 0x1040] = v }, &mut |_, _| {}, &mut tev);
            let mut layers = vec![];
            let lo = o + b.u32(o + 0x30)? as usize;
            for i in 0..(b.u32(o + 0x2C)? as usize).min(8) {
                let l = lo + i * 0x34;
                let s = o + 0x1B0 + i * 20;
                let e = o + 0x250 + i * 52;
                let mut effect = [[0.; 4]; 3];
                for r in 0..3 { for c in 0..4 { effect[r][c] = b.f32(e + 4 + (r * 4 + c) * 4)?; } }
                let str_at = |x: usize| Ok::<_, String>(if b.u32(x)? == 0 { String::new() } else { b.text(b.rel(l, x)?) });
                layers.push(Layer { texture: str_at(l)?, palette: str_at(l + 4)?, wrap: [b.u32(l + 0x18)?, b.u32(l + 0x1C)?], min: b.u32(l + 0x20)?, mag: b.u32(l + 0x24)?, lod_bias: b.f32(l + 0x28)?,
                    srt: Srt { scale: Vec2::new(b.f32(s)?, b.f32(s + 4)?), rot: b.f32(s + 8)?, trans: Vec2::new(b.f32(s + 12)?, b.f32(s + 16)?) }, map: b.u8(e + 2)?, effect });
            }
            let ch = |i: usize| -> Res<Channel> { let c = o + 0x3F0 + i * 20; Ok(Channel { flags: b.u32(c)?, mat: b.n(c + 4)?, amb: b.n(c + 8)?, color: b.u32(c + 12)?, alpha: b.u32(c + 16)? }) };
            materials.push(Material { name, texgens: b.u8(o + 0x14)?.min(8), channels: b.u8(o + 0x15)?, stages: b.u8(o + 0x16)?.min(16), indirect: b.u8(o + 0x17)?.min(4), cull: b.u32(o + 0x18)?, see_through: b.u32(o + 0x10)? >> 31 == 1,
                light_set: b.u8(o + 0x1D)? as i8, fog: b.u8(o + 0x1E)? as i8, tex_mode: b.u32(o + 0x1AC).unwrap_or(tex_mode).min(2), layers, chan: [ch(0)?, ch(1)?], bp, reg, konst, texgen });
        }
        draws.retain(|d| d.material < materials.len() && d.count > 0);
        // ---- pictures
        let own = brres.textures();
        let (mut images, mut missing) = (BTreeMap::new(), vec![]);
        for l in materials.iter().flat_map(|m| &m.layers) {
            if l.texture.is_empty() || images.contains_key(&l.texture) || missing.contains(&l.texture) { continue; }
            match own.iter().find(|t| t.name == l.texture).and_then(|t| brres.image(t, &l.palette).ok()).map(Arc::new).or_else(|| other(&l.texture)) {
                Some(i) => _ = images.insert(l.texture.clone(), i),
                None => missing.push(l.texture.clone()),
            }
        }
        let mut anims = Anims::load(brres, &f.name);
        if anims.motion.as_ref().is_some_and(|a| !a.tracks.iter().any(|t| bones.iter().any(|b| b.name == t.bone))) { anims.motion = None; }
        // pictures that only show up later
        for n in anims.swaps.iter().flat_map(|a| &a.tracks).flat_map(|t| &t.steps) {
            if !n.1.is_empty() && !images.contains_key(&n.1) && let Some(i) = own.iter().find(|t| t.name == n.1).and_then(|t| brres.image(t, &n.2).ok()).map(Arc::new).or_else(|| other(&n.1)) { images.insert(n.1.clone(), i); }
        }
        if min.x > max.x { (min, max) = (Vec3::ZERO, Vec3::ZERO); }
        Ok(Model { name: f.name.clone(), verts, index, draws, materials, bones, nodes, images, missing, anims, rigid, mixed, min, max })
    }
    /// Texture matrix for a layer at a time in seconds.
    pub fn layer_rows(&self, mat: usize, layer: usize, time: f32) -> [[f32; 4]; 2] {
        let m = &self.materials[mat];
        let (mut s, mut mode) = (m.layers[layer].srt, m.tex_mode);
        for a in &self.anims.slides {
            let Some(t) = a.tracks.iter().find(|t| t.layer == layer && t.material == m.name) else { continue };
            let f = anim::frame(time, a.frames);
            let c = |i: usize| t.curves[i].at(f);
            s = Srt { scale: Vec2::new(c(0), c(1)), rot: c(2), trans: Vec2::new(c(3), c(4)) };
            mode = a.mode;
        }
        s.rows(mode)
    }
    /// Vertex groups at a time, if the model moves.
    pub fn moving(&self, time: f32) -> Option<Vec<Mat4>> {
        let a = self.anims.motion.as_ref()?;
        let bones = a.pose(&self.bones, anim::frame(time, a.frames));
        let world = pose(&bones);
        let mut n = self.nodes.clone();
        for (i, r) in self.rigid.iter().enumerate() { if let Some(r) = r { n[i] = world[*r]; } }
        for (id, parts) in &self.mixed { n[*id] = parts.iter().fold(Mat4::ZERO, |a, (x, w)| a + world[*x] * self.bones[*x].inverse * *w); }
        Some(n)
    }
    /// The space it takes, through all of its movement: a saved pose may be much smaller than what is seen.
    pub fn room(&self) -> (Vec3, Vec3) {
        let Some(a) = &self.anims.motion else { return (self.min, self.max) };
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for k in 0..8 {
            let Some(n) = self.moving(a.frames as f32 / 60. * k as f32 / 8.) else { continue };
            for v in &self.verts { let p = n[v.node as usize].transform_point3(v.pos.into()); if p.is_finite() { lo = lo.min(p); hi = hi.max(p); } }
        }
        if lo.x > hi.x { (self.min, self.max) } else { (lo, hi) }
    }
    /// Stops it in the moment it is seen best: some only grow, or fly in, while they move.
    pub fn hold(&mut self) {
        let Some(frames) = self.anims.motion.as_ref().map(|a| a.frames) else { return };
        let best = (0..8).filter_map(|k| {
            let n = self.moving(frames as f32 / 60. * k as f32 / 8.)?;
            let (lo, hi) = self.verts.iter().map(|v| n[v.node as usize].transform_point3(v.pos.into())).filter(|p| p.is_finite()).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |a, p| (a.0.min(p), a.1.max(p)));
            (lo.x <= hi.x).then(|| ((hi - lo).length(), n, lo, hi))
        }).reduce(|a, b| if b.0 > a.0 * 1.3 { b } else { a });
        if let Some((_, n, lo, hi)) = best { (self.nodes, self.min, self.max) = (n, lo, hi); self.anims.motion = None; }
    }
    /// The picture a layer wears at a time, if it changes.
    pub fn wears(&self, mat: usize, layer: usize, time: f32) -> Option<&str> {
        let m = &self.materials[mat].name;
        self.anims.swaps.iter().find_map(|a| a.tracks.iter().find(|t| t.layer == layer && t.material == *m)?.at(anim::frame(time, a.frames)).map(|s| s.1.as_str())).filter(|n| !n.is_empty())
    }
    /// The material with its colours at a time.
    pub fn tinted(&self, mat: usize, time: f32) -> Option<Material> {
        let m = &self.materials[mat];
        let l: Vec<_> = self.anims.tints.iter().flat_map(|a| a.tracks.iter().filter(|t| t.material == m.name).map(move |t| (a.frames, t))).collect();
        if l.is_empty() { return None; }
        let mut m = m.clone();
        for (n, t) in l {
            let Some(c) = t.colours.get(anim::frame(time, n) as usize).or(t.colours.last()) else { continue };
            let mix = |old: [u8; 4]| (u32::from_be_bytes(old) & t.mask | c).to_be_bytes();
            let mix16 = |old: [i16; 4]| if t.mask == 0 { c.to_be_bytes().map(i16::from) } else { mix(old.map(|x| x.clamp(0, 255) as u8)).map(i16::from) };
            match t.target { 0 | 1 => m.chan[t.target].mat = mix(m.chan[t.target].mat), 2 | 3 => m.chan[t.target - 2].amb = mix(m.chan[t.target - 2].amb), 4..=6 => m.reg[t.target - 3] = mix16(m.reg[t.target - 3]), _ => m.konst[t.target - 7] = mix16(m.konst[t.target - 7]) }
        }
        Some(m)
    }
}
pub fn pose(bones: &[Bone]) -> Vec<Mat4> {
    let mut out: Vec<Mat4> = Vec::with_capacity(bones.len());
    for (i, b) in bones.iter().enumerate() {
        let r = b.rot * (std::f32::consts::PI / 180.);
        let l = Mat4::from_scale_rotation_translation(b.scale, Quat::from_euler(EulerRot::ZYX, r.z, r.y, r.x), b.trans);
        out.push(match b.parent { Some(p) if p < i => out[p] * l, _ => l });
    }
    out
}
/// How the corners of a shape are stored. Its own setup commands say so, and the game goes by them: the numbers in its
/// header are wrong in models of some programs.
pub(crate) fn layout(b: B, o: usize) -> Res<(u32, u32)> {
    let (mut lo, mut hi) = (b.u32(o + 12)?, b.u32(o + 16)?);
    let mut i = o + 0x18 + b.u32(o + 0x20)? as usize; let end = i + (b.u32(o + 0x18)? as usize).min(0x100);
    while i < end { match b.u8(i)? {
        0 => i += 1,
        8 => { match b.u8(i + 1)? { 0x50 => lo = b.u32(i + 2)?, 0x60 => hi = b.u32(i + 2)?, _ => {} } i += 6; }
        0x10 => i += 5 + 4 * (b.u16(i + 1)? as usize + 1),
        0x61 => i += 5,
        _ => break,
    } }
    Ok((lo, hi))
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A picture stored with a list of colours is swapped for one without; the others stay as they were.
    #[test]
    fn palette_pictures_can_be_replaced() {
        let mut s = crate::scene::Scene::default(); let m = s.mat(crate::scene::Mat::plain("wood", [1.; 4])); s.cube("crate", m, glam::Mat4::IDENTITY, glam::Vec3::splat(100.), 50.);
        let mut b = Brres::parse(&s.brres("course", 512).unwrap()).unwrap();
        for (n, c) in [("one", [10, 200, 30, 255]), ("two", [200, 10, 30, 255])] { b.put(crate::mdl::PICTURES, n, Some(&crate::anim::new_picture(n, &Image::plain(32, 32, c), 14).unwrap())).unwrap(); }
        let at = b.list(crate::mdl::PICTURES).find(|f| f.name == "one").unwrap().at;
        b.bytes[at + 0x20..at + 0x24].copy_from_slice(&9u32.to_be_bytes());
        for (new, format) in [([0, 0, 255, 255], 14), ([0, 0, 255, 100], 5)] {
            let mut c = Brres::parse(&b.bytes).unwrap(); c.set_image("one", &Image::plain(32, 32, new)).unwrap(); let c = Brres::parse(&c.bytes).unwrap(); let l = c.textures();
            let one = l.iter().find(|t| t.name == "one").unwrap(); assert_eq!(one.format, format); let p = c.image(one, "").unwrap().rgba; assert!(p[2] > 240 && p[1] < 10 && p[3].abs_diff(new[3]) < 20, "{:?}", &p[..4]);
            let two = l.iter().find(|t| t.name == "two").unwrap(); assert!(c.image(two, "").unwrap().rgba[0] > 190);
        }
    }
}
