//! TEST25D v5 Presenter (Rust, cozy studio + voice/captions, z-buffered) - 2.5D proof-of-look for Faza Clips.
//! Flat 2D hooded stickman cutout inside a hand-painted-feel 3D animator's studio.
//! Original design: warm cream/wood palette, arched window, plants, lanterns.
//! Zero dependencies: own software rasterizer, PPM frames -> ffmpeg MP4.
//! Public-repo safe: no tokens/secrets.
use std::fs;
use std::path::PathBuf;

const W: usize = 1080;
const H: usize = 1920;
const SS: usize = 2; // supersample for antialiasing
const FPS: f64 = 30.0;
const DUR: f64 = 7.0; // default when no timings file is given

// ---- narration timings (optional file: DUR / WORD s e line text / MOUTH v...) ----
struct Timing { dur: f64, words: Vec<(f64, f64, usize, String)>, mouth: Vec<f64> }
static TIMING: std::sync::OnceLock<Option<Timing>> = std::sync::OnceLock::new();
fn timing() -> Option<&'static Timing> { TIMING.get().and_then(|o| o.as_ref()) }
fn dur() -> f64 { timing().map(|t| t.dur).unwrap_or(DUR) }
fn word_start(needle: &str) -> Option<f64> {
    timing()?.words.iter().find(|w| w.3.to_lowercase().contains(needle)).map(|w| w.0)
}
fn load_timing(path: &str) {
    let txt = fs::read_to_string(path).expect("timings file");
    let (mut d, mut words, mut mouth) = (DUR, Vec::new(), Vec::new());
    for line in txt.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first().copied() {
            Some("DUR") => d = f[1].parse().unwrap(),
            Some("WORD") => words.push((f[1].parse().unwrap(), f[2].parse().unwrap(),
                                        f[3].parse().unwrap(), f[4].to_string())),
            Some("MOUTH") => mouth = f[1..].iter().map(|v| v.parse().unwrap()).collect(),
            _ => {}
        }
    }
    let _ = TIMING.set(Some(Timing { dur: d, words, mouth }));
}
const INK: [u8; 3] = [78, 52, 36]; // soft brown ink outline

type V3 = [f64; 3];
type Col = [u8; 3];

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn mul(a: V3, s: f64) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 { let l = dot(a, a).sqrt(); mul(a, 1.0 / l) }
fn rot_y(p: V3, a: f64) -> V3 {
    let (c, s) = (a.cos(), a.sin());
    [c * p[0] + s * p[2], p[1], -s * p[0] + c * p[2]]
}
fn rot_z(p: V3, a: f64) -> V3 {
    let (c, s) = (a.cos(), a.sin());
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

// ---------- framebuffer ----------
struct FB { w: usize, h: usize, px: Vec<Col>, zbuf: Vec<f64>, zgate: Option<f64> }
impl FB {
    fn new(w: usize, h: usize, c: Col) -> Self { FB { w, h, px: vec![c; w * h], zbuf: vec![0.0; w * h], zgate: None } } // zbuf stores inverse depth (1/z), larger = nearer
    // presenter plane gate: skip pixels where scene geometry is nearer
    fn gated(&self, idx: usize) -> bool {
        match self.zgate { Some(g) => self.zbuf[idx] > 1.0 / (g - 0.01), None => false }
    }
    fn set(&mut self, x: i32, y: i32, c: Col) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let idx = y as usize * self.w + x as usize;
            if !self.gated(idx) { self.px[idx] = c; }
        }
    }
    fn blend(&mut self, x: i32, y: i32, c: Col, a: f64) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            if self.gated(i) { return; }
            for k in 0..3 {
                self.px[i][k] = (self.px[i][k] as f64 * (1.0 - a) + c[k] as f64 * a) as u8;
            }
        }
    }
    fn fill_poly(&mut self, pts: &[(f64, f64)], c: Col) {
        if pts.len() < 3 { return; }
        let miny = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor() as i32;
        let maxy = pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as i32;
        for y in miny..=maxy {
            let yc = y as f64 + 0.5;
            let mut xs = Vec::new();
            for i in 0..pts.len() {
                let (x0, y0) = pts[i];
                let (x1, y1) = pts[(i + 1) % pts.len()];
                if (y0 <= yc && y1 > yc) || (y1 <= yc && y0 > yc) {
                    xs.push(x0 + (yc - y0) / (y1 - y0) * (x1 - x0));
                }
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for pair in xs.chunks(2) {
                if pair.len() == 2 {
                    if y >= 0 && (y as usize) < self.h {
                        let xa = (pair[0].ceil() as i32).max(0);
                        let xb = (pair[1].floor() as i32).min(self.w as i32 - 1);
                        if xb >= xa {
                            let row = y as usize * self.w;
                            for x in xa..=xb {
                                let idx = row + x as usize;
                                if !self.gated(idx) { self.px[idx] = c; }
                            }
                        }
                    }
                }
            }
        }
    }
    // Depth-tested polygon: per-pixel interpolated camera depth. This is the
    // temporal-stability fix: painter's-algorithm sort order flipped between
    // near-equal-depth boxes frame to frame (curtain blocks, small props
    // popping in/out as the camera creeps); a z-buffer cannot flip.
    fn fill_poly_z(&mut self, pts: &[(f64, f64, f64)], c: Col) {
        if pts.len() < 3 { return; }
        let miny = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor() as i32;
        let maxy = pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as i32;
        for y in miny..=maxy {
            if y < 0 || y as usize >= self.h { continue; }
            let yc = y as f64 + 0.5;
            // interpolate inverse depth: linear in screen space, unlike z
            // itself (linear-z broke rug-vs-floor at grazing angles)
            let mut xs: Vec<(f64, f64)> = Vec::new();
            for i in 0..pts.len() {
                let (x0, y0, z0) = pts[i];
                let (x1, y1, z1) = pts[(i + 1) % pts.len()];
                if (y0 <= yc && y1 > yc) || (y1 <= yc && y0 > yc) {
                    let f = (yc - y0) / (y1 - y0);
                    xs.push((x0 + f * (x1 - x0), 1.0 / z0 + f * (1.0 / z1 - 1.0 / z0)));
                }
            }
            xs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            for pair in xs.chunks(2) {
                if pair.len() == 2 {
                    let (xa_f, za) = pair[0];
                    let (xb_f, zb) = pair[1];
                    let xa = (xa_f.ceil() as i32).max(0);
                    let xb = (xb_f.floor() as i32).min(self.w as i32 - 1);
                    if xb < xa { continue; }
                    let span = (xb_f - xa_f).max(1e-9);
                    let dz = (zb - za) / span;
                    let mut z = za + dz * (xa as f64 + 0.5 - xa_f);
                    let row = y as usize * self.w;
                    for x in xa..=xb {
                        let idx = row + x as usize;
                        if z >= self.zbuf[idx] - 3e-6 {
                            self.px[idx] = c;
                            if z > self.zbuf[idx] { self.zbuf[idx] = z; }
                        }
                        z += dz;
                    }
                }
            }
        }
    }
    fn ellipse_z(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, c: Col, z: f64) {
        if rx <= 0.0 || ry <= 0.0 { return; }
        let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for y in y0..=y1 {
            if y < 0 || y as usize >= self.h { continue; }
            let dy = (y as f64 + 0.5 - cy) / ry;
            if dy.abs() >= 1.0 { continue; }
            let half = rx * (1.0 - dy * dy).sqrt();
            let (xa, xb) = (((cx - half).ceil() as i32).max(0), ((cx + half).floor() as i32).min(self.w as i32 - 1));
            if xb >= xa {
                let row = y as usize * self.w;
                for x in xa..=xb {
                    let idx = row + x as usize;
                    let iz = 1.0 / z;
                    if iz >= self.zbuf[idx] - 3e-6 {
                        self.px[idx] = c;
                        if iz > self.zbuf[idx] { self.zbuf[idx] = iz; }
                    }
                }
            }
        }
    }
    fn line_z(&mut self, p0: (f64, f64, f64), p1: (f64, f64, f64), wdt: f64, c: Col) {
        let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
        let d = (dx * dx + dy * dy).sqrt().max(0.001);
        let (nx, ny) = (-dy / d * wdt / 2.0, dx / d * wdt / 2.0);
        let steps = ((d / (wdt * 0.6)).ceil() as usize).clamp(1, 64);
        for s in 0..steps {
            let (fa, fb) = (s as f64 / steps as f64, (s + 1) as f64 / steps as f64);
            let a = (p0.0 + dx * fa, p0.1 + dy * fa, p0.2 + (p1.2 - p0.2) * fa);
            let b = (p0.0 + dx * fb, p0.1 + dy * fb, p0.2 + (p1.2 - p0.2) * fb);
            self.fill_poly_z(&[(a.0 + nx, a.1 + ny, a.2), (b.0 + nx, b.1 + ny, b.2),
                               (b.0 - nx, b.1 - ny, b.2), (a.0 - nx, a.1 - ny, a.2)], c);
        }
        self.ellipse_z(p0.0, p0.1, wdt / 2.0, wdt / 2.0, c, p0.2);
        self.ellipse_z(p1.0, p1.1, wdt / 2.0, wdt / 2.0, c, p1.2);
    }
    fn disc(&mut self, cx: f64, cy: f64, r: f64, c: Col) {
        self.ellipse(cx, cy, r, r, c);
    }
    fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, c: Col) {
        if rx <= 0.0 || ry <= 0.0 { return; }
        let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for y in y0..=y1 {
            if y < 0 || y as usize >= self.h { continue; }
            let dy = (y as f64 + 0.5 - cy) / ry;
            if dy.abs() >= 1.0 { continue; }
            let half = rx * (1.0 - dy * dy).sqrt();
            let (xa, xb) = (((cx - half).ceil() as i32).max(0), ((cx + half).floor() as i32).min(self.w as i32 - 1));
            if xb >= xa {
                let row = y as usize * self.w;
                for x in xa..=xb {
                    let idx = row + x as usize;
                    if !self.gated(idx) { self.px[idx] = c; }
                }
            }
        }
    }
    fn ellipse_outline(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, wdt: f64, c: Col) {
        let steps = 90;
        for i in 0..steps {
            let a = i as f64 / steps as f64 * std::f64::consts::TAU;
            self.disc(cx + rx * a.cos(), cy + ry * a.sin(), wdt / 2.0, c);
        }
    }
    fn line(&mut self, p0: (f64, f64), p1: (f64, f64), wdt: f64, c: Col) {
        let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
        let d = (dx * dx + dy * dy).sqrt().max(0.001);
        let (nx, ny) = (-dy / d * wdt / 2.0, dx / d * wdt / 2.0);
        self.fill_poly(&[(p0.0 + nx, p0.1 + ny), (p1.0 + nx, p1.1 + ny),
                         (p1.0 - nx, p1.1 - ny), (p0.0 - nx, p0.1 - ny)], c);
        self.disc(p0.0, p0.1, wdt / 2.0, c);
        self.disc(p1.0, p1.1, wdt / 2.0, c);
    }
    fn poly_outline(&mut self, pts: &[(f64, f64)], wdt: f64, c: Col) {
        for i in 0..pts.len() {
            self.line(pts[i], pts[(i + 1) % pts.len()], wdt, c);
        }
    }
}

// ---------- scene items ----------
enum Item {
    Tri { layer: i32, depth: f64, pts: Vec<(f64, f64, f64)>, col: Col },
    Edge { layer: i32, depth: f64, p0: (f64, f64, f64), p1: (f64, f64, f64), w: f64 },
    Char { layer: i32, depth: f64 },
}
impl Item {
    fn depth(&self) -> f64 {
        match self { Item::Tri { depth, .. } | Item::Edge { depth, .. } | Item::Char { depth, .. } => *depth }
    }
    fn layer(&self) -> i32 {
        match self { Item::Tri { layer, .. } | Item::Edge { layer, .. } | Item::Char { layer, .. } => *layer }
    }
}
// Explicit draw layers: painter's-algorithm depth sorting alone breaks where big
// flat backdrop triangles overlap thin frame boxes (window mullions got painted
// over by sky fan triangles at wide camera angles). Backdrop groups get fixed
// layers; everything else depth-sorts within the default layer.
thread_local! {
    static CUR_LAYER: std::cell::Cell<i32> = const { std::cell::Cell::new(20) };
    // (fog depth, centroid) override so a flat backdrop shades uniformly
    // instead of showing per-triangle centroid tint seams.
    static SHADE_FIX: std::cell::Cell<Option<(f64, V3)>> = const { std::cell::Cell::new(None) };
}
fn set_layer(l: i32) { CUR_LAYER.with(|c| c.set(l)); }
fn cur_layer() -> i32 { CUR_LAYER.with(|c| c.get()) }

struct Cam { pos: V3, right: V3, up: V3, fwd: V3 }
impl Cam {
    fn project(&self, p: V3) -> ((f64, f64), f64) {
        let d = sub(p, self.pos);
        let (x, y) = (dot(d, self.right), dot(d, self.up));
        let z = dot(d, self.fwd).max(0.1);
        let f = 1150.0 * SS as f64;
        (((W * SS) as f64 / 2.0 + f * x / z, (H * SS) as f64 / 2.0 - f * y / z), z)
    }
}

fn box_mesh(sx: f64, sy: f64, sz: f64) -> (Vec<V3>, Vec<[usize; 3]>, Vec<(usize, usize)>) {
    let (x, y, z) = (sx / 2.0, sy / 2.0, sz / 2.0);
    let v = vec![[-x,-y,-z],[x,-y,-z],[x,y,-z],[-x,y,-z],[-x,-y,z],[x,-y,z],[x,y,z],[-x,y,z]];
    let f = vec![[0,1,2],[0,2,3],[5,4,7],[5,7,6],[4,0,3],[4,3,7],
                 [1,5,6],[1,6,2],[3,2,6],[3,6,7],[4,5,1],[4,1,0]];
    let e = vec![(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)];
    (v, f, e)
}

fn shield_mesh(depth: f64) -> (Vec<V3>, Vec<[usize; 3]>, Vec<(usize, usize)>) {
    let pts = [(-0.62,0.72),(-0.62,0.05),(-0.45,-0.45),(0.0,-0.85),(0.45,-0.45),
               (0.62,0.05),(0.62,0.72),(0.3,0.88),(-0.3,0.88)];
    let n = pts.len();
    let mut verts: Vec<V3> = pts.iter().map(|p| [p.0, p.1, depth / 2.0]).collect();
    verts.extend(pts.iter().map(|p| [p.0, p.1, -depth / 2.0]));
    let (cf, cb) = (verts.len(), verts.len() + 1);
    verts.push([0.0, 0.05, depth / 2.0]);
    verts.push([0.0, 0.05, -depth / 2.0]);
    let mut faces = Vec::new();
    for i in 0..n {
        let (a, b) = (i, (i + 1) % n);
        faces.push([cf, a, b]);
        faces.push([cb, b + n, a + n]);
        faces.push([a, a + n, b + n]);
        faces.push([a, b + n, b]);
    }
    let mut edges: Vec<(usize, usize)> = (0..n).map(|i| (i, (i + 1) % n)).collect();
    edges.extend((0..n).map(|i| (i + n, (i + 1) % n + n)));
    (verts, faces, edges)
}

struct Scene { items: Vec<Item>, cam: Cam, shield_c: V3, pulse: f64,
               lamp_pts: Vec<V3>, feet: (f64, f64), char_h: f64, t: f64 }

