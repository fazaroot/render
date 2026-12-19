//! TEST25D v3 Presenter (Rust, polished room) - 2.5D proof-of-look for Faza Clips.
//! Flat 2D hooded stickman cutout inside a real 3D control-room set.
//! Zero dependencies: own software rasterizer, PPM frames -> ffmpeg MP4.
//! Public-repo safe: no tokens/secrets.
use std::fs;
use std::path::PathBuf;

const W: usize = 1080;
const H: usize = 1920;
const SS: usize = 2; // supersample for antialiasing
const FPS: f64 = 30.0;
const DUR: f64 = 7.0;
const INK: [u8; 3] = [12, 14, 24];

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

// ---------- framebuffer ----------
struct FB { w: usize, h: usize, px: Vec<Col> }
impl FB {
    fn new(w: usize, h: usize, c: Col) -> Self { FB { w, h, px: vec![c; w * h] } }
    fn set(&mut self, x: i32, y: i32, c: Col) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
    fn blend(&mut self, x: i32, y: i32, c: Col, a: f64) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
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
                            for x in xa..=xb { self.px[row + x as usize] = c; }
                        }
                    }
                }
            }
        }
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
                for x in xa..=xb { self.px[row + x as usize] = c; }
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
    Tri { depth: f64, pts: Vec<(f64, f64)>, col: Col },
    Edge { depth: f64, p0: (f64, f64), p1: (f64, f64), w: f64 },
    Char { depth: f64 },
}
impl Item {
    fn depth(&self) -> f64 {
        match self { Item::Tri { depth, .. } | Item::Edge { depth, .. } | Item::Char { depth } => *depth }
    }
}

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
    let dist = 8.9 - 2.9 * snap - 0.6 * smooth(1.9, DUR, t);
    let ang = (-15.0 + 5.0 * snap + 20.0 * smooth(1.9, DUR, t)).to_radians();
    let pos = [dist * ang.sin(), 3.35 - 0.45 * snap, dist * ang.cos()];
    let fwd = norm(sub([0.1, 2.4, 0.0], pos));
    let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
    let up = cross(right, fwd);
    let cam = Cam { pos, right, up, fwd };
    let light = norm([-0.45, 0.8, 0.65]);
    let shield_home: V3 = [1.75, 2.35, -0.2];
    let mut items: Vec<Item> = Vec::new();

    let mut add_mesh = |items: &mut Vec<Item>, verts: &[V3], faces: &[[usize; 3]],
                        edges: &[(usize, usize)], col: Col, emissive: f64, edge_w: f64| {
        let proj: Vec<((f64, f64), f64)> = verts.iter().map(|v| cam.project(*v)).collect();
        for f in faces {
            let n = norm(cross(sub(verts[f[1]], verts[f[0]]), sub(verts[f[2]], verts[f[0]])));
            let mut shade = 0.5 + 0.62 * dot(n, light).clamp(0.0, 1.0);
            shade = shade * (1.0 - emissive) + emissive * 1.08;
            let depth = (proj[f[0]].1 + proj[f[1]].1 + proj[f[2]].1) / 3.0;
            // warm key tint + depth fog + red shield spill
            let warm = [1.06, 0.99, 0.9];
            let fog = ((depth - 7.0) / 14.0).clamp(0.0, 0.38);
            let cen = mul(add(add(verts[f[0]], verts[f[1]]), verts[f[2]]), 1.0 / 3.0);
            let sd = dot(sub(cen, shield_home), sub(cen, shield_home)).sqrt();
            let red = (1.0 - sd / 4.2).clamp(0.0, 1.0).powi(2) * 0.55;
            let bg = [13.0, 19.0, 40.0];
            let c = [0, 1, 2].map(|k| {
                let mut v = col[k] as f64 * shade * warm[k];
                v = v * (1.0 - fog) + bg[k] * fog;
                if k == 0 { v += 120.0 * red; } else if k == 1 { v += 18.0 * red; }
                v.min(255.0) as u8
            });
            items.push(Item::Tri { depth, pts: f.iter().map(|i| proj[*i].0).collect(), col: c });
        }
        for (a, b) in edges {
            items.push(Item::Edge { depth: (proj[*a].1 + proj[*b].1) / 2.0,
                                    p0: proj[*a].0, p1: proj[*b].0, w: edge_w * SS as f64 });
        }
    };
    macro_rules! add_box {
        ($c:expr, $s:expr, $col:expr, $em:expr, $ry:expr, $ew:expr) => {{
            let (v, f, e) = box_mesh($s[0], $s[1], $s[2]);
            let v: Vec<V3> = v.iter().map(|p| add(rot_y(*p, $ry), $c)).collect();
            add_mesh(&mut items, &v, &f, &e, $col, $em, $ew);
        }};
    }

    // ---- floor ----
    for gx in -7..7 {
        for gz in -6..8 {
            let corners = [[gx as f64, 0.0, gz as f64], [gx as f64 + 1.0, 0.0, gz as f64],
                           [gx as f64 + 1.0, 0.0, gz as f64 + 1.0], [gx as f64, 0.0, gz as f64 + 1.0]];
            let proj: Vec<_> = corners.iter().map(|c| cam.project(*c)).collect();
            let col = if (gx + gz) % 2 == 0 { [38, 54, 86] } else { [28, 42, 72] };
            items.push(Item::Tri { depth: 1000.0 - gz as f64,
                                   pts: proj.iter().map(|p| p.0).collect(), col });
        }
    }
    // center aisle carpet + glowing guide strips (flat quads, drawn over floor)
    for seg in 0..12 {
        let (z0, z1) = (-4.6 + seg as f64 * 0.82, -3.78 + seg as f64 * 0.82);
        let quad = |items: &mut Vec<Item>, x0: f64, x1: f64, y: f64, col: Col, depth: f64| {
            let corners = [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]];
            let proj: Vec<_> = corners.iter().map(|c| cam.project(*c)).collect();
            items.push(Item::Tri { depth, pts: proj.iter().map(|p| p.0).collect(), col });
        };
        quad(&mut items, -1.6, 1.8, 0.02, if seg % 2 == 0 { [52, 42, 98] } else { [46, 38, 88] }, 900.0 - seg as f64);
        quad(&mut items, -1.62, -1.5, 0.04, [45, 205, 235], 890.0 - seg as f64);
        quad(&mut items, 1.7, 1.82, 0.04, [45, 205, 235], 890.0 - seg as f64);
    }
    // floor cable runs
    add_box!([-3.4, 0.05, -1.2], [0.28, 0.09, 5.6], [14, 16, 26], 0.0, 0.12, 3.0);
    add_box!([3.6, 0.05, -0.8], [0.28, 0.09, 5.2], [14, 16, 26], 0.0, -0.1, 3.0);
    add_box!([-3.4, 0.11, -1.2], [0.1, 0.04, 5.6], [220, 160, 40], 0.35, 0.12, 2.0);

    // ---- room shell: tall walls + ceiling ----
    add_box!([0.0, 4.6, -5.4], [16.0, 9.2, 0.4], [34, 48, 80], 0.0, 0.0, 5.0);
    add_box!([-6.8, 4.6, -0.6], [0.4, 9.2, 11.0], [28, 40, 70], 0.0, 0.0, 5.0);
    add_box!([6.8, 4.6, -0.6], [0.4, 9.2, 11.0], [28, 40, 70], 0.0, 0.0, 5.0);
    add_box!([0.0, 9.0, -0.6], [16.0, 0.4, 11.5], [17, 25, 48], 0.0, 0.0, 5.0);
    // ceiling beams + light panels
    for bz in [-4.2, -2.2, -0.2, 1.8, 3.8] {
        add_box!([0.0, 8.55, bz], [13.6, 0.5, 0.45], [30, 40, 68], 0.0, 0.0, 5.0);
    }
    for px in [-3.6, 0.0, 3.6] {
        for pz in [-3.2, -0.2, 2.8] {
            add_box!([px, 8.72, pz], [2.5, 0.14, 1.3], [255, 236, 190], 0.95, 0.0, 4.0);
        }
    }
    // wall panel seams + horizontal trim (back wall)
    for sx in [-6.0, -4.5, -3.0, -1.5, 0.0, 1.5, 3.0, 4.5, 6.0] {
        add_box!([sx, 4.6, -5.16], [0.09, 9.0, 0.06], [16, 24, 46], 0.0, 0.0, 2.0);
    }
    for ty in [1.1, 6.9, 8.1] {
        add_box!([0.0, ty, -5.16], [13.4, 0.16, 0.06], [52, 70, 110], 0.15, 0.0, 2.0);
    }
    // side wall seams
    for sz in [-4.0, -2.0, 0.0, 2.0, 4.0] {
        add_box!([-6.56, 4.6, sz], [0.06, 9.0, 0.09], [14, 22, 42], 0.0, 0.0, 2.0);
        add_box!([6.56, 4.6, sz], [0.06, 9.0, 0.09], [14, 22, 42], 0.0, 0.0, 2.0);
    }
    // pipes along back + side walls with elbows and valve wheels (boxes)
    for (py, pc) in [(7.55, [86, 100, 130]), (7.25, [64, 140, 160])] {
        add_box!([0.0, py, -5.0], [13.2, 0.2, 0.2], pc, 0.05, 0.0, 4.0);
        add_box!([-6.45, py, -0.6], [0.2, 0.2, 9.4], pc, 0.05, 0.0, 4.0);
        add_box!([6.45, py, -0.6], [0.2, 0.2, 9.4], pc, 0.05, 0.0, 4.0);
    }
    for vx in [-5.2, 5.2] {
        add_box!([vx, 6.6, -5.0], [0.2, 1.5, 0.2], [86, 100, 130], 0.05, 0.0, 4.0);
        add_box!([vx, 6.15, -4.88], [0.55, 0.55, 0.12], [205, 60, 50], 0.25, 0.0, 5.0);
        add_box!([vx, 6.15, -4.8], [0.16, 0.16, 0.1], [240, 220, 200], 0.4, 0.0, 3.0);
    }
    // vents high on back wall
    for vx in [-4.6, 4.6] {
        add_box!([vx, 8.45, -5.12], [1.7, 0.75, 0.12], [18, 26, 48], 0.0, 0.0, 5.0);
        for s in 0..4 {
            add_box!([vx, 8.22 + s as f64 * 0.16, -5.04], [1.45, 0.07, 0.05], [70, 92, 130], 0.2, 0.0, 2.0);
        }
    }
    // warning stripe band along back wall base
    for i in 0..22 {
        let col = if i % 2 == 0 { [235, 180, 40] } else { [18, 20, 30] };
        add_box!([-6.3 + i as f64 * 0.6, 0.42, -5.14], [0.6, 0.5, 0.07], col, 0.12, 0.0, 2.0);
    }

    // ---- big back screen with abstract data ----
    add_box!([0.1, 5.15, -5.05], [5.6, 2.7, 0.3], [28, 40, 68], 0.0, 0.0, 8.0);
    add_box!([0.1, 5.15, -4.86], [5.25, 2.35, 0.07], [14, 62, 96], 0.6, 0.0, 4.0);
    // bar chart
    for k in 0..9 {
        let bh = 0.35 + 0.16 * ((k * 37) % 7) as f64 + 0.1 * (t * 2.0 + k as f64).sin().abs();
        let col = if k == 7 { [255, 90, 80] } else { [60, 210, 235] };
        add_box!([-2.05 + k as f64 * 0.42, 4.28 + bh / 2.0, -4.68], [0.32, bh, 0.06], col, 0.95, 0.0, 2.0);
    }
    // stepped graph line + dots
    for k in 0..12 {
        let gy = 5.55 + 0.3 * (k as f64 * 0.75 + t * 1.5).sin() + k as f64 * 0.045;
        add_box!([0.15 + k as f64 * 0.2, gy, -4.68], [0.24, 0.12, 0.06], [120, 255, 170], 1.0, 0.0, 2.0);
    }
    // data rows right side of screen
    for r in 0..4 {
        let bw = 1.1 - r as f64 * 0.18;
        add_box!([1.95 - bw / 2.0 + 0.55, 4.55 + r as f64 * 0.34, -4.68], [bw, 0.15, 0.06], [80, 200, 240], 0.9, 0.0, 2.0);
    }
    add_box!([0.1, 6.32, -4.8], [4.9, 0.14, 0.05], [255, 190, 80], 0.9, 0.0, 2.0);

    // ---- side windows into server room (racks behind glass) ----
    for wx in [-4.7, 4.9] {
        add_box!([wx, 4.1, -5.08], [2.3, 3.1, 0.22], [34, 46, 76], 0.0, 0.0, 8.0);
        add_box!([wx, 4.1, -4.94], [2.0, 2.8, 0.06], [20, 52, 84], 0.45, 0.0, 4.0);
        for r in 0..3 {
            let rx = wx - 0.62 + r as f64 * 0.62;
            add_box!([rx, 4.0, -4.9], [0.5, 2.45, 0.05], [16, 24, 44], 0.1, 0.0, 3.0);
            for s in 0..7 {
                let on = if ((t * 3.0) as i32 + r * 3 + s) % 4 != 0 { 1.0 } else { 0.2 };
                let col = if (r + s) % 5 == 0 { [255, 180, 70] } else { [70, 235, 150] };
                add_box!([rx - 0.13, 3.0 + s as f64 * 0.3, -4.86], [0.1, 0.07, 0.04], col, on, 0.0, 1.5);
                add_box!([rx + 0.1, 3.0 + s as f64 * 0.3, -4.86], [0.2, 0.05, 0.04], [50, 130, 190], 0.55, 0.0, 1.5);
            }
        }
        // glass reflection streak
        add_box!([wx - 0.45, 4.75, -4.84], [0.34, 1.7, 0.03], [170, 220, 245], 0.5, 0.0, 2.0);
    }
    // lower side monitors
    for (mx, my) in [(-4.7, 1.95), (4.9, 1.95)] {
        add_box!([mx, my, -4.95], [2.1, 1.15, 0.3], [30, 42, 70], 0.0, 0.0, 7.0);
        add_box!([mx, my, -4.77], [1.85, 0.92, 0.06], [16, 70, 105], 0.55, 0.0, 4.0);
        for k in 0..3 {
            let bw = 1.4 - k as f64 * 0.32;
            add_box!([mx - 0.8 + bw / 2.0, my + 0.28 - k as f64 * 0.27, -4.72], [bw, 0.12, 0.04], [50, 200, 235], 0.9, 0.0, 2.0);
        }
    }
    // wall clock
    add_box!([-6.15, 6.3, -5.1], [0.85, 0.85, 0.14], [238, 240, 244], 0.55, 0.0, 6.0);
    add_box!([-6.15, 6.48, -5.0], [0.09, 0.4, 0.05], [20, 22, 34], 0.0, 0.0, 2.0);
    add_box!([-5.98, 6.3, -5.0], [0.34, 0.09, 0.05], [20, 22, 34], 0.0, 0.0, 2.0);

    // ---- consoles (angled segments, buttons, small screens) ----
    macro_rules! console {
        ($cx:expr, $cz:expr, $ry:expr) => {{
            for seg in -1..=1 {
                let a = $ry + seg as f64 * 0.42;
                let off = rot_y([seg as f64 * 1.55, 0.0, 0.0], $ry);
                let c = [$cx + off[0], 0.52, $cz + off[2]];
                add_box!(c, [1.6, 1.05, 0.95], [40, 56, 88], 0.0, a, 7.0);
                let top = [c[0], 1.1, c[2]];
                add_box!(top, [1.5, 0.12, 0.85], [24, 96, 130], 0.5, a, 4.0);
                // glowing button grid on top
                for bx in 0..4 {
                    for bz in 0..2 {
                        let lo = rot_y([-0.52 + bx as f64 * 0.35, 0.0, -0.18 + bz as f64 * 0.36], a);
                        let on = if ((t * 2.5) as i32 + bx + bz * 3 + seg) % 4 != 0 { 0.95 } else { 0.3 };
                        let col = if (bx + bz) % 4 == 0 { [255, 120, 90] } else { [90, 230, 200] };
                        add_box!([c[0] + lo[0], 1.19, c[2] + lo[2]], [0.2, 0.05, 0.2], col, on, a, 2.0);
                    }
                }
                // small upright screen at back of desk
                let so = rot_y([0.0, 0.0, -0.42], a);
                add_box!([c[0] + so[0], 1.55, c[2] + so[2]], [1.05, 0.72, 0.09], [26, 38, 64], 0.0, a, 5.0);
                let fo = rot_y([0.0, 0.0, -0.36], a);
                add_box!([c[0] + fo[0], 1.55, c[2] + fo[2]], [0.88, 0.55, 0.04], [20, 110, 150], 0.75, a, 3.0);
            }
        }};
    }
    console!(-3.3, 0.4, 0.38);
    console!(3.6, 0.2, -0.38);

    // ---- office chairs ----
    macro_rules! chair {
        ($cx:expr, $cz:expr, $ry:expr, $col:expr) => {{
            let seat = [$cx, 0.78, $cz];
            add_box!(seat, [0.95, 0.16, 0.9], $col, 0.0, $ry, 6.0);
            let bo = rot_y([0.0, 0.0, -0.48], $ry);
            add_box!([$cx + bo[0], 1.45, $cz + bo[2]], [0.9, 1.25, 0.16], $col, 0.0, $ry, 6.0);
            add_box!([$cx, 0.4, $cz], [0.14, 0.65, 0.14], [70, 80, 104], 0.1, $ry, 4.0);
            for k in 0..4 {
                let a = $ry + k as f64 * std::f64::consts::FRAC_PI_2 + 0.4;
                let fo = rot_y([0.42, 0.0, 0.0], a);
                add_box!([$cx + fo[0], 0.09, $cz + fo[2]], [0.85, 0.09, 0.16], [50, 60, 84], 0.0, a, 4.0);
                let wo = rot_y([0.8, 0.0, 0.0], a);
                add_box!([$cx + wo[0], 0.08, $cz + wo[2]], [0.17, 0.17, 0.17], [22, 26, 40], 0.0, a, 3.0);
            }
            for sgn in [-1.0, 1.0] {
                let ao = rot_y([0.55 * sgn, 0.0, 0.05], $ry);
                add_box!([$cx + ao[0], 1.12, $cz + ao[2]], [0.13, 0.09, 0.75], [34, 42, 66], 0.0, $ry, 4.0);
            }
        }};
    }
    chair!(-3.15, 1.75, 0.5, [150, 52, 64]);
    chair!(3.45, 1.55, -0.55, [44, 96, 140]);
    chair!(-4.9, -1.6, 1.15, [44, 96, 140]);

    // ---- status light tower + fire extinguisher ----
    add_box!([5.9, 1.5, -3.6], [0.16, 3.0, 0.16], [60, 70, 96], 0.1, 0.0, 4.0);
    add_box!([5.9, 0.12, -3.6], [0.7, 0.24, 0.7], [40, 50, 76], 0.0, 0.0, 5.0);
    let blink = if (t * 2.2).sin() > 0.0 { 1.0 } else { 0.35 };
    add_box!([5.9, 3.42, -3.6], [0.42, 0.42, 0.42], [255, 60, 55], blink, 0.0, 5.0);
    add_box!([5.9, 2.98, -3.6], [0.42, 0.42, 0.42], [255, 185, 60], 0.55, 0.0, 5.0);
    add_box!([5.9, 2.54, -3.6], [0.42, 0.42, 0.42], [70, 230, 140], 0.8, 0.0, 5.0);
    // extinguisher by left wall
    add_box!([-6.05, 0.55, -2.6], [0.42, 1.1, 0.42], [215, 42, 38], 0.2, 0.0, 6.0);
    add_box!([-6.05, 1.22, -2.6], [0.16, 0.24, 0.16], [40, 44, 60], 0.0, 0.0, 4.0);
    add_box!([-5.88, 1.32, -2.6], [0.34, 0.09, 0.09], [30, 34, 50], 0.0, 0.3, 3.0);
    add_box!([-6.05, 0.62, -2.36], [0.3, 0.42, 0.05], [245, 245, 240], 0.5, 0.0, 3.0);

    // ---- hanging lamps + cables ----
    let mut lamp_pts = Vec::new();
    for lx in [-2.8, 0.1, 2.9] {
        add_box!([lx, 7.6, -1.4], [0.07, 2.4, 0.07], [20, 24, 40], 0.0, 0.0, 3.0);
        add_box!([lx, 6.32, -1.4], [0.95, 0.3, 0.95], [245, 185, 65], 0.15, 0.0, 7.0);
        add_box!([lx, 6.08, -1.4], [0.45, 0.2, 0.45], [255, 235, 170], 1.0, 0.0, 3.0);
        lamp_pts.push([lx, 6.0, -1.4]);
    }
    // foreground hanging cables top corners
    for (cx0, cz0) in [(-3.9, 2.6), (4.1, 2.4), (-4.6, 1.2)] {
        for s in 0..5 {
            let sway = 0.08 * (t * 1.4 + s as f64).sin();
            add_box!([cx0 + sway * s as f64 * 0.3, 8.4 - s as f64 * 0.55, cz0],
                     [0.09, 0.6, 0.09], [16, 20, 34], 0.0, 0.0, 3.0);
        }
        add_box!([cx0, 5.55, cz0], [0.3, 0.42, 0.3], [235, 170, 50], 0.5, 0.0, 5.0);
    }
    // floating data cubes
    for (i, (fx, fy, fz)) in [(-2.3, 3.6, -0.8), (2.6, 4.1, -1.6), (-3.6, 2.7, 0.4), (3.9, 3.1, 0.8)].iter().enumerate() {
        let bob = 0.16 * (t * 1.7 + i as f64 * 2.1).sin();
        add_box!([*fx, fy + bob, *fz], [0.42, 0.42, 0.42], [40, 170, 210], 0.45, t * 0.7 + i as f64, 5.0);
    }

    // ---- foreground console corners (frame edges, depth) ----
    for (fx, ry) in [(-3.9, 0.5), (4.1, -0.5)] {
        add_box!([fx, 0.5, 2.9], [3.2, 1.05, 1.4], [36, 50, 82], 0.0, ry, 8.0);
        add_box!([fx, 1.1, 2.9], [3.0, 0.14, 1.2], [22, 100, 135], 0.55, ry, 5.0);
        for bx in 0..5 {
            let lo = rot_y([-1.05 + bx as f64 * 0.52, 0.0, 0.15], ry);
            let on = if ((t * 3.0) as i32 + bx) % 3 != 0 { 1.0 } else { 0.3 };
            add_box!([fx + lo[0], 1.22, 2.9 + lo[2]], [0.3, 0.07, 0.3], [90, 235, 205], on, ry, 2.0);
        }
        let so = rot_y([0.4, 0.0, -0.55], ry);
        add_box!([fx + so[0], 1.9, 2.9 + so[2]], [1.5, 1.0, 0.12], [26, 38, 64], 0.0, ry, 6.0);
        let fo = rot_y([0.4, 0.0, -0.47], ry);
        add_box!([fx + fo[0], 1.9, 2.9 + fo[2]], [1.28, 0.8, 0.05], [22, 120, 160], 0.8, ry, 3.0);
    }

    // ---- shield ----
    let pulse = 1.0 + 0.08 * (t * 5.0).sin() + 0.32 * (-((t - 4.2).powi(2)) / 0.08).exp();
    let sc = [1.75, 2.35 + 0.13 * (t * 1.8).sin(), -0.2];
    let ry = 0.4 * (t * 1.3).sin();
    let (v, f, e) = shield_mesh(0.18);
    let v: Vec<V3> = v.iter().map(|p| add(rot_y(mul(*p, 1.15 * pulse), ry), sc)).collect();
    add_mesh(&mut items, &v, &f, &e, [220, 38, 48], 0.7, 8.0);
    let (v, f, e) = shield_mesh(0.05);
    let v: Vec<V3> = v.iter().map(|p| add(rot_y(mul(*p, 0.9 * pulse), ry), add(sc, [0.0, 0.0, 0.12]))).collect();
    add_mesh(&mut items, &v, &f, &e, [255, 96, 96], 0.9, 5.0);
    let ex = add(sc, rot_y([0.0, 0.24, 0.26], ry));
    add_box!(ex, [0.18, 0.66, 0.08], [255, 255, 255], 1.0, ry, 3.0);
    let ex2 = add(sc, rot_y([0.0, -0.38, 0.26], ry));
    add_box!(ex2, [0.2, 0.2, 0.08], [255, 255, 255], 1.0, ry, 3.0);

    let step_back = 0.5 * smooth(4.0, 4.4, t) - 0.35 * smooth(5.6, 6.2, t);
    let char_pos = [-0.75, 0.0, 0.55 - step_back];
    let (feet, feet_z) = cam.project(char_pos);
    let (head, _) = cam.project(add(char_pos, [0.0, 3.1, 0.0]));
    items.push(Item::Char { depth: feet_z });
    Scene { items, cam, shield_c: sc, pulse, lamp_pts, feet, char_h: feet.1 - head.1, t }
}

