//! TEST25D v4 Presenter (Rust, cozy studio) - 2.5D proof-of-look for Faza Clips.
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
const DUR: f64 = 7.0;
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
            let fog = ((depth - 8.0) / 16.0).clamp(0.0, 0.22);
            let cen = mul(add(add(verts[f[0]], verts[f[1]]), verts[f[2]]), 1.0 / 3.0);
            let sd = dot(sub(cen, orb_home), sub(cen, orb_home)).sqrt();
            let amber = (1.0 - sd / 4.2).clamp(0.0, 1.0).powi(2) * 0.5;
            let bg = [243.0, 228.0, 196.0];
            let c = [0, 1, 2].map(|k| {
                let mut v = col[k] as f64 * shade * warm[k];
                v = v * (1.0 - fog) + bg[k] * fog;
                if k == 0 { v += 90.0 * amber; } else if k == 1 { v += 45.0 * amber; }
                v.min(255.0) as u8
            });
            items.push(Item::Tri { depth, pts: f.iter().map(|i| proj[*i].0).collect(), col: c });
        }
        for (a, b) in edges {
            items.push(Item::Edge { depth: proj[*a].1.max(proj[*b].1),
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
            items.push(Item::Edge { depth: (za + zb) / 2.0, p0: pa, p1: pb, w: $w * SS as f64 });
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
            items.push(Item::Tri { depth: 1000.0 - gz as f64,
                                   pts: proj.iter().map(|p| p.0).collect(), col });
        }
    }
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
    add_poly!(arch_pts(2.45, 2.1, 5.9, wz - 0.06), wood_dark, 0.0, 7.0); // frame backing
    add_poly!(arch_pts(2.2, 2.3, 5.9, wz), [168, 216, 238], 0.95, 0.0);  // sky
    // sky gradient bands (clipped visually by frame drawn later)
    add_poly!(vec![[wx - 2.2, 5.9, wz + 0.01], [wx + 2.2, 5.9, wz + 0.01],
                   [wx + 1.35, 7.45, wz + 0.01], [wx - 1.35, 7.45, wz + 0.01]], [140, 200, 236], 0.95, 0.0);
    add_poly!(vec![[wx - 2.2, 2.3, wz + 0.01], [wx + 2.2, 2.3, wz + 0.01],
                   [wx + 2.2, 3.6, wz + 0.01], [wx - 2.2, 3.6, wz + 0.01]], [205, 232, 240], 0.8, 0.0);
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
    // tiny round trees on hills
    for (tx, ty, s) in [(-1.7, 3.35, 0.3), (-0.9, 3.15, 0.24), (1.9, 3.3, 0.32), (1.1, 3.05, 0.22)] {
        add_box!([wx + tx, ty - 0.28 * s * 2.0, wz + 0.09], [0.09, 0.5 * s * 2.0, 0.04], wood_dark, 0.1, 0.0, 2.0);
        add_disc!([wx + tx, ty, wz + 0.1], s, s * 0.9, [70, 146, 84], 0.5, 0.0, 3.0);
    }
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
    // curtains (soft sage, wavy bottom via stacked boxes)
    for sgn in [-1.0, 1.0] {
        for i in 0..6 {
            let sway = 0.05 * (t * 1.1 + i as f64).sin();
            add_box!([wx + sgn * (2.62 + 0.06 * (i % 2) as f64) + sway, 7.3 - i as f64 * 0.82, wz + 0.3],
                     [0.62, 0.86, 0.12], if i % 2 == 0 { [150, 178, 140] } else { [138, 166, 130] },
                     0.05, 0.0, 4.0);
        }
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
                 0.1 * ((i * 37 % 5) as f64 - 2.0), 3.0);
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
        let sway = 0.05 * (t * 1.3 + k as f64).sin();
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
            add_disc!([lx + sway, ry2, lz], rr, 0.035, [232, 190, 140], 0.6, 0.0, 0.0);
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
                let tw = 0.75 + 0.25 * (t * 3.0 + i as f64 * 1.7).sin();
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
            let sway = 0.06 * (t * 1.2 + k as f64).sin();
            add_disc!([cx0 + 0.65 * a.cos() + sway, 8.15 - 0.35 * (k % 4) as f64, cz0 + 0.3 * a.sin()],
                      0.34, 0.19, if k % 2 == 0 { [80, 150, 88] } else { [98, 170, 100] },
                      0.2, a + 0.8, 4.0);
        }
        for s in 0..4 {
            let sway = 0.08 * (t * 1.1 + s as f64).sin();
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
    let pulse = 1.0 + 0.08 * (t * 5.0).sin() + 0.3 * (-((t - 4.2).powi(2)) / 0.08).exp();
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
            if d2 < 1.0 { fb.blend(x, y, [70, 42, 26], 0.42 * (1.0 - d2)); }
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
    let mut fb = FB::new(W * SS, H * SS, [246, 232, 204]);
    for i in 0..24 {
        let c = [(246 - i / 2) as u8, (232 - i) as u8, (204 - i) as u8];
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