fn build_scene(t: f64) -> Scene {
    let snap = smooth(1.5, 1.9, t);
    let dist = 8.9 - 2.9 * snap - 0.6 * smooth(1.9, dur(), t);
    let ang = (-15.0 + 5.0 * snap + 20.0 * smooth(1.9, dur(), t)).to_radians();
    let pos = [dist * ang.sin(), 3.35 - 0.45 * snap, dist * ang.cos()];
    let fwd = norm(sub([0.1, 2.4, 0.0], pos));
    let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
    let up = cross(right, fwd);
    let cam = Cam { pos, right, up, fwd };
    // soft daylight coming from the window (back-right, high)
    let light = norm([0.55, 0.75, 0.45]);
    let orb_home: V3 = [1.75, 2.35, -0.2];
    let mut items: Vec<Item> = Vec::new();

    let mut add_mesh = |items: &mut Vec<Item>, verts: &[V3], faces: &[[usize; 3]],
                        edges: &[(usize, usize)], col: Col, emissive: f64, edge_w: f64| {
        let proj: Vec<((f64, f64), f64)> = verts.iter().map(|v| cam.project(*v)).collect();
        for f in faces {
            let n = norm(cross(sub(verts[f[1]], verts[f[0]]), sub(verts[f[2]], verts[f[0]])));
            let mut shade = 0.62 + 0.5 * dot(n, light).abs();
            shade = shade * (1.0 - emissive) + emissive * 1.05;
            let depth = proj[f[0]].1.max(proj[f[1]].1).max(proj[f[2]].1);
            // warm sunlight tint + cream depth haze + amber orb spill
            let warm = [1.05, 1.0, 0.92];
            let (fog_depth, cen) = match SHADE_FIX.with(|c| c.get()) {
                Some((fd, fc)) => (fd, fc),
                None => (depth, mul(add(add(verts[f[0]], verts[f[1]]), verts[f[2]]), 1.0 / 3.0)),
            };
            let fog = ((fog_depth - 8.0) / 16.0).clamp(0.0, 0.22);
            let sd = dot(sub(cen, orb_home), sub(cen, orb_home)).sqrt();
            let amber = (1.0 - sd / 4.2).clamp(0.0, 1.0).powi(2) * 0.5;
            let bg = [243.0, 228.0, 196.0];
            let c = [0, 1, 2].map(|k| {
                let mut v = col[k] as f64 * shade * warm[k];
                v = v * (1.0 - fog) + bg[k] * fog;
                if k == 0 { v += 90.0 * amber; } else if k == 1 { v += 45.0 * amber; }
                v.min(255.0) as u8
            });
            let bias = (cur_layer() + 30) as f64 * 0.0005;
            items.push(Item::Tri { layer: cur_layer(), depth,
                pts: f.iter().map(|i| (proj[*i].0.0, proj[*i].0.1, proj[*i].1 - bias)).collect(), col: c });
        }
        for (a, b) in edges {
            let bias = (cur_layer() + 30) as f64 * 0.0005 + 0.004;
            items.push(Item::Edge { layer: cur_layer(), depth: proj[*a].1.max(proj[*b].1),
                                    p0: (proj[*a].0.0, proj[*a].0.1, proj[*a].1 - bias),
                                    p1: (proj[*b].0.0, proj[*b].0.1, proj[*b].1 - bias),
                                    w: edge_w * SS as f64 });
        }
    };
    macro_rules! add_box {
        ($c:expr, $s:expr, $col:expr, $em:expr, $ry:expr, $ew:expr) => {{
            let (v, f, e) = box_mesh($s[0], $s[1], $s[2]);
            let v: Vec<V3> = v.iter().map(|p| add(rot_y(*p, $ry), $c)).collect();
            add_mesh(&mut items, &v, &f, &e, $col, $em, $ew);
        }};
    }
    // flat polygon in 3D (fan), optional outline
    macro_rules! add_poly {
        ($pts:expr, $col:expr, $em:expr, $ew:expr) => {{
            let pts: Vec<V3> = $pts;
            let n = pts.len();
            let faces: Vec<[usize; 3]> = (1..n - 1).map(|i| [0, i, i + 1]).collect();
            let edges: Vec<(usize, usize)> = if $ew > 0.0 {
                (0..n).map(|i| (i, (i + 1) % n)).collect()
            } else { Vec::new() };
            add_mesh(&mut items, &pts, &faces, &edges, $col, $em, $ew);
        }};
    }
    // ellipse disc in a plane facing +z, rotatable around z, slight y-tilt
    macro_rules! add_disc {
        ($c:expr, $rx:expr, $ryy:expr, $col:expr, $em:expr, $rz:expr, $ew:expr) => {{
            let seg = 26usize;
            let mut pts: Vec<V3> = Vec::new();
            for i in 0..seg {
                let a = i as f64 / seg as f64 * std::f64::consts::TAU;
                // slight hand-drawn wobble on the rim
                let wob = 1.0 + 0.03 * (a * 3.0 + $c[0] * 2.0).sin();
                let p = rot_z([$rx * wob * a.cos(), $ryy * wob * a.sin(), 0.0], $rz);
                pts.push(add(p, $c));
            }
            add_poly!(pts, $col, $em, $ew);
        }};
    }
    // lathe solid around Y axis: profile = [(radius, y), ...] bottom->top
    macro_rules! add_lathe {
        ($c:expr, $prof:expr, $col:expr, $em:expr, $ew:expr) => {{
            let prof: &[(f64, f64)] = $prof;
            let seg = 18usize;
            let mut verts: Vec<V3> = Vec::new();
            for (r, y) in prof {
                for i in 0..seg {
                    let a = i as f64 / seg as f64 * std::f64::consts::TAU;
                    verts.push(add([r * a.cos(), *y, r * a.sin()], $c));
                }
            }
            let mut faces = Vec::new();
            let mut edges = Vec::new();
            for ring in 0..prof.len() - 1 {
                for i in 0..seg {
                    let (a, b) = (ring * seg + i, ring * seg + (i + 1) % seg);
                    let (c2, d) = ((ring + 1) * seg + i, (ring + 1) * seg + (i + 1) % seg);
                    faces.push([a, b, d]);
                    faces.push([a, d, c2]);
                }
            }
            for ring in [0, prof.len() - 1] {
                for i in 0..seg {
                    edges.push((ring * seg + i, ring * seg + (i + 1) % seg));
                }
            }
            add_mesh(&mut items, &verts, &faces, &edges, $col, $em, $ew);
        }};
    }
    // straight ink line in 3D
    macro_rules! add_line3 {
        ($a:expr, $b:expr, $w:expr) => {{
            let (pa, za) = cam.project($a);
            let (pb, zb) = cam.project($b);
            let bias = (cur_layer() + 30) as f64 * 0.0005 + 0.004;
            items.push(Item::Edge { layer: cur_layer(), depth: (za + zb) / 2.0,
                                    p0: (pa.0, pa.1, za - bias), p1: (pb.0, pb.1, zb - bias), w: $w * SS as f64 });
        }};
    }

    let cream: Col = [240, 222, 188];
    let cream_side: Col = [232, 208, 172];
    let wood: Col = [160, 108, 66];
    let wood_dark: Col = [122, 78, 46];
    let wood_light: Col = [196, 144, 92];

    // ---- wooden plank floor (warm tones, seams) ----
    for gz in -6i32..8 {
        for gx in -4i32..4 {
            let tone = ((gx * 7 + gz * 13) % 5 + 5) % 5;
            let col: Col = [(178 + tone * 7) as u8, (128 + tone * 6) as u8, (82 + tone * 4) as u8];
            let (x0, z0) = (gx as f64 * 1.85, gz as f64 * 0.92);
            let corners = [[x0, 0.0, z0], [x0 + 1.849, 0.0, z0],
                           [x0 + 1.849, 0.0, z0 + 0.919], [x0, 0.0, z0 + 0.919]];
            let proj: Vec<_> = corners.iter().map(|c| cam.project(*c)).collect();
            items.push(Item::Tri { layer: -30, depth: 1000.0 - gz as f64,
                                   pts: proj.iter().map(|p| (p.0.0, p.0.1, p.1)).collect(), col });
        }
    }
    set_layer(-29);
    // woven rug (layered rounded quads, drawn over floor)
    for (i, (rw, col)) in [(3.6, [176, 84, 70]), (3.25, [226, 196, 150]),
                           (2.9, [140, 160, 120]), (2.5, [232, 210, 170])].iter().enumerate() {
        let seg = 30usize;
        let mut pts: Vec<V3> = vec![[0.1, 0.02 + i as f64 * 0.012, 0.9]];
        for k in 0..=seg {
            let a = k as f64 / seg as f64 * std::f64::consts::TAU;
            pts.push([0.1 + rw * a.cos(), 0.02 + i as f64 * 0.012, 0.9 + rw * 0.62 * a.sin()]);
        }
        add_poly!(pts, *col, 0.55, 0.0);
    }

    // ---- room shell ----
    set_layer(-20);
    add_box!([0.0, 4.6, -5.4], [16.0, 9.2, 0.4], cream, 0.02, 0.0, 5.0);
    add_box!([-6.8, 4.6, -0.6], [0.4, 9.2, 11.0], cream_side, 0.0, 0.0, 5.0);
    add_box!([6.8, 4.6, -0.6], [0.4, 9.2, 11.0], cream_side, 0.0, 0.0, 5.0);
    add_box!([0.0, 9.0, -0.6], [16.0, 0.4, 11.5], [222, 196, 158], 0.0, 0.0, 5.0);
    // wainscot + trim
    add_box!([0.0, 0.75, -5.16], [13.6, 1.5, 0.08], wood_light, 0.0, 0.0, 4.0);
    add_box!([-6.56, 0.75, -0.6], [0.08, 1.5, 10.6], wood_light, 0.0, 0.0, 4.0);
    add_box!([6.56, 0.75, -0.6], [0.08, 1.5, 10.6], wood_light, 0.0, 0.0, 4.0);
    add_box!([0.0, 1.54, -5.14], [13.6, 0.12, 0.1], wood_dark, 0.0, 0.0, 3.0);
    for sx in [-5.4, -3.6, -1.8, 0.0, 1.8, 3.6, 5.4] {
        add_box!([sx, 0.75, -5.1], [0.09, 1.44, 0.06], wood, 0.0, 0.0, 2.0);
    }
    // ceiling beams (wood)
    for bz in [-4.2, -2.2, -0.2, 1.8, 3.8] {
        add_box!([0.0, 8.55, bz], [13.6, 0.5, 0.45], wood_dark, 0.0, 0.0, 5.0);
    }
    for bx in [-4.4, 4.4] {
        add_box!([bx, 8.55, -0.6], [0.45, 0.5, 10.6], wood, 0.0, 0.0, 5.0);
    }

    // ---- big arched window (original shape) with sky, hills, clouds ----
    // Fixed layers + uniform backdrop shading: depth sorting alone let sky
    // fan triangles paint over the mullions at wide camera angles.
    SHADE_FIX.with(|c| c.set(Some((13.0, [1.7, 4.6, -5.12]))));
    let (wx, wz) = (1.7, -5.12);
    // sky: arched polygon (rect + semicircle top), gradient bands
    let arch_pts = |hw: f64, y0: f64, y1: f64, z: f64| -> Vec<V3> {
        let mut pts = vec![[wx - hw, y0, z], [wx + hw, y0, z], [wx + hw, y1, z]];
        for i in 1..14 {
            let a = i as f64 / 14.0 * std::f64::consts::PI;
            pts.push([wx + hw * a.cos(), y1 + hw * a.sin(), z]);
        }
        pts.push([wx - hw, y1, z]);
        pts
    };
    set_layer(10);
    add_poly!(arch_pts(2.45, 2.1, 5.9, wz - 0.06), wood_dark, 0.0, 7.0); // frame backing
    // sky: many thin horizontal gradient strips clipped to the arch width,
    // so there is no fan diagonal and no hard band seam.
    set_layer(11);
    {
        let (y_bot, y_top, strips) = (2.3f64, 8.08f64, 36usize);
        let sky_col = |y: f64| -> Col {
            // pale horizon -> mid blue -> deeper top (matches old 3-band look)
            let (a, b, f) = if y < 4.6 {
                ([205.0, 232.0, 240.0], [168.0, 216.0, 238.0], (y - 2.3) / 2.3)
            } else {
                ([168.0, 216.0, 238.0], [140.0, 200.0, 236.0], ((y - 4.6) / 3.3).min(1.0))
            };
            [0, 1, 2].map(|k| (a[k] + (b[k] - a[k]) * f.clamp(0.0, 1.0)) as u8)
        };
        let half_w = |y: f64| -> f64 {
            if y <= 5.9 { 2.2 } else { (2.2f64.powi(2) - (y - 5.9).powi(2)).max(0.0).sqrt() }
        };
        for i in 0..strips {
            let y0 = y_bot + (y_top - y_bot) * i as f64 / strips as f64;
            let y1 = y_bot + (y_top - y_bot) * (i + 1) as f64 / strips as f64 + 0.012;
            let (h0, h1) = (half_w(y0), half_w(y1.min(8.1)));
            if h0 < 0.02 && h1 < 0.02 { continue; }
            add_poly!(vec![[wx - h0, y0, wz], [wx + h0, y0, wz],
                           [wx + h1, y1, wz], [wx - h1, y1, wz]], sky_col((y0 + y1) / 2.0), 0.95, 0.0);
        }
    }
    set_layer(12);
    // sun + soft clouds (drifting slowly)
    add_disc!([wx + 1.25, 6.7, wz + 0.03], 0.52, 0.52, [255, 240, 190], 1.0, 0.0, 0.0);
    add_disc!([wx + 1.25, 6.7, wz + 0.04], 0.38, 0.38, [255, 250, 215], 1.0, 0.0, 0.0);
    let drift = 0.25 * (t * 0.25).sin();
    for (cx0, cy0, s) in [(-1.2, 6.9, 1.0), (0.4, 7.35, 0.75), (-0.5, 6.25, 0.6)] {
        for (ox, oy, r) in [(-0.5, 0.0, 0.34), (0.0, 0.14, 0.44), (0.52, 0.0, 0.36), (0.05, -0.12, 0.4)] {
            add_disc!([wx + cx0 + drift + ox * s, cy0 + oy * s, wz + 0.05],
                      r * s, r * 0.62 * s, [252, 250, 244], 0.92, 0.0, 0.0);
        }
    }
    set_layer(13);
    // distant green hills + nearer meadow
    for (hx, hy, hr, col) in [(wx - 1.15, 2.3, 1.25, [130, 186, 130]),
                              (wx + 1.25, 2.3, 1.3, [104, 172, 112]),
                              (wx + 0.05, 2.3, 1.7, [86, 158, 96])] {
        let mut pts: Vec<V3> = vec![[hx, hy, wz + 0.07]];
        for i in 0..=16 {
            let a = i as f64 / 16.0 * std::f64::consts::PI;
            let px = (hx + hr * a.cos()).clamp(wx - 2.16, wx + 2.16);
            pts.push([px, hy + hr * 0.62 * a.sin(), wz + 0.07]);
        }
        add_poly!(pts, col, 0.7, 0.0);
    }
    set_layer(14);
    // tiny round trees on hills
    for (tx, ty, s) in [(-1.7, 3.35, 0.3), (-0.9, 3.15, 0.24), (1.9, 3.3, 0.32), (1.1, 3.05, 0.22)] {
        add_box!([wx + tx, ty - 0.28 * s * 2.0, wz + 0.09], [0.09, 0.5 * s * 2.0, 0.04], wood_dark, 0.1, 0.0, 2.0);
        add_disc!([wx + tx, ty, wz + 0.1], s, s * 0.9, [70, 146, 84], 0.5, 0.0, 3.0);
    }
    set_layer(15);
    // window frame: mullions + sill + arch trim segments
    add_box!([wx, 4.1, wz + 0.12], [0.14, 3.7, 0.1], wood_dark, 0.0, 0.0, 4.0);
    for my in [3.55, 4.8] {
        add_box!([wx, my, wz + 0.12], [4.4, 0.14, 0.1], wood_dark, 0.0, 0.0, 4.0);
    }
    add_box!([wx - 2.32, 4.1, wz + 0.1], [0.24, 3.9, 0.14], wood_dark, 0.0, 0.0, 4.0);
    add_box!([wx + 2.32, 4.1, wz + 0.1], [0.24, 3.9, 0.14], wood_dark, 0.0, 0.0, 4.0);
    for i in 0..13 {
        let a0 = i as f64 / 13.0 * std::f64::consts::PI;
        let a1 = (i + 1) as f64 / 13.0 * std::f64::consts::PI;
        add_line3!([wx + 2.32 * a0.cos(), 5.9 + 2.32 * a0.sin(), wz + 0.14],
                   [wx + 2.32 * a1.cos(), 5.9 + 2.32 * a1.sin(), wz + 0.14], 9.0);
    }
    add_box!([wx, 2.18, wz + 0.28], [5.1, 0.18, 0.55], wood, 0.0, 0.0, 5.0);
    set_layer(18);
    // Curtains: ONE continuous folded panel per side (shared grid vertices,
    // fold stripes for shading, whole-panel sway growing toward the hem).
    // The old stack of 6 independent boxes per side each swayed on its own
    // phase and flipped paint order against each other -- the green blocks
    // visibly shifted differently and flickered as the camera moved.
    for sgn in [-1.0, 1.0] {
        let (cols, rows) = (7usize, 9usize);
        let (y_top, y_bot) = (7.78, 2.82);
        let sway = 0.055 * (t * 1.1 + sgn * 0.7).sin();
        let mut verts: Vec<V3> = Vec::new();
        for r in 0..=rows {
            let fy = r as f64 / rows as f64; // 0 top -> 1 hem
            let y = y_top + (y_bot - y_top) * fy;
            for c in 0..=cols {
                let fx = c as f64 / cols as f64; // 0 inner -> 1 outer
                let x = wx + sgn * (2.30 + 0.68 * fx) + sway * fy * fy;
                let fold = 0.085 * (fx * std::f64::consts::TAU * 2.5 + sgn).sin();
                verts.push([x, y, wz + 0.30 + fold]);
            }
        }
        let stride = cols + 1;
        let mut faces: Vec<[usize; 3]> = Vec::new();
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                let (a, b) = (r * stride + c, r * stride + c + 1);
                let (d, e) = ((r + 1) * stride + c, (r + 1) * stride + c + 1);
                faces.push([a, b, e]);
                faces.push([a, e, d]);
            }
        }
        for c in 0..cols {
            edges.push((c, c + 1));
            edges.push((rows * stride + c, rows * stride + c + 1));
        }
        for r in 0..rows {
            edges.push((r * stride, (r + 1) * stride));
            edges.push((r * stride + cols, (r + 1) * stride + cols));
        }
        add_mesh(&mut items, &verts, &faces, &edges, [146, 174, 136], 0.05, 4.0);
    }
    add_box!([wx, 7.95, wz + 0.3], [6.3, 0.12, 0.12], wood_dark, 0.0, 0.0, 4.0);
    // plant pots on the sill
    for px in [wx - 1.7, wx + 1.75] {
        add_lathe!([px, 2.28, wz + 0.3], &[(0.16, 0.0), (0.22, 0.3), (0.26, 0.38)], [186, 104, 72], 0.05, 4.0);
        for k in 0..7 {
            let a = k as f64 * 0.9;
            add_disc!([px + 0.3 * a.cos(), 2.95 + 0.14 * (k % 3) as f64, wz + 0.34],
                      0.17, 0.11, [92, 164, 96], 0.25, a, 3.0);
        }
    }

    SHADE_FIX.with(|c| c.set(None));
    // back-wall decor: in front of window group, behind room contents
    set_layer(17);
    // ---- shelves with jars, boxes, books (back-left) ----
    for sy in [3.1, 4.35, 5.6] {
        add_box!([-4.35, sy, -4.85], [3.6, 0.14, 0.7], wood, 0.0, 0.0, 5.0);
        for bx in [-5.95, -2.75] {
            add_box!([bx, sy - 0.28, -4.95], [0.12, 0.45, 0.5], wood_dark, 0.0, 0.0, 3.0);
        }
    }
    // jars row (top shelf)
    for (i, (jx, col)) in [(-5.6, [214, 170, 110]), (-5.05, [150, 190, 170]), (-4.5, [226, 150, 130]),
                           (-3.9, [170, 200, 220]), (-3.3, [240, 210, 150])].iter().enumerate() {
        let jh = 0.55 + 0.1 * (i % 3) as f64;
        add_lathe!([*jx, 5.67, -4.85], &[(0.2, 0.0), (0.26, jh * 0.6), (0.17, jh), (0.19, jh + 0.09)],
                   *col, 0.12, 4.0);
    }
    // books row (middle shelf, leaning last one)
    let book_cols: [Col; 8] = [[178, 84, 76], [92, 140, 120], [224, 178, 96], [110, 130, 180],
                               [196, 120, 150], [130, 170, 96], [210, 140, 84], [150, 110, 170]];
    let mut bx = -5.95;
    for (i, col) in book_cols.iter().enumerate() {
        let bw = 0.2 + 0.05 * (i % 3) as f64;
        let bh = 0.78 + 0.08 * ((i * 3) % 4) as f64;
        let lean = if i == 7 { 0.28 } else { 0.0 };
        add_box!([bx + bw / 2.0, 4.42 + bh / 2.0, -4.85], [bw, bh, 0.48], *col, 0.05, lean, 4.0);
        bx += bw + 0.045;
    }
    add_box!([-3.15, 4.72, -4.85], [0.85, 0.6, 0.55], [196, 158, 110], 0.05, 0.06, 5.0);
    add_box!([-3.15, 5.08, -4.85], [0.9, 0.12, 0.58], wood_dark, 0.0, 0.06, 4.0);
    // bottom shelf: stacked boxes + teapot-ish lathe + plant
    add_box!([-5.5, 3.5, -4.85], [1.1, 0.66, 0.6], [170, 140, 100], 0.05, -0.04, 5.0);
    add_box!([-5.45, 4.05, -4.85], [0.85, 0.45, 0.52], [150, 175, 150], 0.05, 0.08, 5.0);
    add_lathe!([-4.15, 3.17, -4.85], &[(0.3, 0.0), (0.42, 0.3), (0.3, 0.58), (0.14, 0.66)],
               [120, 170, 190], 0.15, 4.0);
    add_lathe!([-3.05, 3.17, -4.85], &[(0.2, 0.0), (0.28, 0.36), (0.32, 0.46)], [186, 104, 72], 0.05, 4.0);
    for k in 0..8 {
        let a = k as f64 * 0.8 + 0.4;
        add_disc!([-3.05 + 0.38 * a.cos(), 3.95 + 0.16 * (k % 3) as f64, -4.8],
                  0.2, 0.12, [88, 160, 92], 0.25, a, 3.0);
    }

    // ---- corkboard with blank colored notes (left of window) ----
    add_box!([-1.55, 5.6, -5.08], [1.9, 2.5, 0.12], wood_dark, 0.0, 0.0, 6.0);
    add_box!([-1.55, 5.6, -5.0], [1.68, 2.28, 0.06], [206, 164, 112], 0.05, 0.0, 3.0);
    let note_cols: [Col; 6] = [[250, 230, 150], [250, 200, 190], [190, 226, 190],
                               [190, 214, 245], [250, 238, 210], [235, 205, 235]];
    for i in 0..9 {
        let nx = -2.12 + (i % 3) as f64 * 0.57;
        let ny = 6.35 - (i / 3) as f64 * 0.72;
        add_box!([nx, ny, -4.95], [0.46, 0.56, 0.04], note_cols[i % 6], 0.35,
                 0.03 * ((i * 37 % 5) as f64 - 2.0), 3.0);
        add_disc!([nx, ny + 0.22, -4.92], 0.045, 0.045, [214, 70, 60], 0.6, 0.0, 0.0);
    }
    // small framed landscape sketches (abstract, original) right wall area
    for (fx, fy, col) in [(5.35, 6.1, [170, 214, 200]), (5.35, 4.75, [250, 224, 180])] {
        add_box!([fx, fy, -5.08], [1.5, 1.15, 0.1], wood_dark, 0.0, 0.0, 5.0);
        add_box!([fx, fy, -5.0], [1.3, 0.95, 0.05], [250, 246, 232], 0.4, 0.0, 3.0);
        add_disc!([fx - 0.25, fy - 0.22, -4.96], 0.55, 0.3, col, 0.5, 0.0, 0.0);
        add_disc!([fx + 0.38, fy + 0.24, -4.96], 0.16, 0.16, [250, 205, 110], 0.7, 0.0, 0.0);
    }
    // wall clock (wooden rim)
    add_disc!([-5.9, 7.3, -5.05], 0.55, 0.55, wood_dark, 0.0, 0.0, 5.0);
    add_disc!([-5.9, 7.3, -5.0], 0.46, 0.46, [250, 246, 234], 0.45, 0.0, 3.0);
    add_line3!([-5.9, 7.3, -4.96], [-5.9, 7.62, -4.96], 5.0);
    add_line3!([-5.9, 7.3, -4.96], [-5.66, 7.18, -4.96], 5.0);

    set_layer(20);
    // ---- wooden desk (left) with papers, ink, books, lamp, plant ----
    macro_rules! desk {
        ($cx:expr, $cz:expr, $ry:expr) => {{
            let top = [$cx, 1.28, $cz];
            add_box!(top, [3.4, 0.16, 1.5], wood_light, 0.0, $ry, 6.0);
            for (lx, lz) in [(-1.5, -0.58), (1.5, -0.58), (-1.5, 0.58), (1.5, 0.58)] {
                let o = rot_y([lx, 0.0, lz], $ry);
                add_box!([$cx + o[0], 0.62, $cz + o[2]], [0.16, 1.24, 0.16], wood_dark, 0.0, $ry, 4.0);
            }
            let dr = rot_y([1.05, 0.0, 0.0], $ry);
            add_box!([$cx + dr[0], 0.82, $cz + dr[2]], [1.15, 0.78, 1.3], wood, 0.0, $ry, 5.0);
            let kn = rot_y([1.05, 0.0, 0.68], $ry);
            add_disc!([$cx + kn[0], 0.95, $cz + kn[2]], 0.07, 0.07, [90, 60, 40], 0.1, 0.0, 3.0);
        }};
    }
    desk!(-3.6, -1.5, 0.22);
    // papers on desk (slightly rotated stacks)
    for i in 0..4 {
        let o = rot_y([-0.9 + i as f64 * 0.06, 0.0, 0.05 * i as f64], 0.22);
        add_box!([-3.6 + o[0], 1.39 + i as f64 * 0.018, -1.5 + o[2]], [1.05, 0.03, 0.75],
                 [252, 248, 236], 0.5, 0.22 + 0.09 * i as f64, 3.0);
    }
    // sketch lines on top paper (abstract)
    for i in 0..3 {
        let o = rot_y([-1.05, 0.0, -0.18 + i as f64 * 0.18], 0.22);
        add_box!([-3.6 + o[0] + 0.25, 1.465, -1.5 + o[2]], [0.6 - i as f64 * 0.12, 0.012, 0.045],
                 [150, 160, 175], 0.4, 0.22, 1.5);
    }
    // ink bottles + brush cup
    for (ix, col) in [(-2.55, [60, 70, 110]), (-2.28, [140, 70, 70])] {
        add_lathe!([ix, 1.36, -1.95], &[(0.11, 0.0), (0.13, 0.2), (0.08, 0.28)], col, 0.15, 4.0);
    }
    add_lathe!([-4.85, 1.36, -1.85], &[(0.15, 0.0), (0.17, 0.34)], [170, 140, 100], 0.05, 4.0);
    for k in 0..4 {
        let a = 0.35 * (k as f64 - 1.5);
        add_line3!([-4.85, 1.62, -1.85], [-4.85 + 0.4 * a.sin(), 2.35, -1.85 + 0.12 * a.cos()], 4.0);
        add_disc!([-4.85 + 0.4 * a.sin(), 2.38, -1.85 + 0.12 * a.cos()], 0.05, 0.09,
                  [120, 84, 52], 0.1, a, 2.0);
    }
    // stacked books on desk right end
    for (i, col) in [[178, 84, 76], [92, 140, 120], [224, 178, 96]].iter().enumerate() {
        add_box!([-2.35, 1.45 + i as f64 * 0.17, -1.15], [0.85 - i as f64 * 0.08, 0.16, 0.6],
                 *col, 0.05, 0.22 + 0.12 * i as f64, 4.0);
    }
    // desk lamp (warm) + wooden chair
    add_lathe!([-5.05, 1.36, -1.15], &[(0.26, 0.0), (0.1, 0.1), (0.06, 0.55)], [96, 130, 110], 0.1, 4.0);
    add_lathe!([-5.05, 1.95, -1.15], &[(0.34, 0.0), (0.2, 0.34)], [250, 205, 130], 0.85, 5.0);
    let mut lamp_pts = vec![[-5.05, 2.0, -1.15]];
    macro_rules! wood_chair {
        ($cx:expr, $cz:expr, $ry:expr) => {{
            add_box!([$cx, 0.82, $cz], [0.95, 0.12, 0.9], wood, 0.0, $ry, 5.0);
            for (lx, lz) in [(-0.4, -0.38), (0.4, -0.38), (-0.4, 0.38), (0.4, 0.38)] {
                let o = rot_y([lx, 0.0, lz], $ry);
                add_box!([$cx + o[0], 0.4, $cz + o[2]], [0.11, 0.82, 0.11], wood_dark, 0.0, $ry, 3.0);
            }
            for sgn in [-1.0, 1.0] {
                let o = rot_y([0.4 * sgn, 0.0, -0.42], $ry);
                add_box!([$cx + o[0], 1.5, $cz + o[2]], [0.11, 1.35, 0.11], wood_dark, 0.0, $ry, 3.0);
            }
            for sy in [1.55, 1.95] {
                let o = rot_y([0.0, 0.0, -0.42], $ry);
                add_box!([$cx + o[0], sy, $cz + o[2]], [0.9, 0.2, 0.09], wood, 0.0, $ry, 4.0);
            }
            add_box!([$cx, 0.9, $cz], [0.85, 0.07, 0.8], [196, 110, 96], 0.1, $ry, 3.0);
        }};
    }
    wood_chair!(-3.3, -0.15, 0.35);
    wood_chair!(4.35, -0.9, -0.7);

    // ---- right side: low bookcase + big potted plant + crates ----
    add_box!([5.15, 1.05, -2.2], [2.2, 2.1, 0.85], wood, 0.0, -0.12, 6.0);
    for sy in [0.55, 1.25, 1.95] {
        add_box!([5.15, sy, -1.78], [2.0, 0.1, 0.08], wood_dark, 0.0, -0.12, 3.0);
    }
    let mut bx2 = 4.35;
    for (i, col) in book_cols.iter().enumerate() {
        let bw = 0.19 + 0.04 * (i % 3) as f64;
        add_box!([bx2 + bw / 2.0, 1.68, -1.95], [bw, 0.72, 0.5], *col, 0.05, -0.12, 4.0);
        bx2 += bw + 0.04;
    }
    for (i, col) in [[150, 190, 170], [226, 150, 130], [240, 210, 150]].iter().enumerate() {
        add_lathe!([4.6 + i as f64 * 0.55, 0.6, -1.95], &[(0.17, 0.0), (0.22, 0.34), (0.15, 0.48)],
                   *col, 0.12, 4.0);
    }
    // big floor plant right
    add_lathe!([5.6, 0.0, 0.9], &[(0.42, 0.0), (0.58, 0.75), (0.66, 0.95)], [186, 104, 72], 0.05, 6.0);
    add_box!([5.6, 1.55, 0.9], [0.14, 1.3, 0.14], [104, 76, 50], 0.0, 0.0, 4.0);
    for k in 0..14 {
        let a = k as f64 * 0.62;
        let sway = 0.05 * (t * 1.3).sin() * (0.6 + 0.15 * (k % 4) as f64);
        add_disc!([5.6 + (0.75 + 0.2 * (k % 3) as f64) * a.cos() + sway,
                   2.45 + 0.42 * (k % 4) as f64, 0.9 + 0.5 * a.sin()],
                  0.42, 0.24, if k % 2 == 0 { [86, 158, 92] } else { [104, 176, 104] },
                  0.22, a, 4.0);
    }
    // crates + rolled papers left foreground
    add_box!([-5.6, 0.55, 1.6], [1.5, 1.1, 1.2], [188, 150, 104], 0.03, 0.3, 6.0);
    add_box!([-5.45, 1.45, 1.55], [1.15, 0.7, 0.95], [172, 134, 92], 0.03, 0.12, 6.0);
    for k in 0..3 {
        add_lathe!([-4.55 + k as f64 * 0.24, 0.0, 2.05], &[(0.11, 0.0), (0.11, 1.7 - k as f64 * 0.22)],
                   [248, 242, 226], 0.35, 4.0);
    }

    // ---- hanging paper lanterns (plain) + string lights ----
    for (lx, lz, col) in [(-3.1, -1.2, [250, 214, 160]), (0.2, -2.2, [250, 196, 170]),
                          (3.3, -1.0, [214, 232, 196]), (-1.4, 0.9, [250, 226, 180])] {
        let sway = 0.07 * (t * 0.9 + lx).sin();
        add_line3!([lx, 8.8, lz], [lx + sway, 7.15, lz], 3.0);
        let prof: Vec<(f64, f64)> = (0..=6).map(|i| {
            let a = i as f64 / 6.0 * std::f64::consts::PI;
            (0.08 + 0.44 * a.sin(), -0.5 * a.cos())
        }).collect();
        add_lathe!([lx + sway, 6.6, lz], &prof, col, 0.75, 4.0);
        for rib in 0..3 {
            let ry2 = 6.35 + rib as f64 * 0.25;
            let rr = 0.08 + 0.44 * ((ry2 - 6.1) / 1.0 * std::f64::consts::PI).sin();
            add_disc!([lx + sway, ry2, lz + rr + 0.02], rr, 0.035, [232, 190, 140], 0.6, 0.0, 0.0);
        }
        lamp_pts.push([lx + sway, 6.55, lz]);
    }
    // string lights across the top (two swags)
    for (x0, x1, zz, sag) in [(-6.2, 0.0, -3.4, 0.85), (0.0, 6.2, -3.4, 0.85), (-5.6, 5.6, 0.6, 1.05)] {
        let n = 16;
        let mut prev: Option<V3> = None;
        for i in 0..=n {
            let f = i as f64 / n as f64;
            let p = [x0 + (x1 - x0) * f, 8.15 - sag * 4.0 * f * (1.0 - f), zz];
            if let Some(pr) = prev { add_line3!(pr, p, 2.5); }
            if i % 2 == 0 && i > 0 && i < n {
                let tw = 0.88 + 0.12 * (t * 3.0 + i as f64 * 1.7).sin();
                add_disc!([p[0], p[1] - 0.14, p[2]], 0.085, 0.11, [255, 224, 150], tw, 0.0, 2.0);
            }
            prev = Some(p);
        }
    }
    // foreground hanging plant leaves top corners (framing)
    for (cx0, cz0) in [(-4.3, 2.7), (4.5, 2.5)] {
        add_lathe!([cx0, 8.35, cz0], &[(0.3, 0.0), (0.42, 0.45)], [170, 110, 80], 0.05, 5.0);
        for k in 0..10 {
            let a = k as f64 * 0.75;
            let sway = 0.06 * (t * 1.2 + cx0).sin();
            add_disc!([cx0 + 0.65 * a.cos() + sway, 8.15 - 0.35 * (k % 4) as f64, cz0 + 0.3 * a.sin()],
                      0.34, 0.19, if k % 2 == 0 { [80, 150, 88] } else { [98, 170, 100] },
                      0.2, a + 0.8, 4.0);
        }
        for s in 0..4 {
            let sway = 0.08 * (t * 1.1 + cx0).sin() * (0.4 + 0.2 * s as f64);
            add_disc!([cx0 + 0.3 + sway, 7.7 - s as f64 * 0.55, cz0 + 0.15],
                      0.24, 0.14, [90, 162, 96], 0.2, 1.1, 3.0);
        }
    }
    // foreground desk edge bottom (framing) with paper + pencil cup
    add_box!([-3.4, 0.55, 3.6], [4.6, 0.18, 1.7], wood_light, 0.0, 0.28, 7.0);
    add_box!([-3.9, 0.68, 3.55], [1.3, 0.04, 0.95], [252, 248, 236], 0.5, 0.42, 3.0);
    add_lathe!([-2.1, 0.64, 3.75], &[(0.17, 0.0), (0.2, 0.4)], [150, 175, 150], 0.1, 5.0);
    for k in 0..3 {
        let a = 0.3 * (k as f64 - 1.0);
        add_line3!([-2.1, 0.95, 3.75], [-2.1 + 0.35 * a.sin(), 1.65, 3.75], 4.0);
    }
    add_box!([4.9, 0.42, 4.1], [3.4, 0.18, 1.6], wood, 0.0, -0.3, 7.0);
    add_box!([4.0, 0.72, 3.6], [0.95, 0.26, 0.7], [178, 84, 76], 0.05, -0.18, 5.0);
    add_box!([4.05, 0.97, 3.62], [0.8, 0.24, 0.62], [92, 140, 120], 0.05, -0.38, 5.0);

    // ---- glowing warning orb (soft lantern-like) ----
    let mut pulse = 1.0 + 0.08 * (t * 5.0).sin();
    if timing().is_some() {
        for needle in ["hacked", "root"] {
            if let Some(ws) = word_start(needle) {
                pulse += 0.38 * (-((t - ws - 0.15).powi(2)) / 0.06).exp();
            }
        }
    } else {
        pulse += 0.3 * (-((t - 4.2).powi(2)) / 0.08).exp();
    }
    let sc = [1.75, 2.4 + 0.13 * (t * 1.8).sin(), -0.2];
    let r = 0.78 * pulse;
    let prof: Vec<(f64, f64)> = (0..=8).map(|i| {
        let a = i as f64 / 8.0 * std::f64::consts::PI;
        ((r * a.sin()).max(0.03), -r * a.cos())
    }).collect();
    add_lathe!(sc, &prof, [232, 142, 78], 0.45, 6.0);
    // soft "!" mark
    add_box!([sc[0], sc[1] + 0.2 * pulse, sc[2] + r * 0.95], [0.15, 0.55 * pulse, 0.06],
             [255, 252, 244], 1.0, 0.0, 3.0);
    add_disc!([sc[0], sc[1] - 0.34 * pulse, sc[2] + r * 0.95], 0.1 * pulse, 0.1 * pulse,
              [255, 252, 244], 1.0, 0.0, 3.0);
    // little cap + hanging loop like a paper lantern
    add_lathe!([sc[0], sc[1] + r * 0.92, sc[2]], &[(0.2, 0.0), (0.13, 0.16)], wood_dark, 0.0, 4.0);

    let step_back = if let Some(tp) = word_start("patch") {
        0.5 * smooth(tp - 0.2, tp + 0.3, t) - 0.35 * smooth(dur() - 1.3, dur() - 0.5, t)
    } else { 0.5 * smooth(4.0, 4.4, t) - 0.35 * smooth(5.6, 6.2, t) };
    let char_pos = [-0.75, 0.0, 0.55 - step_back];
    let (feet, feet_z) = cam.project(char_pos);
    let (head, _) = cam.project(add(char_pos, [0.0, 3.1, 0.0]));
    items.push(Item::Char { layer: 20, depth: feet_z });
    Scene { items, cam, shield_c: sc, pulse, lamp_pts, feet, char_h: feet.1 - head.1, t }
}