// ---------- flat presenter ----------
fn draw_presenter(fb: &mut FB, t: f64, feet: (f64, f64), height_px: f64) {
    let u = height_px / 100.0;
    let cx = feet.0;
    let base = feet.1;
    let bob = 1.2 * (t * 2.2).sin();
    let react = smooth(4.0, 4.4, t) * (1.0 - smooth(5.6, 6.2, t));
    let wave = 1.0 - smooth(2.0, 2.5, t);
    let point = smooth(2.2, 2.7, t);
    let lean = -4.0 * react + 2.0 * point;
    let p = |x: f64, y: f64| (cx + (x + lean * y / 100.0) * u, base - (y + bob) * u);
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
    // contact shadow
    let sw = height_px * 0.34;
    for y in (feet.1 - sw * 0.16) as i32..=(feet.1 + sw * 0.16) as i32 {
        for x in (feet.0 - sw) as i32..=(feet.0 + sw) as i32 {
            let dx = (x as f64 - feet.0) / sw;
            let dy = (y as f64 - feet.1) / (sw * 0.16);
            let d2 = dx * dx + dy * dy;
            if d2 < 1.0 { fb.blend(x, y, [0, 0, 0], 0.55 * (1.0 - d2)); }
        }
    }
    for sgn in [-1.0, 1.0] {
        let hip = p(6.0 * sgn, 34.0);
        let foot = p(8.0 * sgn + if sgn > 0.0 { 5.0 * react } else { 0.0 }, 3.0);
        fb.line(hip, foot, 7.0 * u, pants);
        fb.ellipse(foot.0 + 0.5 * u, foot.1, 6.5 * u, 2.6 * u, [235, 235, 240]);
        fb.ellipse_outline(foot.0 + 0.5 * u, foot.1, 6.5 * u, 2.6 * u, lw, INK);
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
    let talk = 0.5 + 0.5 * (t * 11.0).sin();
    let mw = (5.5 - 2.5 * react) * u;
    let mh = (1.2 + 2.2 * talk + 4.5 * react) * u;
    let m = p(look * 0.6, 68.0);
    fb.ellipse(m.0, m.1, mw, mh, [110, 45, 45]);
    fb.ellipse_outline(m.0, m.1, mw, mh, (lw - 2.0).max(2.0), INK);
}

fn render_frame(idx: usize) -> Vec<u8> {
    let t = idx as f64 / FPS;
    let mut scene = build_scene(t);
    let mut fb = FB::new(W * SS, H * SS, [10, 14, 30]);
    for i in 0..24 {
        let c = [(10 + i / 3) as u8, (14 + i / 2) as u8, (30 + i) as u8];
        let (y0, y1) = (H * SS * i / 24, H * SS * (i + 1) / 24);
        for y in y0..y1.min(H * SS) {
            for x in 0..W * SS { fb.px[y * W * SS + x] = c; }
        }
    }
    scene.items.sort_by(|a, b| b.depth().partial_cmp(&a.depth()).unwrap());
    for item in &scene.items {
        match item {
            Item::Tri { pts, col, .. } => fb.fill_poly(pts, *col),
            Item::Edge { p0, p1, w, .. } => fb.line(*p0, *p1, *w, INK),
            Item::Char { .. } => draw_presenter(&mut fb, scene.t, scene.feet, scene.char_h),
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
    glow_add(&mut fb, sp.0, sp.1, sr, sr, [110.0, 14.0, 20.0], 1.0);
    for (lx, ly) in &lamp_px {
        glow_add(&mut fb, *lx, ly + 135.0 * SS as f64, 200.0 * SS as f64, 195.0 * SS as f64,
                 [52.0, 38.0, 10.0], 0.8);
    }
    let col_f: Vec<f64> = (0..W * SS).map(|x| ((x as f64 / (W * SS) as f64 - 0.5) * 1.5).powi(2)).collect();
    for y in 0..H * SS {
        let vy = ((y as f64 / (H * SS) as f64 - 0.5) * 1.25).powi(2);
        let row = y * W * SS;
        for x in 0..W * SS {
            let vig = (1.0 - (col_f[x] + vy) * 0.38).clamp(0.4, 1.0);
            if vig < 0.999 {
                let i = row + x;
                for k in 0..3 { fb.px[i][k] = (fb.px[i][k] as f64 * vig) as u8; }
            }
        }
    }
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
    let only: Option<usize> = std::env::args().nth(2).and_then(|a| a.parse().ok());
    if let Some(i) = only {
        let bytes = render_frame(i);
        fs::write(out_dir.join(format!("f{:04}.ppm", i)), bytes).unwrap();
        println!("rendered single frame {}", i);
        return;
    }
    let nframes = (FPS * DUR) as usize;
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
