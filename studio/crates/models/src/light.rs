//! Light and shade worked out ahead of time and kept in the colours of the points, as the game's own tracks do.
use glam::Vec3;
use rayon::prelude::*;

use crate::scene::Scene;

struct Knot { lo: Vec3, hi: Vec3, a: u32, n: u32 }
/// Triangles sorted so that a ray only has to try a few.
pub struct Rays { knots: Vec<Knot>, tris: Vec<[Vec3; 3]> }
impl Rays {
    pub fn new(mut t: Vec<[Vec3; 3]>) -> Self { let mut k = vec![]; let n = t.len(); if n > 0 { Self::cut(&mut k, &mut t, 0, n); } Self { knots: k, tris: t } }
    fn cut(k: &mut Vec<Knot>, all: &mut [[Vec3; 3]], from: usize, to: usize) -> u32 {
        let (lo, hi) = all[from..to].iter().flatten().fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(*p), a.1.max(*p)));
        let me = k.len(); k.push(Knot { lo, hi, a: from as u32, n: (to - from) as u32 });
        if to - from > 6 {
            let s = hi - lo; let ax = if s.x > s.y && s.x > s.z { 0 } else if s.y > s.z { 1 } else { 2 };
            let mid = (from + to) / 2;
            all[from..to].select_nth_unstable_by(mid - from, |a, b| (a[0][ax] + a[1][ax] + a[2][ax]).total_cmp(&(b[0][ax] + b[1][ax] + b[2][ax])));
            Self::cut(k, all, from, mid);
            let right = Self::cut(k, all, mid, to);
            k[me].a = right; k[me].n = 0;
        }
        me as u32
    }
    /// Distance to the first thing hit, if any is closer than `far`.
    pub fn hit(&self, o: Vec3, d: Vec3, far: f32) -> Option<f32> {
        if self.knots.is_empty() { return None; }
        let inv = d.recip(); let mut best = far; let mut any = false;
        let mut todo = [0u32; 64]; let mut n = 1;
        while n > 0 {
            n -= 1; let i = todo[n]; let k = &self.knots[i as usize];
            let (a, b) = ((k.lo - o) * inv, (k.hi - o) * inv);
            let (t0, t1) = (a.min(b).max_element().max(0.), a.max(b).min_element().min(best));
            if !(t0 <= t1) { continue; }
            if k.n == 0 { if n < 62 { todo[n] = k.a; todo[n + 1] = i + 1; n += 2; } continue; }
            for t in &self.tris[k.a as usize..(k.a + k.n) as usize] {
                let (e, f) = (t[1] - t[0], t[2] - t[0]); let p = d.cross(f); let det = e.dot(p); if det.abs() < 1e-6 { continue; }
                let s = (o - t[0]) / det; let u = s.dot(p); let q = s.cross(e); let v = d.dot(q); let w = f.dot(q);
                if u >= 0. && v >= 0. && u + v <= 1. && w > 0. && w < best { best = w; any = true; }
            }
        }
        any.then_some(best)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Sun { /** Where the light comes from. */ pub from: Vec3, pub colour: [f32; 3], /** Light in the shade. */ pub shade: [f32; 3], /** How dark corners get, 0 to 1. */ pub corners: f32 }
impl Default for Sun { fn default() -> Self { Self { from: Vec3::new(0.45, 0.8, 0.3), colour: [1., 0.96, 0.88], shade: [0.62, 0.66, 0.76], corners: 0.6 } } }
/// Answers how much light reaches a place.
pub struct Lamp { rays: Rays, sun: Sun, to: Vec3, /** Even directions over the half of the sky. */ sky: Vec<Vec3> }
impl Lamp {
    pub fn new(rays: Rays, sun: Sun) -> Self { let sky = (0..24).map(|i| { let (y, a) = (1. - (i as f32 + 0.5) / 24., i as f32 * 2.399_963); let r = (1. - y * y).sqrt(); Vec3::new(a.cos() * r, a.sin() * r, y) }).collect(); Self { rays, to: sun.from.normalize_or(Vec3::Y), sun, sky } }
    pub fn at(&self, pos: Vec3, n: Vec3) -> [f32; 3] {
        let (rays, sun, to) = (&self.rays, &self.sun, self.to); let n = n.normalize_or(Vec3::Y);
        let o = pos + n * 12.;
        let direct = n.dot(to).max(0.).powf(0.8);
        // a few rays side by side make the edge of a shadow soft
        let (a, b) = n.any_orthonormal_pair();
        let open = if direct > 0. { (0..4).filter(|k| { let d = (to + (a * [1., -1., 1., -1.][*k as usize] + b * [1., 1., -1., -1.][*k as usize]) * 0.02).normalize(); rays.hit(o, d, 1e6).is_none() }).count() as f32 / 4. } else { 0. };
        let mut free = 0.;
        for d in &self.sky { let d = (a * d.x + b * d.y + n * d.z).normalize(); free += rays.hit(o, d, 2500.).map_or(1., |t| (t / 2500.).powf(0.7)); }
        let ao = 1. - sun.corners * (1. - free / self.sky.len() as f32);
        std::array::from_fn(|k| (sun.shade[k] * ao * (0.85 + 0.15 * n.y) + (sun.colour[k] - sun.shade[k] * 0.85).max(0.) * direct * open).min(1.))
    }
}
/// Colours every point of the scene by how much light reaches it. Colours that are already there stay in.
pub fn bake(s: &mut Scene, sun: &Sun, skip: &(dyn Fn(&str) -> bool + Sync)) {
    let solid: Vec<bool> = s.parts.iter().map(|p| !skip(&p.name) && !skip(&s.mats[p.mat].name) && s.mats[p.mat].clear.unwrap_or(0) != 2).collect();
    let lamp = Lamp::new(Rays::new(s.parts.iter().zip(&solid).filter(|x| *x.1).flat_map(|(p, _)| p.tris.iter().map(|t| t.map(|v| v.pos))).collect()), *sun);
    for (p, _) in s.parts.iter_mut().zip(&solid).filter(|x| *x.1) {
        // points at the same place and looking the same way get the same light
        let key = |v: &crate::scene::Point| (v.pos.to_array().map(|x| (x * 4.) as i64), v.nrm.to_array().map(|x| (x * 32.) as i8));
        let mut list: Vec<_> = p.tris.iter().flatten().map(|v| (key(v), v.pos, v.nrm)).collect();
        list.sort_by_key(|x| x.0); list.dedup_by_key(|x| x.0);
        let lit: Vec<[f32; 3]> = list.par_iter().map(|(_, pos, n)| lamp.at(*pos, *n)).collect();
        for v in p.tris.iter_mut().flatten() { if let Ok(i) = list.binary_search_by_key(&key(v), |x| x.0) { for k in 0..3 { v.col[k] = (v.col[k] as f32 * lit[i][k]) as u8; } } }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Mat;
    #[test]
    fn there_is_shade_under_a_table() {
        let mut s = Scene::default(); let m = s.mat(Mat::plain("m", [1.; 4]));
        for x in -5..5 { for z in -5..5 { let f = |a: i32, b: i32| Vec3::new((x + a) as f32 * 200., 0., (z + b) as f32 * 200.); s.quad("floor", m, [f(0, 0), f(0, 1), f(1, 1), f(1, 0)], [glam::Vec2::ZERO; 4], [255; 4]); } }
        s.cube("table", m, glam::Mat4::from_translation(Vec3::Y * 300.), Vec3::new(500., 40., 500.), 100.);
        bake(&mut s, &Sun { from: Vec3::Y, ..Default::default() }, &|_| false);
        let at = |p: Vec3| s.parts[0].tris.iter().flatten().find(|v| v.pos == p).unwrap().col[0];
        assert!(at(Vec3::ZERO) < 160 && at(Vec3::new(1000., 0., 1000.)) > 235, "{} {}", at(Vec3::ZERO), at(Vec3::new(1000., 0., 1000.)));
    }
}