// ---------- flat presenter ----------
fn draw_presenter(fb: &mut FB, t: f64, feet: (f64, f64), height_px: f64) {
    let u = height_px / 100.0;
    let cx = feet.0;
    let base = feet.1;
    let bob = 1.2 * (t * 2.2).sin();
    let (react, wave, point) = if timing().is_some() {
        let th = word_start("hacked").unwrap_or(1.8);
        let ta = word_start("attackers").unwrap_or(4.2);
        let tp = word_start("patch").unwrap_or(7.2);
        (smooth(tp - 0.2, tp + 0.3, t) * (1.0 - smooth(dur() - 1.3, dur() - 0.5, t)),
         1.0 - smooth(th - 0.35, th + 0.15, t),
         smooth(ta - 0.45, ta + 0.1, t) * (1.0 - smooth(tp - 0.35, tp + 0.15, t)))
    } else {
        (smooth(4.0, 4.4, t) * (1.0 - smooth(5.6, 6.2, t)),
         1.0 - smooth(2.0, 2.5, t),
         smooth(2.2, 2.7, t))
    };
    let lean = -4.0 * react + 2.0 * point;
    // Grounding: idle bob / react crouch move the UPPER body only. The
    // weight fades to zero at hip height and below, so the legs and shoe
    // soles stay planted on the floor plane instead of hovering with the
    // whole-body bob (the old code lifted the feet by up to ~1.6 units).
    let crouch = 2.5 * react;
    let p = |x: f64, y: f64| {
        let w = ((y - 32.0) / 28.0).clamp(0.0, 1.0);
        (cx + (x + lean * y / 100.0) * u, base - (y + (bob - crouch) * w) * u)
    };
    let lw = (1.6 * u).max(3.0);
    let skin = [242, 196, 160];
    let hood = [38, 52, 92];
    let body = [24, 120, 132];
    let pants = [40, 44, 66];
    // warm rim-light halo behind character
    let halo = p(0.0, 62.0);
    for i in 0..70 {
        let a = i as f64 / 70.0 * std::f64::consts::TAU;
        fb.blend((halo.0 + 30.0 * u * a.cos()) as i32, (halo.1 + 42.0 * u * a.sin()) as i32, [255, 190, 110], 0.35);
    }
    // Stance: feet planted on the floor plane (sole = y 0 in local units).
    // React widens the stance, point shifts weight onto the right foot;
    // both feet stay on the plane through the step-back slide.
    let foot_l = -8.0 - 2.0 * react - 0.5 * point;
    let foot_r = 8.0 + 5.0 * react + 1.5 * point;
    // Contact shadow: soft ambient pool offset left/down (window light
    // comes from back-right) plus a tight dark ellipse directly under each
    // shoe. The old single wide, faint ellipse read as no shadow at all,
    // which is what made the feet look like they were floating.
    let shadow = |fb: &mut FB, scx: f64, scy: f64, rx: f64, ry: f64, a_max: f64| {
        for y in (scy - ry) as i32..=(scy + ry) as i32 {
            for x in (scx - rx) as i32..=(scx + rx) as i32 {
                let dx = (x as f64 - scx) / rx;
                let dy = (y as f64 - scy) / ry;
                let d2 = dx * dx + dy * dy;
                if d2 < 1.0 { fb.blend(x, y, [62, 36, 20], a_max * (1.0 - d2).powf(0.7)); }
            }
        }
    };
    // Shadow pool sits mostly BEHIND the shoes on screen (floor farther
    // from camera): below the sole line it would be hidden by the caption
    // pill. Drawn WITHOUT the presenter depth gate: the gate is a vertical
    // plane at the character's depth, so it diagonally clipped the shadow
    // where the floor plane runs nearer than that plane (right side at
    // this camera angle) — a key reason the feet looked ungrounded.
    // Foreground furniture is drawn after the character and still
    // occludes the shadow correctly.
    let saved_gate = fb.zgate.take();
    shadow(fb, cx - 4.0 * u, base - 0.8 * u, 22.0 * u, 4.6 * u, 0.45);
    for fx in [foot_l, foot_r] {
        let c = p(fx + 0.5, 0.0);
        shadow(fb, c.0, base - 0.3 * u, 10.0 * u, 2.8 * u, 0.65);
    }
    fb.zgate = saved_gate;
    for (sgn, fx) in [(-1.0, foot_l), (1.0, foot_r)] {
        let hip = p(6.0 * sgn, 34.0);
        let ankle = p(fx, 5.8);
        fb.line(hip, ankle, 7.0 * u, pants);
        // shoe with a FLAT sole sitting exactly on the floor plane (local
        // y = 0); the old ellipse shoe bottomed out above the plane and
        // bobbed with the body. Dark sole strip sells the contact.
        let shoe: Vec<(f64, f64)> = [(-6.5, 0.0), (7.5, 0.0), (8.0, 1.6), (6.0, 4.2),
                                     (1.5, 6.2), (-3.6, 5.8), (-6.4, 3.0)]
            .iter().map(|(dx, dy)| p(fx + dx, *dy)).collect();
        fb.fill_poly(&shoe, [235, 235, 240]);
        let sole: Vec<(f64, f64)> = [(-6.5, 0.0), (7.5, 0.0), (7.8, 1.0), (-6.4, 1.0)]
            .iter().map(|(dx, dy)| p(fx + dx, *dy)).collect();
        fb.fill_poly(&sole, [92, 58, 40]);
        // outline the upper chain; sole stroke inset so its lower edge
        // lands exactly on the floor plane, never below it
        for i in 1..shoe.len() {
            fb.line(shoe[i], shoe[(i + 1) % shoe.len()], lw * 0.75, INK);
        }
        let inset = lw * 0.75 / (2.0 * u);
        fb.line(p(fx - 6.5, inset), p(fx + 7.5, inset), lw * 0.75, INK);
    }
    let torso = vec![p(-15.0, 62.0), p(15.0, 62.0), p(12.0, 32.0), p(-12.0, 32.0)];
    fb.fill_poly(&torso, body);
    fb.poly_outline(&torso, lw, INK);
    fb.line(p(0.0, 62.0), p(0.0, 34.0), 1.8 * u, [240, 200, 60]);
    let pocket = vec![p(-8.0, 42.0), p(8.0, 42.0), p(8.0, 34.0), p(-8.0, 34.0)];
    fb.poly_outline(&pocket, (lw - 2.0).max(2.0), INK);
    let sh_l = p(-14.0, 58.0);
    let sh_r = p(14.0, 58.0);
    let hand_l = p(-24.0, 36.0 + 2.0 * (t * 2.2).sin());
    let wave_hand = p(30.0 + 5.0 * (t * 9.0).sin(), 82.0);
    let point_hand = p(38.0, 60.0);
    let rest = p(24.0, 36.0);
    let mut hx = wave_hand.0 * wave + point_hand.0 * point;
    let mut hy = wave_hand.1 * wave + point_hand.1 * point;
    if wave + point < 1.0 {
        hx += rest.0 * (1.0 - wave - point);
        hy += rest.1 * (1.0 - wave - point);
    }
    let react_hand = p(30.0, 84.0);
    let hand_r = (hx * (1.0 - react) + react_hand.0 * react,
                  hy * (1.0 - react) + react_hand.1 * react);
    for (sh, ha) in [(sh_l, hand_l), (sh_r, hand_r)] {
        let el = ((sh.0 + ha.0) / 2.0, (sh.1 + ha.1) / 2.0 + 4.0 * u);
        fb.line(sh, el, 6.5 * u, body);
        fb.line(el, ha, 6.5 * u, body);
        fb.disc(ha.0, ha.1, 4.2 * u, skin);
        fb.ellipse_outline(ha.0, ha.1, 4.2 * u, 4.2 * u, lw, INK);
    }
    let head_c = p(0.0, 76.0);
    let hr = 17.0 * u;
    fb.ellipse(head_c.0, head_c.1 - hr * 0.08, hr * 1.12, hr * 1.14, hood);
    fb.ellipse_outline(head_c.0, head_c.1 - hr * 0.08, hr * 1.12, hr * 1.14, lw, INK);
    let peak = vec![p(-9.0, 90.0), p(4.0, 99.0), p(11.0, 88.0)];
    fb.fill_poly(&peak, hood);
    fb.poly_outline(&peak, lw, INK);
    fb.ellipse(head_c.0, head_c.1 + hr * 0.02, hr * 0.82, hr * 0.9, skin);
    fb.ellipse_outline(head_c.0, head_c.1 + hr * 0.02, hr * 0.82, hr * 0.9, lw, INK);
    let look = 2.2 * point;
    let er = (1.7 + 1.3 * react) * u;
    for sgn in [-1.0, 1.0] {
        let e = p(6.0 * sgn + look, 78.0);
        fb.ellipse(e.0, e.1, er, er * 1.25, [18, 18, 26]);
        fb.line(p(3.0 * sgn + look, 83.0 - 2.0 * react),
                p(9.0 * sgn + look, 84.0 + 2.0 * react), (1.1 * u).max(2.0), INK);
    }
    let talk = match timing() {
        Some(tm) if !tm.mouth.is_empty() => {
            let fi = (t * FPS) as usize;
            tm.mouth.get(fi).copied().unwrap_or(0.0)
        }
        _ => 0.5 + 0.5 * (t * 11.0).sin(),
    };
    let mw = (5.5 - 2.5 * react) * u;
    let mh = (0.7 + 3.4 * talk).max(0.7 + 4.5 * react * (1.0 - talk)) * u;
    let m = p(look * 0.6, 68.0);
    fb.ellipse(m.0, m.1, mw, mh, [110, 45, 45]);
    fb.ellipse_outline(m.0, m.1, mw, mh, (lw - 2.0).max(2.0), INK);
}

// Caption glyphs: Noto Sans Bold 72px rasterised to 1-bit bitmaps (embedded, zero-dep).
// (char, advance, xoff, yoff_from_baseline_top, w, h, rows_hex MSB-first)
const GLYPHS: &[(char, i32, i32, i32, usize, usize, &str)] = &[
    ('a', 43, 3, 37, 36, 41, "000030000/003fffc00/01fffff80/07fffffc0/0fffffff0/0fffffff8/07ffffff8/07ffffffc/03ffffffc/03f003ffe/018001ffe/000000ffe/000000ffe/000000ffe/000000ffe/000000ffe/001fffffe/01ffffffe/07ffffffe/0fffffffe/1fffffffe/3fffffffe/7fff00ffe/7ff800ffe/fff000ffe/fff000ffe/ffe000ffe/ffe000ffe/ffe000ffe/ffe001ffe/fff003ffe/fff80fffe/7fffffffe/7fffffffe/7fffffffe/3fffff3fe/1ffffe3fe/1ffffc1fe/07fff81fe/01ffe01fe/001c00000"),
    ('b', 46, 5, 22, 38, 56, "7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0070000/7fe07ff000/7fe1fffc00/7fe3fffe00/7fe7ffff00/7fefffff80/7fffffffc0/7fffffffe0/7fffffffe0/7fff87fff0/7ffc01fff0/7ff800fff0/7ff8007ff8/7ff0007ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0007ff8/7ff0007ff8/7ff8007ff8/7ffc00fff0/7ffe01fff0/7fff87fff0/7fffffffe0/7fffffffe0/7fffffffc0/7fefffff80/7fc7ffff00/7fc3fffe00/7f81fffc00/7f807ff000/0000070000"),
    ('c', 37, 3, 37, 32, 41, "00003c00/000fffe0/003ffffc/00ffffff/01fffffe/07fffffe/07fffffe/0ffffffc/1ffffffc/3fff83f8/3ffe0038/3ffc0000/7ff80000/7ff80000/7ff00000/7ff00000/fff00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/fff00000/fff00000/7ff00000/7ff00000/7ff80000/7ffc0006/3ffe001e/3fff81fe/1ffffffe/1ffffffe/0ffffffe/07fffffe/03fffffe/01fffffc/007ffff8/001fffe0/00007800"),
    ('d', 46, 3, 22, 37, 56, "0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0003803ff8/003ff83ff8/00fffe3ff8/03ffff1ff8/07ffff9ff8/0fffffdff8/0ffffffff8/1ffffffff8/3ffffffff8/3fff87fff8/3ffe00fff8/7ffc007ff8/7ff8007ff8/7ff0003ff8/7ff0003ff8/fff0003ff8/fff0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/fff0001ff8/fff0003ff8/7ff0003ff8/7ff0003ff8/7ff8007ff8/7ffc007ff8/3ffe00fff8/3fff87fff8/3ffffffff8/1ffffffff8/0ffffffff8/0fffffdff8/07ffff9ff8/03ffff0ff8/00fffe0ff8/003ff80ff8/0003000000"),
    ('e', 43, 3, 37, 37, 41, "0000380000/000fffc000/003ffff000/00fffffc00/01fffffe00/07ffffff00/07ffffff80/0fffffffc0/1fffffffc0/1ffe01ffe0/3ffc00ffe0/3ff8007ff0/7ff0003ff0/7ff0003ff0/7ff0003ff0/7fe0003ff0/fffffffff0/fffffffff8/fffffffff8/fffffffff8/fffffffff8/fffffffff8/fffffffff8/ffe0000000/ffe0000000/7ff0000000/7ff0000000/7ff0000000/7ff8000000/3ff8000000/3ffe0000c0/1fff000fc0/1fffffffc0/0fffffffc0/07ffffffc0/03ffffffc0/01ffffffc0/00ffffffc0/003fffff00/0007fffc00/00001e0000"),
    ('f', 28, 1, 22, 31, 55, "0001ffc0/000ffffc/003ffffc/007ffffc/00fffff8/00fffff8/01fffff8/01fffff0/01fffff0/01ffe020/03ffc000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/07ffffc0/1fffffc0/7fffffc0/ffffffc0/ffffffc0/ffffffc0/ffffffc0/ffffffc0/7fffffc0/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000/03ff8000"),
    ('g', 46, 3, 37, 37, 57, "0003800000/003ff80ff8/00fffe0ff8/03ffff1ff8/07ffff9ff8/0fffffdff8/0ffffffff8/1ffffffff8/1ffffffff8/3fff87fff8/3ffe00fff8/7ffc007ff8/7ff8007ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/fff0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/fff0001ff8/fff0001ff8/7ff0003ff8/7ff0003ff8/7ff8003ff8/7ffc007ff8/3ffe00fff8/3fff87fff8/3ffffffff8/1ffffffff8/0ffffffff8/0ffffffff8/07ffffbff8/03ffff3ff8/00fffe3ff8/007ff83ff8/0003003ff8/0000003ff8/0000003ff8/0000003ff8/0000007ff8/0000007ff0/100000fff0/1e0001fff0/1ff007ffe0/1fffffffe0/1fffffffc0/1fffffff80/1fffffff00/1ffffffe00/1ffffff800/07ffffe000/007fff0000"),
    ('h', 47, 5, 22, 37, 55, "7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0030000/7fe07ff800/7fe1fffe00/7fe3ffff80/7fe7ffffc0/7fefffffe0/7fffffffe0/7ffffffff0/7ffffffff0/7fff83fff0/7ffe00fff8/7ffc007ff8/7ff8007ff8/7ff8003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8"),
    ('i', 22, 5, 22, 12, 55, "1f8/7fe/7fe/fff/fff/fff/fff/fff/7fe/3fc/1f8/000/000/000/000/000/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe"),
    ('j', 22, -5, 22, 22, 72, "0007e0/001ff8/001ff8/003ffc/003ffc/003ffc/003ffc/003ffc/001ff8/000ff0/0007e0/000000/000000/000000/000000/000000/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/001ff8/003ff8/003ff8/003ff8/003ff8/00fff8/fffff8/fffff0/fffff0/fffff0/ffffe0/ffffc0/ffff80/fffe00/3ff000"),
    ('k', 45, 5, 22, 40, 55, "7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0003ffc/7fe0007ff8/7fe000fff0/7fe001fff0/7fe003ffe0/7fe007ffc0/7fe007ff80/7fe00fff00/7fe01ffe00/7fe03ffc00/7fe07ff800/7fe0fff000/7fe1ffe000/7fe3ffc000/7fe7ffc000/7fe7ff8000/7fefff0000/7ffffe0000/7fffff0000/7fffff8000/7fffffc000/7fffffc000/7fffffe000/7ffffff000/7ffe7ff800/7ff87ff800/7ff03ffc00/7fe01ffe00/7fe00fff00/7fe00fff80/7fe007ff80/7fe003ffc0/7fe003ffe0/7fe001fff0/7fe000fff0/7fe0007ff8/7fe0007ffc/7fe0003ffe/7fe0001ffe"),
    ('l', 22, 5, 22, 12, 55, "7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe/7fe"),
    ('m', 71, 5, 37, 61, 40, "0000070000070000/7f80fff8007ff800/7f83fffe01fffe00/7fc7ffff07ffff00/7fcfffff8fffff80/7fdfffffdfffffc0/7fffffffffffffe0/7fffffffffffffe0/7ffffffffffffff0/7fff87ffff83fff0/7ffe01fffe01fff0/7ffc00fffc00fff0/7ff800fffc007ff0/7ff8007ff8007ff0/7ff0007ff8007ff0/7ff0007ff0007ff0/7ff0007ff0007ff0/7ff0007ff0003ff0/7ff0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0/7fe0007ff0003ff0"),
    ('n', 47, 5, 37, 37, 40, "0000030000/7f807ff800/7f81fffe00/7fc7ffff80/7fcfffffc0/7fdfffffe0/7fffffffe0/7ffffffff0/7ffffffff0/7fff83fff0/7ffe00fff8/7ffc007ff8/7ff8007ff8/7ff8003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8"),
    ('o', 45, 3, 37, 39, 41, "0000380000/000fffc000/003ffff800/00fffffc00/01ffffff00/07ffffff80/07ffffffc0/0fffffffe0/1fffffffe0/1fff83fff0/3ffe00fff0/3ffc007ff8/7ff8003ff8/7ff0003ff8/7ff0001ffc/7ff0001ffc/fff0001ffc/ffe0001ffc/ffe0001ffc/ffe0001ffc/ffe0001ffc/ffe0001ffc/ffe0001ffc/ffe0001ffc/fff0001ffc/7ff0001ffc/7ff0001ffc/7ff0003ffc/7ff8003ff8/3ffc007ff8/3ffe00fff0/1fff83fff0/1fffffffe0/0fffffffe0/07ffffffc0/03ffffff80/01ffffff00/00fffffe00/003ffff800/000fffc000/0000380000"),
    ('p', 46, 5, 37, 38, 57, "0000070000/7fc07ff000/7fc1fffc00/7fc3fffe00/7fc7ffff00/7fefffff80/7fffffffc0/7fffffffe0/7fffffffe0/7fff87fff0/7ffc01fff0/7ff800fff0/7ff8007ff8/7ff0007ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0007ff8/7ff8007ff0/7ffc00fff0/7ffe01fff0/7fff87ffe0/7fffffffe0/7fffffffc0/7fffffffc0/7fffffff80/7fefffff00/7fe7fffe00/7fe1fffc00/7fe0fff000/7fe0070000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000/7fe0000000"),
    ('q', 46, 3, 37, 37, 57, "0003800000/003ff80ff8/00fffe0ff8/03ffff1ff8/07ffff9ff8/0fffffdff8/0ffffffff8/1ffffffff8/3ffffffff8/3fff87fff8/3ffe00fff8/7ffc007ff8/7ff8007ff8/7ff0003ff8/7ff0003ff8/fff0003ff8/fff0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/ffe0001ff8/fff0001ff8/fff0003ff8/7ff0003ff8/7ff0003ff8/7ff8007ff8/7ffc007ff8/3ffe00fff8/3fff87fff8/3ffffffff8/1ffffffff8/0ffffffff8/0ffffffff8/07ffffbff8/03ffff3ff8/00fffe3ff8/003ff83ff8/0003003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8/0000003ff8"),
    ('r', 33, 5, 37, 27, 40, "0000038/7f803fc/7f80ffc/7f83ffc/7fc7ffc/7fcfffc/7fcfffc/7fdfffc/7fffffc/7fffffc/7fffff8/7fff800/7ffe000/7ffc000/7ff8000/7ff0000/7ff0000/7ff0000/7ff0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000/7fe0000"),
    ('s', 36, 3, 37, 31, 41, "00018000/00ffff00/03ffffe0/0ffffff8/1ffffff8/3ffffff8/7ffffff0/7ffffff0/fffffff0/fff007e0/ffe000e0/ffe00000/ffe00000/fff80000/7ffe0000/7fff8000/7fffe000/3ffffc00/1fffff00/0fffff80/07ffffe0/01fffff0/007ffff8/000ffff8/0003fffc/0000fffc/00003ffc/00001ffc/00001ffc/00001ffc/f0001ffc/fe003ffc/fffffff8/fffffff8/fffffff8/fffffff0/ffffffe0/ffffffc0/7fffff00/0ffffc00/001f0000"),
    ('t', 31, 1, 29, 28, 49, "007f800/007f800/007f800/00ff800/00ff800/00ff800/01ff800/01ff800/01ff800/03fffff/0ffffff/1ffffff/7ffffff/7ffffff/7ffffff/7ffffff/7ffffff/7fffffe/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ff800/03ffc00/03ffe0f/03fffff/03fffff/01fffff/01fffff/00fffff/007ffff/003ffff/000fffc/0000f00"),
    ('u', 47, 5, 38, 37, 40, "ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0007ff8/ffe0007ff8/ffe0007ff8/fff0007ff8/fff000fff8/7ff801fff8/7ff803fff8/7ffe0ffff8/7ffffffff8/3ffffffff8/3ffffffff8/1fffffdff8/0fffff9ff8/07ffff0ff8/03fffe0ff8/00fff80ff8/0007000000"),
    ('v', 41, 0, 38, 41, 39, "ffe00007ff8/7ff00007ff0/7ff00007ff0/7ff0000fff0/3ff8000ffe0/3ff8000ffe0/3ffc001ffe0/1ffc001ffc0/1ffc001ffc0/0ffe003ff80/0ffe003ff80/0ffe003ff80/07ff007ff00/07ff007ff00/07ff007fe00/03ff80ffe00/03ff80ffe00/01ff80ffc00/01ffc1ffc00/01ffc1ffc00/00ffc1ff800/00ffe3ff800/007fe3ff000/007fe3ff000/007fe7ff000/003ff7fe000/003ff7fe000/003ff7fc000/001ff7fc000/001ffffc000/000ffff8000/000ffff8000/000ffff8000/0007fff0000/0007fff0000/0003ffe0000/0003ffe0000/0003ffe0000/0001ffc0000"),
    ('w', 62, 0, 38, 61, 39, "7ff0007ff8003ff8/7ff0007ff8003ff8/7ff000fff8003ff0/3ff000fffc007ff0/3ff800fffc007ff0/3ff801fffc007fe0/1ff801fffc007fe0/1ff801fffe00ffe0/1ffc01fffe00ffe0/1ffc03fdfe00ffc0/0ffc03fdfe01ffc0/0ffc03fcff01ffc0/0ffe03fcff01ff80/07fe07f8ff01ff80/07fe07f8ff03ff80/07fe07f87f83ff00/07ff07f87f83ff00/03ff0ff87f83ff00/03ff0ff07f87ff00/03ff0ff07fc7fe00/01ff8ff03fc7fe00/01ff8ff03fc7fe00/01ff9fe03fc7fc00/01ff9fe03fcffc00/00ff9fe01feffc00/00ff9fe01feffc00/00ffdfc01feff800/007fdfc01feff800/007fffc00feff800/007fffc00ffff000/007fff800ffff000/003fff800ffff000/003fff800ffff000/003fff8007ffe000/001fff8007ffe000/001fff0007ffe000/001fff0007ffc000/001fff0003ffc000/000fff0003ffc000"),
    ('x', 42, 0, 38, 42, 39, "7ffc000fff0/3ffc000fff0/1ffe001ffe0/1ffe003ffc0/0fff003ffc0/07ff807ff80/07ff80fff00/03ffc0fff00/01ffc1ffe00/01ffe1ffc00/00fff3ffc00/007ff7ff800/007fffff000/003fffff000/001ffffe000/001ffffc000/000ffffc000/0007fff8000/0007fff0000/0007fff0000/0007fff8000/000ffff8000/001ffffc000/001ffffe000/003ffffe000/007fffff000/007ff7ff800/00fff3ffc00/01ffe3ffc00/01ffe1ffe00/03ffc0fff00/07ff80fff00/07ff807ff80/0fff003ffc0/1ffe003ffc0/1ffe001ffe0/3ffc001fff0/7ffc000fff0/7ff80007ff8"),
    ('y', 41, 0, 38, 41, 56, "fff00007ff8/7ff00007ff0/7ff80007ff0/7ff8000fff0/3ff8000ffe0/3ffc000ffe0/1ffc001ffe0/1ffc001ffc0/1ffe001ffc0/0ffe003ff80/0ffe003ff80/07ff003ff80/07ff007ff00/07ff007ff00/03ff807ff00/03ff80ffe00/01ff80ffe00/01ffc0ffc00/01ffc1ffc00/00ffc1ffc00/00ffe1ff800/007fe3ff800/007fe3ff800/007ff3ff000/003ff7ff000/003ff7fe000/001ff7fe000/001ffffe000/001ffffc000/000ffffc000/000ffff8000/0007fff8000/0007fff8000/0007fff0000/0003fff0000/0003fff0000/0001ffe0000/0001ffe0000/0001ffc0000/0001ffc0000/0001ffc0000/0001ff80000/0003ff80000/0007ff80000/0007ff00000/000fff00000/003ffe00000/3ffffe00000/3ffffc00000/3ffff800000/3ffff800000/3ffff000000/3fffc000000/3fff8000000/3ffe0000000/1ff00000000"),
    ('z', 35, 1, 38, 32, 39, "3ffffffe/3ffffffe/3ffffffe/3ffffffe/3ffffffe/3ffffffe/3ffffffe/3ffffffe/3ffffffe/00003ffc/00003ff8/00007ff0/0000ffe0/0001ffe0/0001ffc0/0003ff80/0007ff00/000fff00/000ffe00/001ffc00/003ff800/007ff000/00fff000/00ffe000/01ffc000/03ff8000/07ff8000/07ff0000/0ffe0000/1ffc0000/3fffffff/3fffffff/7fffffff/7fffffff/7fffffff/7fffffff/7fffffff/7fffffff/7fffffff"),
    ('A', 50, 0, 26, 50, 51, "00003fff00000/00003fff00000/00007fff00000/00007fff80000/0000ffff80000/0000ffff80000/0000ffffc0000/0001ffffc0000/0001ffffe0000/0001ffffe0000/0003ff7fe0000/0003ff3ff0000/0003ff3ff0000/0007fe3ff0000/0007fe1ff8000/0007fe1ff8000/000ffe1ff8000/000ffc0ffc000/001ffc0ffc000/001ffc0ffe000/001ff807fe000/003ff807fe000/003ff807ff000/003ff007ff000/007ff003ff000/007ff003ff800/007fe003ff800/00ffe001ff800/00ffe001ffc00/00ffc001ffc00/01ffffffffc00/01ffffffffe00/01ffffffffe00/03fffffffff00/03fffffffff00/07fffffffff00/07fffffffff80/07fffffffff80/0ffffffffff80/0ffe00003ffc0/0ffe00001ffc0/1ffe00001ffc0/1ffc00001ffe0/1ffc00000ffe0/3ffc00000ffe0/3ff800000fff0/3ff8000007ff0/7ff8000007ff8/7ff8000007ff8/fff0000007ff8/fff0000003ffc"),
    ('B', 48, 6, 26, 39, 51, "ffffff8000/fffffff800/fffffffe00/ffffffff80/ffffffffc0/ffffffffe0/fffffffff0/fffffffff0/fffffffff8/ffe001fff8/ffe0007ff8/ffe0007ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0003ff8/ffe0007ff8/ffe000fff0/ffe003fff0/ffffffffe0/ffffffffc0/ffffffff80/fffffffe00/fffffffe00/ffffffff80/ffffffffe0/fffffffff0/fffffffff8/ffe001fff8/ffe0007ffc/ffe0003ffc/ffe0001ffc/ffe0001ffc/ffe0001ffe/ffe0001ffe/ffe0001ffe/ffe0001ffe/ffe0001ffc/ffe0003ffc/ffe0007ffc/ffe001fffc/fffffffff8/fffffffff8/fffffffff0/ffffffffe0/ffffffffc0/ffffffff80/fffffffe00/fffffff800/ffffff8000"),
    ('C', 46, 4, 25, 40, 53, "00001ffc00/0001ffffc0/0007fffff8/001ffffffe/003ffffffe/00fffffffe/01fffffffc/03fffffffc/03fffffff8/07fff007f8/0fffc000f8/0fff000030/1ffe000000/1ffe000000/3ffc000000/3ffc000000/7ff8000000/7ff8000000/7ff0000000/7ff0000000/7ff0000000/fff0000000/fff0000000/fff0000000/fff0000000/fff0000000/ffe0000000/fff0000000/fff0000000/fff0000000/fff0000000/fff0000000/7ff0000000/7ff0000000/7ff0000000/7ff8000000/7ff8000000/3ffc000000/3ffc000000/3ffe000000/1fff000000/1fff800008/0fffc00078/0ffff80ff8/07fffffff8/03fffffff8/01fffffff8/00fffffff8/007ffffff8/001ffffff8/0007fffff0/0001ffff80/0000038000"),
    ('D', 53, 6, 26, 44, 51, "fffffe00000/ffffffe0000/fffffffc000/ffffffff000/ffffffffc00/ffffffffe00/fffffffff00/fffffffff80/fffffffffc0/ffe001fffe0/ffe0007ffe0/ffe0001fff0/ffe0000fff8/ffe00007ff8/ffe00007ff8/ffe00003ffc/ffe00003ffc/ffe00001ffc/ffe00001ffe/ffe00001ffe/ffe00001ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00001ffe/ffe00001ffe/ffe00001ffe/ffe00001ffc/ffe00003ffc/ffe00003ffc/ffe00003ffc/ffe00007ff8/ffe0000fff8/ffe0001fff0/ffe0003fff0/ffe0007ffe0/ffe003fffc0/fffffffffc0/fffffffff80/fffffffff00/ffffffffe00/ffffffff800/fffffffe000/fffffff8000/ffffffe0000/fffffc00000"),
    ('E', 40, 6, 26, 31, 51, "fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc"),
    ('F', 40, 6, 26, 30, 51, "fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/fffffffc/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/fffffff8/fffffff0/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000/ffe00000"),
    ('G', 52, 4, 25, 43, 53, "000007ff800/0000fffffc0/0003ffffff8/000fffffffc/003fffffffc/007fffffff8/00ffffffff8/01ffffffff0/03ffffffff0/07fffc007f0/0fffe0000e0/0fffc000000/1fff8000000/1fff0000000/3ffe0000000/3ffc0000000/3ffc0000000/7ff80000000/7ff80000000/7ff00000000/7ff00000000/fff00000000/fff00000000/fff003ffffc/fff003ffffc/fff003ffffc/ffe003ffffc/fff003ffffc/fff003ffffc/fff003ffffc/fff003ffffc/fff003ffffc/7ff00000ffc/7ff00000ffc/7ff80000ffc/7ff80000ffc/7ff80000ffc/3ffc0000ffc/3ffc0000ffc/3ffe0000ffc/1fff0000ffc/1fff8000ffc/0fffe000ffc/07fffc07ffc/07ffffffffc/03ffffffffc/01ffffffffc/00ffffffffc/007fffffffc/001fffffffc/0007ffffff0/0000fffff00/000003e0000"),
    ('H', 55, 6, 26, 43, 51, "ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffffffffffe/ffffffffffe/ffffffffffe/ffffffffffe/ffffffffffe/ffffffffffe/ffffffffffe/ffffffffffe/ffffffffffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe/ffe00000ffe"),
    ('I', 28, 2, 26, 24, 51, "ffffff/ffffff/ffffff/ffffff/ffffff/ffffff/ffffff/3ffffc/07ffe0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/03ffc0/07ffe0/1ffff8/7ffffe/ffffff/ffffff/ffffff/ffffff/ffffff/ffffff"),
    ('J', 24, -6, 26, 24, 66, "000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/000ffe/001ffe/001ffc/007ffc/7ffffc/7ffff8/7ffff8/7ffff0/7fffe0/7fffc0/7fff80/7ffe00/7ff000"),
    ('K', 48, 6, 26, 42, 51, "ffe00007ff8/ffe0000fff8/ffe0000fff0/ffe0001ffe0/ffe0003ffc0/ffe0007ff80/ffe000fff80/ffe000fff00/ffe001ffe00/ffe003ffc00/ffe007ff800/ffe00fff800/ffe00fff000/ffe01ffe000/ffe03ffc000/ffe07ffc000/ffe0fff8000/ffe0fff0000/ffe1ffe0000/ffe3ffc0000/ffe7ffc0000/ffe7ff80000/ffefff00000/ffffff00000/ffffff80000/ffffffc0000/ffffffc0000/ffffffe0000/ffffffe0000/fffffff0000/fffefff8000/fff87ff8000/fff03ffc000/ffe03ffe000/ffe01ffe000/ffe00fff000/ffe00fff800/ffe007ff800/ffe007ffc00/ffe003ffe00/ffe001ffe00/ffe001fff00/ffe000fff00/ffe0007ff80/ffe0007ffc0/ffe0003ffc0/ffe0001ffe0/ffe0001fff0/ffe0000fff0/ffe0000fff8/ffe00007ffc"),
    ('L', 41, 6, 26, 33, 51, "ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffffffff0/ffffffff0/ffffffff0/ffffffff0/ffffffff0/ffffffff0/ffffffff0/ffffffff0/ffffffff0"),
    ('M', 68, 6, 26, 56, 51, "ffff000000fffe/ffff000000fffe/ffff000000fffe/ffff000001fffe/ffff800001fffe/ffff800001fffe/ffff800003fffe/ffffc00003fffe/ffffc00003fffe/ffffc00007fffe/ffffe00007fffe/ffffe00007fffe/ffffe0000ffbfe/ffdff0000ffbfe/ffdff0000ffbfe/ffdff0001ff3fe/ffcff8001ff7fe/ffcff8001ff7fe/ffcff8003fe7fe/ffcff8003fe7fe/ffc7fc003fe7fe/ffc7fc007fc7fe/ffc7fc007fc7fe/ffc3fe007f87fe/ffc3fe00ff87fe/ffc3fe00ff87fe/ffc1ff00ff07fe/ffc1ff01ff07fe/ffc1ff01ff07fe/ffc0ff81fe07fe/ffc0ff83fe07fe/ffc0ff83fe07fe/ffc0ff83fc07fe/ffc07fc7fc07fe/ffc07fc7fc07fe/ffc07fc7f807fe/ffc03feff807fe/ffc03feff807fe/ffc03feff007fe/ffc01ffff007fe/ffc01ffff007fe/ffc01fffe007fe/ffc00fffe007fe/ffc00fffe007fe/ffc00fffc007fe/ffc00fffc007fe/ffc007ffc007fe/ffc007ff8007fe/ffc007ff8007fe/ffc003ff8007fe/ffc003ff0007fe"),
    ('N', 59, 6, 26, 47, 51, "fffe00000ffc/fffe00000ffc/ffff00000ffc/ffff00000ffc/ffff80000ffc/ffffc0000ffc/ffffc0000ffc/ffffe0000ffc/ffffe0000ffc/fffff0000ffc/fffff0000ffc/fffff8000ffc/fffffc000ffc/fffffc000ffc/ffdffe000ffc/ffdffe000ffc/ffcfff000ffc/ffc7ff000ffc/ffc7ff800ffc/ffc3ffc00ffc/ffc3ffc00ffc/ffc1ffe00ffc/ffc1ffe00ffc/ffc0fff00ffc/ffc07ff80ffc/ffc07ff80ffc/ffc03ffc0ffc/ffc03ffc0ffc/ffc01ffe0ffc/ffc00ffe0ffc/ffc00fff0ffc/ffc007ff8ffc/ffc007ff87fc/ffc003ffc7fc/ffc001ffc7fc/ffc001ffe7fc/ffc000fff7fc/ffc000fff7fc/ffc0007ffffc/ffc0007ffffc/ffc0003ffffc/ffc0001ffffc/ffc0001ffffc/ffc0000ffffc/ffc0000ffffc/ffc00007fffc/ffc00003fffc/ffc00003fffc/ffc00001fffc/ffc00001fffc/ffc00000fffc"),
    ('O', 57, 4, 25, 50, 53, "00001ffe00000/0001ffffe0000/000ffffff8000/003ffffffe000/007fffffff000/00ffffffffc00/01ffffffffe00/03ffffffffe00/07fffffffff00/0ffff003fff80/0fffc000fffc0/1fff00007ffc0/1ffe00003ffe0/3ffe00001ffe0/3ffc00001ffe0/3ffc00000fff0/7ff800000fff0/7ff800000fff0/7ff8000007ff0/7ff0000007ff8/7ff0000007ff8/fff0000007ff8/fff0000007ff8/fff0000007ff8/fff0000003ff8/fff0000003ff8/fff0000003ff8/fff0000003ff8/fff0000003ff8/fff0000007ff8/fff0000007ff8/fff0000007ff8/7ff0000007ff8/7ff0000007ff8/7ff8000007ff0/7ff800000fff0/7ff800000fff0/3ffc00001fff0/3ffc00001ffe0/1ffe00003ffe0/1fff00003ffc0/0fff8000fffc0/0fffe001fff80/07fffc0ffff80/07fffffffff00/03ffffffffe00/01ffffffffc00/00ffffffff800/003fffffff000/001ffffffc000/0007fffff0000/0000ffff80000/000001c000000"),
    ('P', 45, 6, 26, 36, 51, "fffffe000/ffffffe00/fffffff80/fffffffe0/ffffffff0/ffffffff8/ffffffff8/ffffffffc/ffffffffe/ffe007ffe/ffe001ffe/ffe000fff/ffe000fff/ffe0007ff/ffe0007ff/ffe0007ff/ffe0007ff/ffe0007ff/ffe0007ff/ffe000fff/ffe000ffe/ffe001ffe/ffe003ffe/ffe01fffc/ffffffffc/ffffffff8/ffffffff8/ffffffff0/fffffffe0/fffffff80/fffffff00/ffffff800/fffff0000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000/ffe000000"),
    ('Q', 57, 4, 25, 50, 64, "00001ffe00000/0001ffffe0000/000ffffff8000/003ffffffe000/007fffffff000/00ffffffffc00/01ffffffffe00/03ffffffffe00/07fffffffff00/0ffff003fff80/0fffc000fffc0/1fff00007ffc0/1ffe00003ffe0/3ffe00001ffe0/3ffc00001ffe0/3ffc00000fff0/7ff800000fff0/7ff800000fff0/7ff8000007ff0/7ff0000007ff8/7ff0000007ff8/fff0000007ff8/fff0000007ff8/fff0000007ff8/fff0000003ff8/fff0000003ff8/fff0000003ff8/fff0000003ff8/fff0000003ff8/fff0000007ff8/fff0000007ff8/fff0000007ff8/7ff0000007ff8/7ff0000007ff8/7ff8000007ff0/7ff800000fff0/7ff800000fff0/3ffc00001fff0/3ffc00001ffe0/1ffe00003ffe0/1fff00003ffc0/0fff8000fffc0/0fffe001fff80/07fffc0ffff80/07fffffffff00/03ffffffffe00/01ffffffffc00/00ffffffff800/003fffffff000/001ffffffc000/0007fffff8000/0000fffffc000/000001fffc000/0000003ffe000/0000001fff000/0000000fff800/00000007ffc00/00000007ffe00/00000003fff00/00000001fff80/00000000fffc0/000000007ffe0/000000003fff0/000000003fff0"),
    ('R', 48, 6, 26, 42, 51, "fffffe00000/ffffffe0000/fffffff8000/fffffffe000/ffffffff000/ffffffff800/ffffffffc00/ffffffffc00/ffffffffe00/ffe007ffe00/ffe001ffe00/ffe000fff00/ffe000fff00/ffe0007ff00/ffe0007ff00/ffe0007ff00/ffe0007ff00/ffe0007ff00/ffe000fff00/ffe000ffe00/ffe001ffe00/ffe007ffc00/ffffffffc00/ffffffff800/ffffffff000/fffffffe000/fffffffc000/fffffff0000/ffffffe0000/ffffffe0000/fffffff0000/ffe07ff8000/ffe03ff8000/ffe01ffc000/ffe01ffe000/ffe00ffe000/ffe00fff000/ffe007ff800/ffe003ff800/ffe003ffc00/ffe001ffe00/ffe000ffe00/ffe000fff00/ffe0007ff80/ffe0007ff80/ffe0003ffc0/ffe0001ffe0/ffe0001ffe0/ffe0000fff0/ffe0000fff8/ffe00007ff8"),
    ('S', 40, 3, 25, 34, 53, "0007ff000/003ffff00/00fffffe0/03ffffff8/07ffffff8/0fffffff8/1fffffff0/3fffffff0/3fffffff0/3ffc01fe0/7ff8003e0/7ff0000c0/7ff000000/7ff000000/7ff000000/7ff000000/7ff000000/7ff800000/7ffe00000/3fff00000/3fffc0000/1ffff0000/1ffffc000/0fffff000/07ffffc00/03ffffe00/01fffff80/007ffffc0/003ffffe0/000fffff0/0003ffff0/0000ffff8/00003fff8/00000fff8/000007ffc/000003ffc/000001ffc/000001ffc/000001ffc/000001ffc/e00001ffc/f80003ff8/ff0007ff8/fff01fff8/ffffffff0/ffffffff0/fffffffe0/fffffffc0/fffffff80/ffffffe00/1fffffc00/03fffe000/000780000"),
    ('T', 42, 1, 26, 40, 51, "fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/7ffffffffe/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000/0003ff8000"),
    ('U', 54, 6, 26, 43, 52, "ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/ffe00001ffc/fff00001ffc/7ff00003ffc/7ff00003ffc/7ff80007ff8/7ffc000fff8/3ffe001fff0/3fffc0ffff0/1ffffffffe0/0ffffffffe0/07fffffffc0/03fffffff80/01ffffffe00/00ffffffc00/003fffff000/0007fff8000/00001e00000"),
    ('V', 47, 0, 26, 47, 51, "ffe000000ffe/fff000001ffc/7ff000001ffc/7ff000001ffc/7ff800003ff8/3ff800003ff8/3ff800003ff8/3ff800007ff0/1ffc00007ff0/1ffc00007ff0/0ffc0000ffe0/0ffe0000ffe0/0ffe0000ffe0/07fe0001ffc0/07ff0001ffc0/07ff0001ffc0/03ff0003ff80/03ff8003ff80/03ff8003ff80/01ff8007ff00/01ffc007ff00/01ffc007fe00/00ffc007fe00/00ffe00ffe00/00ffe00ffc00/007fe00ffc00/007fe01ffc00/007ff01ff800/003ff01ff800/003ff03ff800/003ff83ff000/001ff83ff000/001ff87ff000/001ffc7fe000/000ffc7fe000/000ffc7fe000/000ffcffc000/0007feffc000/0007feffc000/0007feff8000/0003ffff8000/0003ffff8000/0003ffff0000/0001ffff0000/0001ffff0000/0001fffe0000/0000fffe0000/0000fffe0000/0000fffc0000/00007ffc0000/00007ffc0000"),
    ('W', 70, 0, 26, 70, 51, "ffe00007ff00001ffc/ffe00007ff00003ff8/7fe00007ff80003ff8/7ff00007ff80003ff8/7ff0000fff80003ff8/7ff0000fff80003ff0/3ff0000fffc0007ff0/3ff8000fffc0007ff0/3ff8001fffc0007ff0/3ff8001fffe0007fe0/1ff8001fffe000ffe0/1ff8001fffe000ffe0/1ffc003fffe000ffc0/1ffc003ffff000ffc0/0ffc003ffff001ffc0/0ffc003fdff001ffc0/0ffe007fdff001ff80/0ffe007fcff801ff80/07fe007fcff803ff80/07fe00ffcff803ff80/07ff00ff8ff803ff00/07ff00ff8ffc03ff00/03ff00ff87fc03ff00/03ff01ff87fc07ff00/03ff81ff07fc07fe00/03ff81ff07fe07fe00/01ff81ff03fe07fe00/01ff83ff03fe0ffe00/01ff83fe03fe0ffc00/00ffc3fe03ff0ffc00/00ffc3fe01ff0ffc00/00ffc7fe01ff1ffc00/00ffc7fc01ff1ff800/007fe7fc01ff9ff800/007fe7fc00ff9ff800/007fe7fc00ff9ff800/007feff800ff9ff000/003feff8007fbff000/003feff8007fbff000/003ffff8007ffff000/003ffff0007fffe000/001ffff0003fffe000/001ffff0003fffe000/001ffff0003fffe000/001fffe0003fffc000/000fffe0001fffc000/000fffe0001fffc000/000fffc0001fff8000/000fffc0001fff8000/0007ffc0000fff8000/0007ffc0000fff8000"),
    ('X', 48, 0, 26, 48, 51, "7ff800001ffe/3ffc00003ffc/1ffe00003ff8/1ffe00007ff8/0fff0000fff0/07ff0000ffe0/07ff8001ffe0/03ffc001ffc0/03ffc003ff80/01ffe007ff80/00ffe007ff00/00fff00fff00/007ff80ffe00/003ff81ffc00/003ffc1ffc00/001ffc3ff800/000ffe7ff000/000fff7ff000/0007ffffe000/0003ffffe000/0003ffffc000/0001ffff8000/0001ffff8000/0000ffff0000/00007ffe0000/00007ffe0000/0000fffe0000/0001ffff0000/0001ffff8000/0003ffff8000/0007ffffc000/0007ffffe000/000ffefff000/001ffe7ff000/001ffc7ff800/003ff83ffc00/007ff83ffc00/007ff01ffe00/00fff00fff00/01ffe00fff00/01ffc007ff80/03ffc003ffc0/07ff8003ffc0/07ff0001ffe0/0fff0001fff0/0ffe0000fff0/1ffe00007ff8/3ffc00007ffc/3ff800003ffc/7ff800001ffe/fff000001fff"),
    ('Y', 45, 0, 26, 45, 51, "fff000007ff8/7ff80000fff0/7ff80000fff0/3ffc0001ffe0/3ffc0001ffe0/1ffe0003ffc0/1ffe0003ff80/0fff0007ff80/07ff0007ff00/07ff800fff00/03ff800ffe00/03ffc01ffe00/01ffc01ffc00/01ffe03ffc00/00ffe03ff800/00fff07ff800/007ff07ff000/007ff8ffe000/003ff8ffe000/003ffdffc000/001ffdffc000/000fffff8000/000fffff8000/0007ffff0000/0007ffff0000/0003fffe0000/0003fffe0000/0001fffc0000/0001fff80000/0000fff80000/0000fff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000/00007ff00000"),
    ('Z', 42, 1, 26, 39, 51, "7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/3ffffffff8/0000007ff0/000000fff0/000001ffe0/000001ffc0/000003ffc0/000007ff80/000007ff00/00000fff00/00001ffe00/00003ffc00/00003ffc00/00007ff800/0000fff000/0000ffe000/0001ffe000/0003ffc000/0003ff8000/0007ff8000/000fff0000/000ffe0000/001ffe0000/003ffc0000/007ff80000/007ff80000/00fff00000/01ffe00000/01ffc00000/03ffc00000/07ff800000/07ff000000/0fff000000/1ffe000000/1ffc000000/3ffffffffe/7ffffffffe/7ffffffffe/7ffffffffe/7ffffffffe/7ffffffffe/7ffffffffe/7ffffffffe/7ffffffffe"),
    ('0', 41, 2, 25, 37, 53, "0003fe0000/001fffc000/007ffff000/00fffff800/03fffffc00/03fffffe00/07ffffff00/0fffffff80/0fffffff80/1fff07ffc0/1ffc01ffc0/3ffc01ffc0/3ff800ffe0/3ff800ffe0/3ff800ffe0/7ff0007ff0/7ff0007ff0/7ff0007ff0/7ff0007ff0/7ff0007ff0/7ff0007ff0/7ff0003ff0/7ff0003ff0/7ff0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7fe0003ff8/7ff0003ff0/7ff0003ff0/7ff0007ff0/7ff0007ff0/7ff0007ff0/7ff0007ff0/7ff0007ff0/7ff0007ff0/3ff0007ff0/3ff800ffe0/3ff800ffe0/1ff800ffe0/1ffc01ffc0/1ffe03ffc0/0fff8fffc0/0fffffff80/07ffffff80/03ffffff00/03fffffe00/01fffffc00/00fffff800/003fffe000/000fff8000/0000700000"),
    ('1', 41, 4, 26, 26, 51, "0000ffc/0001ffc/0003ffc/000fffc/001fffc/003fffc/007fffc/01ffffc/03ffffc/07ffffc/0fffffc/3fffffc/7ffdffc/fff9ffc/7ff1ffc/3fe1ffc/1fc1ffc/0f81ffc/0e01ffc/0401ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc/0001ffc"),
    ('2', 41, 2, 25, 37, 52, "0007ff0000/003fffe000/01fffff800/07fffffc00/0ffffffe00/1fffffff00/7fffffff80/7fffffffc0/3fffffffc0/1ffc03ffe0/0ff001ffe0/0fc000ffe0/078000ffe0/030000ffe0/000000ffe0/000000ffe0/000000ffe0/000000ffe0/000000ffe0/000001ffe0/000001ffc0/000003ffc0/000003ff80/000007ff80/00000fff00/00001fff00/00003ffe00/00007ffc00/00007ff800/0000fff000/0001ffe000/0003ffc000/0007ff8000/000fff0000/001ffe0000/003ffc0000/007ff80000/00fff00000/01ffe00000/03ffc00000/07ff800000/0fff000000/1ffe000000/3ffffffff8/7ffffffff8/7ffffffff8/7ffffffff8/7ffffffff8/7ffffffff8/7ffffffff8/7ffffffff8/7ffffffff8"),
    ('3', 41, 2, 25, 37, 53, "001ffe0000/00ffffe000/07fffff800/1ffffffe00/7fffffff00/7fffffff80/3fffffff80/3fffffffc0/1fffffffc0/0ff007ffe0/078001ffe0/060001ffe0/000000ffe0/000000ffe0/000000ffe0/000000ffc0/000000ffc0/000001ffc0/000001ff80/000007ff00/00003fff00/007ffffc00/007ffff800/007fffe000/007fff0000/007fffe000/007ffffc00/007fffff00/007fffff80/007fffffc0/00000fffe0/000003ffe0/000000fff0/000000fff0/0000007ff0/0000007ff0/0000007ff0/0000007ff0/0000007ff0/000000fff0/000000fff0/600001fff0/7c0007ffe0/7fe03fffe0/7fffffffc0/7fffffffc0/7fffffff80/7fffffff00/7ffffffe00/7ffffff800/1fffffe000/03ffff8000/0003800000"),
    ('4', 41, 1, 26, 39, 51, "000003ff80/000003ff80/000007ff80/00000fff80/00000fff80/00001fff80/00003fff80/00003fff80/00007fff80/0000ffff80/0000ffff80/0001ffff80/0003ffff80/0007ffff80/0007fbff80/000ffbff80/001ff3ff80/001fe3ff80/003fe3ff80/007fc3ff80/007f83ff80/00ff83ff80/01ff03ff80/01fe03ff80/03fe03ff80/07fc03ff80/07fc03ff80/0ff803ff80/1ff003ff80/1ff003ff80/3fe003ff80/7fc003ff80/fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/fffffffffe/000003ff80/000003ff80/000003ff80/000003ff80/000003ff80/000003ff80/000003ff80/000003ff80/000003ff80/000003ff80"),
    ('5', 41, 3, 26, 35, 52, "1ffffffe0/1ffffffe0/1ffffffe0/1ffffffe0/1ffffffe0/1ffffffe0/1ffffffe0/1ffffffe0/1ffffffe0/1ff800000/1ff800000/1ff800000/3ff800000/3ff800000/3ff800000/3ff000000/3ff000000/3ff000000/3ff7fe000/3fffffc00/3ffffff00/3ffffffc0/3ffffffe0/3fffffff0/3fffffff0/3fffffff8/1fffffffc/07001fffc/000007ffc/000003ffe/000001ffe/000001ffe/000000ffe/000000ffe/000000ffe/000000ffe/000000ffe/000001ffe/000001ffc/000001ffc/e00003ffc/fc000fff8/ffc07fff8/ffffffff0/ffffffff0/fffffffe0/fffffffc0/fffffff80/7fffffe00/3fffffc00/07fffe000/000780000"),
    ('6', 41, 2, 25, 37, 53, "00000fff80/0000ffff80/0007ffff80/000fffff80/003fffff80/007fffff80/00ffffff80/01ffffff80/03ffffff80/07fff00000/07ffc00000/0fff000000/0ffe000000/1ffc000000/1ff8000000/1ff8000000/3ff0000000/3ff0000000/3ff00f8000/7fe0fff000/7fe1fffc00/7fe7ffff00/7fefffff80/7fefffffc0/7fffffffc0/7fffffffe0/7fffffffe0/7fff83fff0/7ffe00fff0/fff8007ff0/fff8007ff8/7ff0003ff8/7ff0003ff8/7fe0003ff8/7fe0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/7ff0003ff8/3ff8007ff0/3ff8007ff0/3ffc00fff0/1ffe01fff0/1fff87ffe0/0fffffffe0/07ffffffc0/07ffffff80/03ffffff00/01fffffe00/007ffffc00/001ffff000/0007ffc000/0000380000"),
    ('7', 41, 1, 26, 38, 51, "7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/7ffffffffc/7ffffffff8/7ffffffff8/0000003ff8/0000007ff0/0000007ff0/000000ffe0/000000ffe0/000000ffc0/000001ffc0/000001ffc0/000003ff80/000003ff80/000007ff00/000007ff00/00000ffe00/00000ffe00/00001ffc00/00001ffc00/00001ffc00/00003ff800/00003ff800/00007ff000/00007ff000/0000ffe000/0000ffe000/0001ffe000/0001ffc000/0003ffc000/0003ff8000/0003ff8000/0007ff0000/0007ff0000/000ffe0000/000ffe0000/001ffe0000/001ffc0000/003ffc0000/003ff80000/007ff80000/007ff00000/007ff00000/00fff00000/00ffe00000/01ffe00000"),
    ('8', 41, 2, 25, 37, 53, "0007ff0000/003fffe000/00fffff800/03fffffe00/07ffffff00/0fffffff80/0fffffff80/1fffffffc0/1fff07ffc0/3ffc01ffe0/3ff800ffe0/3ff800ffe0/3ff0007fe0/3ff0007fe0/3ff8007fe0/3ff800ffe0/1ff800ffc0/1ffc01ffc0/1ffe03ffc0/0fff8fff80/07ffffff00/03fffffe00/01fffffc00/00fffff000/007fffe000/003fffe000/00fffff800/01fffffc00/07fffffe00/0fffffff00/1fff8fff80/1ffe07ffc0/3ffc01ffe0/7ff800fff0/7ff0007ff0/7fe0003ff0/7fe0003ff0/7fe0003ff8/ffe0003ff8/ffe0003ff8/7fe0003ff8/7ff0003ff0/7ff0007ff0/7ffc01fff0/3fffffffe0/3fffffffe0/1fffffffc0/0fffffff80/07ffffff00/03fffffe00/00fffff800/003fffc000/0000700000"),
    ('9', 41, 2, 25, 37, 53, "0007fe0000/003fffc000/00fffff000/03fffff800/07fffffc00/0ffffffe00/1fffffff00/1fffffff80/3fffffff80/3ffe07ffc0/7ff801ffc0/7ff000ffe0/7ff000ffe0/7fe0007ff0/ffe0007ff0/ffe0007ff0/ffe0003ff0/ffe0003ff0/ffe0003ff0/ffe0003ff8/ffe0007ff8/7ff0007ff8/7ff000fff8/7ff801fff8/7ffc03fff8/3ffffffff8/3ffffffff8/1ffffffff0/1ffffffff0/0fffffbff0/07ffff3ff0/03fffe3ff0/00fffc3ff0/003fe03ff0/0000007fe0/0000007fe0/0000007fe0/000000ffc0/000000ffc0/000001ffc0/000003ff80/00000fff80/00003fff00/0c03fffe00/0ffffffe00/0ffffffc00/0ffffff800/0ffffff000/0fffffc000/0fffff8000/0ffffe0000/0ffff00000/03f8000000"),
    ('.', 21, 4, 65, 13, 13, "0600/3fc0/7fe0/7ff0/fff0/fff0/fff0/fff0/fff0/7ff0/7fe0/3fc0/0600"),
    (',', 21, 2, 68, 15, 18, "0ffc/1ffc/1ffc/1ff8/1ff8/1ff8/1ff0/3ff0/3ff0/3fe0/3fe0/3fe0/7fc0/7fc0/7f80/7f80/7f80/ff00"),
    ('!', 21, 4, 26, 13, 52, "fff0/fff0/fff0/fff0/fff0/fff0/7ff0/7ff0/7ff0/7ff0/7ff0/7ff0/7ff0/7ff0/7ff0/7ff0/7ff0/7ff0/7ff0/7fe0/7fe0/7fe0/7fe0/7fe0/7fe0/3fe0/3fe0/3fe0/3fe0/3fe0/3fe0/3fe0/3fe0/3fe0/0000/0000/0000/0000/0000/0600/3fc0/7fe0/7ff0/fff0/fff0/fff0/fff0/fff0/7ff0/7fe0/3fc0/0600"),
    ('?', 34, 0, 25, 33, 53, "001ffc000/01ffff800/0fffffe00/3ffffff00/fffffffc0/7ffffffc0/7ffffffe0/3fffffff0/3fffffff0/1fe00fff0/1f0007ff0/0c0003ff8/000003ff8/000003ff8/000003ff8/000003ff0/000007ff0/000007ff0/00000ffe0/00003ffe0/00007ffc0/0000fff80/0003fff00/0007ffe00/000fff800/000fff000/001ffe000/003ffc000/003ff8000/003ff0000/003fe0000/003fe0000/003fe0000/003fe0000/003fe0000/000000000/000000000/000000000/000000000/000000000/000300000/001fe0000/003ff0000/007ff0000/007ff8000/007ff8000/007ff8000/007ff8000/007ff8000/007ff0000/003ff0000/001fe0000/000300000"),
    ('\'', 19, 4, 26, 11, 19, "7fc/7fc/7fc/7fc/7fc/7fc/7fc/7fc/7fc/7fc/7fc/7fc/3fc/3fc/3f8/3f8/3f8/3f8/3f8"),
    ('’', 16, 0, 26, 15, 18, "0ffe/0ffe/0ffc/0ffc/0ffc/1ff8/1ff8/1ff8/1ff0/1ff0/3ff0/3fe0/3fe0/3fe0/3fc0/7fc0/7f80/7f80"),
    ('-', 23, 2, 53, 20, 9, "ffffe/ffffe/ffffe/ffffe/ffffe/ffffe/ffffe/ffffe/ffffe"),
    (':', 21, 4, 37, 13, 41, "0600/3fc0/7fe0/7ff0/fff0/fff0/fff0/fff0/fff0/7ff0/7fe0/3fc0/0600/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0600/3fc0/7fe0/7ff0/fff0/fff0/fff0/fff0/fff0/7ff0/7fe0/3fc0/0600"),
    (';', 21, 2, 37, 15, 50, "0180/0ff0/1ff8/1ffc/3ffc/3ffc/3ffc/3ffc/3ffc/1ffc/1ff8/0ff0/0180/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0000/0ffc/1ffc/1ffc/1ff8/1ff8/1ff8/1ff0/3ff0/3ff0/3fe0/3fe0/3fe0/7fc0/7fc0/7f80/7f80/7f80/ff00"),
    ('(', 24, 2, 26, 21, 63, "001ff0/003fe0/003fe0/007fc0/00ff80/00ff80/01ff00/03ff00/03fe00/07fe00/07fc00/07fc00/0ffc00/0ff800/1ff800/1ff800/1ff000/1ff000/3ff000/3ff000/3fe000/3fe000/3fe000/7fe000/7fe000/7fe000/7fe000/7fc000/7fc000/7fc000/7fc000/7fc000/7fc000/7fc000/7fc000/7fc000/7fe000/7fe000/7fe000/7fe000/7fe000/3fe000/3fe000/3ff000/3ff000/1ff000/1ff000/1ff800/1ff800/0ff800/0ffc00/0ffc00/07fc00/07fe00/03fe00/03ff00/01ff00/01ff80/00ff80/007fc0/007fe0/003fe0/001ff0"),
    (')', 24, 2, 26, 20, 63, "ff800/7fc00/3fe00/3ff00/1ff00/0ff80/0ff80/07fc0/07fc0/07fe0/03fe0/03ff0/01ff0/01ff8/01ff8/00ff8/00ffc/00ffc/007fc/007fc/007fc/007fe/007fe/007fe/003fe/003fe/003fe/003fe/003fe/003ff/003ff/003ff/003ff/003ff/003fe/003fe/003fe/003fe/003fe/003fe/007fe/007fe/007fe/007fc/007fc/00ffc/00ffc/00ff8/01ff8/01ff8/01ff0/03ff0/03ff0/03fe0/07fe0/07fc0/0ffc0/0ff80/1ff00/1ff00/3fe00/7fc00/7f800"),
    ('/', 30, 0, 26, 30, 51, "00001ff8/00001ff8/00001ff8/00003ff0/00003ff0/00003fe0/00007fe0/00007fe0/0000ffc0/0000ffc0/0000ff80/0001ff80/0001ff80/0001ff00/0003ff00/0003ff00/0007fe00/0007fe00/0007fc00/000ffc00/000ffc00/000ff800/001ff800/001ff800/003ff000/003ff000/003fe000/007fe000/007fe000/007fc000/00ffc000/00ffc000/01ff8000/01ff8000/01ff0000/03ff0000/03ff0000/03fe0000/07fe0000/07fe0000/0ffc0000/0ffc0000/0ff80000/1ff80000/1ff80000/3ff00000/3ff00000/3ff00000/7fe00000/7fe00000/7fc00000"),
    ('%', 65, 2, 25, 61, 53, "00ff000000000000/03ffe00000ff8000/07fff00001ff0000/0ffff80001fe0000/1ffffc0003fe0000/3ffffc0003fc0000/3ffffe0007fc0000/7fe3fe0007f80000/7fc3ff000ff80000/7fc1ff000ff00000/7fc1ff001ff00000/ff81ff003fe00000/ff80ff803fc00000/ff80ff807fc00000/ff80ff807f800000/ff80ff80ff800000/ff80ff80ff000000/ff80ff81ff000000/ff80ff81fe000000/ff80ff83fe000000/7f81ff07fc0ff000/7fc1ff07f83ffe00/7fc1ff0ff87fff00/7fc3ff0ff0ffff80/3fe3fe1ff1ffffc0/3ffffe1fe3ffffc0/1ffffc3fe3ffffe0/1ffffc3fc7fe3fe0/0ffff87fc7fc3ff0/07fff0ff87fc1ff0/03ffe0ff07fc1ff0/00ff01ff07f81ff0/000001fe0ff80ff0/000003fe0ff80ff8/000003fc0ff80ff8/000007fc0ff80ff8/00000ff80ff80ff8/00000ff00ff80ff8/00001ff00ff80ff8/00001fe00ff80ff8/00003fe00ff81ff0/00003fc007fc1ff0/00007fc007fc1ff0/00007f8007fc1ff0/0000ff8007fe3fe0/0001ff0003ffffe0/0001fe0003ffffe0/0003fe0001ffffc0/0003fc0000ffffc0/0007fc0000ffff80/0007f800003fff00/000ff800001ffc00/000000000001c000"),
];

fn glyph(ch: char) -> Option<&'static (char, i32, i32, i32, usize, usize, &'static str)> {
    GLYPHS.iter().find(|g| g.0 == ch)
}
fn text_width(text: &str, scale: f64) -> f64 {
    text.chars().map(|c| if c == ' ' { 26.0 } else {
        glyph(c).map(|g| g.1 as f64).unwrap_or(30.0) }).sum::<f64>() * scale
}
fn draw_text(fb: &mut FB, text: &str, x0: f64, y_top: f64, scale: f64, col: Col) {
    let mut cx = x0;
    for ch in text.chars() {
        if ch == ' ' { cx += 26.0 * scale; continue; }
        if let Some(g) = glyph(ch) {
            let rows: Vec<&str> = g.6.split('/').collect();
            for (ry, row) in rows.iter().enumerate() {
                for (hi, hc) in row.chars().enumerate() {
                    let nib = hc.to_digit(16).unwrap_or(0);
                    for b in 0..4 {
                        if nib & (8 >> b) != 0 {
                            let gx = hi * 4 + b;
                            if gx >= g.4 { continue; }
                            let px = cx + (g.2 as f64 + gx as f64) * scale;
                            let py = y_top + (g.3 as f64 + ry as f64) * scale;
                            let sz = scale.ceil() as i32;
                            for dy in 0..sz { for dx in 0..sz {
                                fb.set(px as i32 + dx, py as i32 + dy, col);
                            } }
                        }
                    }
                }
            }
            cx += g.1 as f64 * scale;
        } else { cx += 30.0 * scale; }
    }
}
/// Word-timed captions: groups of <=3 words (break after , or .), current word highlighted.
fn draw_caption(fb: &mut FB, t: f64) {
    let tm = match timing() { Some(tm) if !tm.words.is_empty() => tm, _ => return };
    // build groups
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut cur: Vec<usize> = Vec::new();
    for (i, w) in tm.words.iter().enumerate() {
        if !cur.is_empty() && (cur.len() >= 3 || tm.words[cur[0]].2 != w.2) {
            groups.push(std::mem::take(&mut cur));
        }
        cur.push(i);
        if w.3.ends_with(',') || w.3.ends_with('.') {
            groups.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() { groups.push(cur); }
    // active group: last group whose first word has started (hold 0.45s after last word)
    let mut active: Option<&Vec<usize>> = None;
    for g in &groups {
        if t >= tm.words[g[0]].0 - 0.05 { active = Some(g); }
    }
    let g = match active { Some(g) => g, None => return };
    let last_end = tm.words[*g.last().unwrap()].1;
    let is_last = g.last() == Some(&(tm.words.len() - 1));
    if t > last_end + if is_last { 0.9 } else { 0.65 } { return; }
    let cur_word = g.iter().copied().filter(|i| t >= tm.words[*i].0 - 0.03).last();
    let ss = SS as f64;
    let words: Vec<&str> = g.iter().map(|i| tm.words[*i].3.as_str()).collect();
    let full = words.join(" ");
    let mut scale = 1.22 * ss; // ~88px cap height at final size
    let max_w = 940.0 * ss;
    let w_full = text_width(&full, scale);
    if w_full > max_w { scale *= max_w / w_full; }
    let w_full = text_width(&full, scale);
    let x0 = ((W * SS) as f64 - w_full) / 2.0;
    let y_top = 1455.0 * ss;
    // translucent dark pill behind caption
    let (px0, py0) = ((x0 - 34.0 * ss) as i32, (y_top + 8.0 * ss) as i32);
    let (px1, py1) = ((x0 + w_full + 34.0 * ss) as i32, (y_top + 104.0 * ss) as i32);
    for y in py0..=py1 { for x in px0..=px1 {
        let corner = ((x - px0) as f64 / (26.0 * ss)).powi(2) + ((y - py0) as f64 / (26.0 * ss)).powi(2);
        let corner2 = ((x - px1) as f64 / (26.0 * ss)).powi(2) + ((y - py1) as f64 / (26.0 * ss)).powi(2);
        if !((x < px0 + (26.0 * ss) as i32 && y < py0 + (26.0 * ss) as i32 && corner > 1.0)
          || (x > px1 - (26.0 * ss) as i32 && y > py1 - (26.0 * ss) as i32 && corner2 > 1.0)) {
            fb.blend(x, y, [38, 26, 20], 0.55);
        }
    } }
    // outline passes then fill, word by word for highlight
    let mut cx = x0;
    for (k, wi) in g.iter().enumerate() {
        let word = tm.words[*wi].3.as_str();
        for (ox, oy) in [(-3.0,0.0),(3.0,0.0),(0.0,-3.0),(0.0,3.0),(-2.0,-2.0),(2.0,2.0)] {
            draw_text(fb, word, cx + ox * ss, y_top + oy * ss, scale, [43, 30, 22]);
        }
        let col: Col = if Some(*wi) == cur_word { [255, 209, 84] } else { [255, 252, 244] };
        draw_text(fb, word, cx, y_top, scale, col);
        cx += text_width(word, scale);
        if k + 1 < g.len() { cx += 26.0 * scale; }
    }
}

fn render_frame(idx: usize) -> Vec<u8> {
    let t = idx as f64 / FPS;
    let mut scene = build_scene(t);
    let mut fb = FB::new(W * SS, H * SS, [246, 232, 204]);
    for i in 0..24 {
        let c = [(246 - i / 2) as u8, (232 - i) as u8, (204 - i) as u8];
        let (y0, y1) = (H * SS * i / 24, H * SS * (i + 1) / 24);
        for y in y0..y1.min(H * SS) {
            for x in 0..W * SS { fb.px[y * W * SS + x] = c; }
        }
    }
    // Stable sort: layer, then depth; equal keys keep creation order every
    // frame. Visibility itself is decided per-pixel by the z-buffer, so
    // near-equal-depth objects can no longer flip paint order and flicker.
    scene.items.sort_by(|a, b| a.layer().cmp(&b.layer())
        .then(b.depth().partial_cmp(&a.depth()).unwrap()));
    for item in &scene.items {
        match item {
            Item::Tri { pts, col, .. } => fb.fill_poly_z(pts, *col),
            Item::Edge { p0, p1, w, .. } => fb.line_z(*p0, *p1, *w, INK),
            Item::Char { depth, .. } => {
                fb.zgate = Some(depth - 0.025);
                draw_presenter(&mut fb, scene.t, scene.feet, scene.char_h);
                fb.zgate = None;
            }
        }
    }
    // glow (additive radial falloff, bounding boxes only) + vignette
    let (sp, _) = scene.cam.project(scene.shield_c);
    let lamp_px: Vec<(f64, f64)> = scene.lamp_pts.iter().map(|l| scene.cam.project(*l).0).collect();
    let sr = 360.0 * SS as f64 * scene.pulse;
    let mut glow_add = |fb: &mut FB, cx: f64, cy: f64, rx: f64, ry: f64, col: [f64; 3], gain: f64| {
        let (x0, x1) = (((cx - rx).floor() as i32).max(0), ((cx + rx).ceil() as i32).min(W as i32 * SS as i32 - 1));
        let (y0, y1) = (((cy - ry).floor() as i32).max(0), ((cy + ry).ceil() as i32).min(H as i32 * SS as i32 - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d2 = ((x as f64 - cx) / rx).powi(2) + ((y as f64 - cy) / ry).powi(2);
                if d2 < 1.0 {
                    let a = (1.0 - d2).powi(2) * gain;
                    let i = y as usize * W * SS + x as usize;
                    for k in 0..3 {
                        fb.px[i][k] = (fb.px[i][k] as f64 + col[k] * a).min(255.0) as u8;
                    }
                }
            }
        }
    };
    glow_add(&mut fb, sp.0, sp.1, sr, sr, [62.0, 34.0, 6.0], 0.85);
    for (lx, ly) in &lamp_px {
        glow_add(&mut fb, *lx, ly + 60.0 * SS as f64, 210.0 * SS as f64, 200.0 * SS as f64,
                 [46.0, 32.0, 8.0], 0.75);
    }
    // soft daylight wash from the window side + slanted light rays + dust motes
    glow_add(&mut fb, (W * SS) as f64 * 0.72, (H * SS) as f64 * 0.3,
             620.0 * SS as f64, 760.0 * SS as f64, [38.0, 34.0, 18.0], 0.8);
    let ray = |fb: &mut FB, x_top: f64, wdt: f64, a: f64| {
        let hgt = (H * SS) as f64;
        let pts = [(x_top, 0.0), (x_top + wdt, 0.0),
                   (x_top + wdt - hgt * 0.34, hgt), (x_top - hgt * 0.34, hgt)];
        let miny = 0i32;
        let maxy = (H * SS) as i32 - 1;
        for y in miny..=maxy {
            let yc = y as f64 + 0.5;
            let mut xs = Vec::new();
            for i in 0..4 {
                let (x0, y0) = pts[i];
                let (x1, y1) = pts[(i + 1) % 4];
                if (y0 <= yc && y1 > yc) || (y1 <= yc && y0 > yc) {
                    xs.push(x0 + (yc - y0) / (y1 - y0) * (x1 - x0));
                }
            }
            if xs.len() == 2 {
                let (xa, xb) = ((xs[0].min(xs[1]).ceil() as i32).max(0),
                                (xs[0].max(xs[1]).floor() as i32).min(W as i32 * SS as i32 - 1));
                for x in xa..=xb {
                    fb.blend(x, y, [255, 244, 205], a);
                }
            }
        }
    };
    ray(&mut fb, (W * SS) as f64 * 0.58, 150.0 * SS as f64, 0.055);
    ray(&mut fb, (W * SS) as f64 * 0.8, 90.0 * SS as f64, 0.045);
    // drifting dust motes in the light
    for i in 0..70 {
        let seed = (i * 2654435761usize) % 10007;
        let fx = (seed % 1000) as f64 / 1000.0;
        let fy = ((seed / 7) % 1000) as f64 / 1000.0;
        let mx = ((fx * 0.75 + 0.3) * (W * SS) as f64
            + 26.0 * SS as f64 * (scene.t * 0.4 + i as f64).sin()) as i32;
        let my = ((fy * 0.8 + 0.05) * (H * SS) as f64
            + 18.0 * SS as f64 * (scene.t * 0.3 + i as f64 * 1.7).cos()) as i32;
        let r = (2 + (seed % 3)) as i32 * SS as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    fb.blend(mx + dx, my + dy, [255, 250, 225], 0.16);
                }
            }
        }
    }
    // gentle paper grain (deterministic)
    for y in 0..H * SS {
        let row = y * W * SS;
        for x in 0..W * SS {
            let n = ((x * 374761393 + y * 668265263) >> 13) % 9;
            let d = n as i32 - 4;
            if d != 0 {
                let i = row + x;
                for k in 0..3 {
                    fb.px[i][k] = (fb.px[i][k] as i32 + d).clamp(0, 255) as u8;
                }
            }
        }
    }
    let col_f: Vec<f64> = (0..W * SS).map(|x| ((x as f64 / (W * SS) as f64 - 0.5) * 1.5).powi(2)).collect();
    for y in 0..H * SS {
        let vy = ((y as f64 / (H * SS) as f64 - 0.5) * 1.25).powi(2);
        let row = y * W * SS;
        for x in 0..W * SS {
            let vig = (1.0 - (col_f[x] + vy) * 0.2).clamp(0.68, 1.0);
            if vig < 0.999 {
                let i = row + x;
                for k in 0..3 { fb.px[i][k] = (fb.px[i][k] as f64 * vig) as u8; }
            }
        }
    }
    draw_caption(&mut fb, scene.t);
    // downscale SSxSS box -> PPM bytes
    let mut out = format!("P6\n{} {}\n255\n", W, H).into_bytes();
    out.reserve(W * H * 3);
    for y in 0..H {
        for x in 0..W {
            let mut acc = [0u32; 3];
            for dy in 0..SS {
                for dx in 0..SS {
                    let c = fb.px[(y * SS + dy) * W * SS + x * SS + dx];
                    for k in 0..3 { acc[k] += c[k] as u32; }
                }
            }
            for k in 0..3 { out.push((acc[k] / (SS * SS) as u32) as u8); }
        }
    }
    out
}

fn main() {
    let out_dir: PathBuf = std::env::args().nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("frames_rust"));
    fs::create_dir_all(&out_dir).unwrap();
    let arg2 = std::env::args().nth(2);
    let only: Option<usize> = arg2.as_deref().and_then(|a| a.parse().ok());
    // timings file: arg3 with single-frame mode, or arg2 (non-numeric) for full render
    let timings_path = if only.is_some() { std::env::args().nth(3) }
                       else { arg2.filter(|a| a.ends_with(".txt")) };
    if let Some(tp) = &timings_path { load_timing(tp); }
    if let Some(i) = only {
        let bytes = render_frame(i);
        fs::write(out_dir.join(format!("f{:04}.ppm", i)), bytes).unwrap();
        println!("rendered single frame {}", i);
        return;
    }
    let nframes = (FPS * dur()).ceil() as usize;
    let threads = 4usize;
    let start = std::time::Instant::now();
    std::thread::scope(|s| {
        for th in 0..threads {
            let out_dir = &out_dir;
            s.spawn(move || {
                let mut i = th;
                while i < nframes {
                    let bytes = render_frame(i);
                    fs::write(out_dir.join(format!("f{:04}.ppm", i)), bytes).unwrap();
                    i += threads;
                }
            });
        }
    });
    println!("rendered {} frames in {:.2}s", nframes, start.elapsed().as_secs_f64());
}
