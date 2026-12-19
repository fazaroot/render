//! TEST25D Presenter (Rust port) - 2.5D proof-of-look for Faza Clips.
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
                    for x in pair[0].ceil() as i32..=pair[1].floor() as i32 {
                        self.set(x, y, c);
                    }
                }
            }
        }
    }
    fn disc(&mut self, cx: f64, cy: f64, r: f64, c: Col) {
        self.ellipse(cx, cy, r, r, c);
    }
    fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, c: Col) {
        let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
        let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = (x as f64 + 0.5 - cx) / rx;
                let dy = (y as f64 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 { self.set(x, y, c); }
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
        let d = ((p1.0 - p0.0).powi(2) + (p1.1 - p0.1).powi(2)).sqrt();
        let steps = (d * 2.0).ceil() as i32 + 1;
        for i in 0..=steps {
            let s = i as f64 / steps as f64;
            self.disc(p0.0 + (p1.0 - p0.0) * s, p0.1 + (p1.1 - p0.1) * s, wdt / 2.0, c);
        }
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
    let dist = 11.5 - 4.0 * snap - 0.9 * smooth(1.9, DUR, t);
    let ang = (-16.0 + 6.0 * snap + 22.0 * smooth(1.9, DUR, t)).to_radians();
    let pos = [dist * ang.sin(), 3.1 - 0.7 * snap, dist * ang.cos()];
    let fwd = norm(sub([0.15, 1.7, 0.0], pos));
    let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
    let up = cross(right, fwd);
    let cam = Cam { pos, right, up, fwd };
    let light = norm([-0.45, 0.8, 0.65]);
    let mut items: Vec<Item> = Vec::new();

    let mut add_mesh = |items: &mut Vec<Item>, verts: &[V3], faces: &[[usize; 3]],
                        edges: &[(usize, usize)], col: Col, emissive: f64, edge_w: f64| {
        let proj: Vec<((f64, f64), f64)> = verts.iter().map(|v| cam.project(*v)).collect();
        for f in faces {
            let n = norm(cross(sub(verts[f[1]], verts[f[0]]), sub(verts[f[2]], verts[f[0]])));
            let mut shade = 0.42 + 0.68 * dot(n, light).clamp(0.0, 1.0);
            shade = shade * (1.0 - emissive) + emissive * 1.05;
            let c = [0, 1, 2].map(|k| (col[k] as f64 * shade).min(255.0) as u8);
            let depth = (proj[f[0]].1 + proj[f[1]].1 + proj[f[2]].1) / 3.0;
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

    // floor tiles
    for gx in -6..6 {
        for gz in -5..6 {
            let corners = [[gx as f64, 0.0, gz as f64], [gx as f64 + 1.0, 0.0, gz as f64],
                           [gx as f64 + 1.0, 0.0, gz as f64 + 1.0], [gx as f64, 0.0, gz as f64 + 1.0]];
            let proj: Vec<_> = corners.iter().map(|c| cam.project(*c)).collect();
            let col = if (gx + gz) % 2 == 0 { [22, 34, 58] } else { [16, 26, 46] };
            items.push(Item::Tri { depth: proj.iter().map(|p| p.1).sum::<f64>() / 4.0,
                                   pts: proj.iter().map(|p| p.0).collect(), col });
        }
    }
    add_box!([0.0, 3.2, -5.2], [15.0, 6.4, 0.4], [18, 28, 52], 0.0, 0.0, 5.0);
    add_box!([-6.4, 3.2, -1.0], [0.4, 6.4, 9.0], [15, 24, 46], 0.0, 0.0, 5.0);
    add_box!([6.4, 3.2, -1.0], [0.4, 6.4, 9.0], [15, 24, 46], 0.0, 0.0, 5.0);
    let monitors = [(-3.6, 3.4, 2.4, 1.5), (0.1, 3.9, 3.0, 1.8), (3.8, 3.4, 2.4, 1.5),
                    (-3.6, 1.5, 2.0, 1.1), (3.8, 1.5, 2.0, 1.1)];
    for (mx, my, mw, mh) in monitors {
        add_box!([mx, my, -4.75], [mw, mh, 0.35], [30, 42, 70], 0.0, 0.0, 7.0);
        add_box!([mx, my, -4.52], [mw - 0.22, mh - 0.22, 0.06], [16, 70, 105], 0.55, 0.0, 4.0);
        for k in 0..3 {
            let bw = (mw - 0.5) * (0.35 + 0.2 * ((k * 7 + (mx * 10.0) as i32).rem_euclid(3)) as f64);
            add_box!([mx - mw / 2.0 + 0.3 + bw / 2.0, my + mh / 2.0 - 0.35 - k as f64 * (mh - 0.5) / 3.0, -4.46],
                     [bw, 0.13, 0.04], [50, 200, 235], 0.9, 0.0, 2.0);
        }
    }
    for sx in [-5.3, 5.3] {
        add_box!([sx, 1.7, -3.4], [1.3, 3.4, 0.9], [26, 34, 56], 0.0, 0.0, 7.0);
        for r in 0..6 {
            let on = if ((t * 2.0) as i32 + r) % 3 != 0 { 0.95 } else { 0.25 };
            add_box!([sx - 0.35, 0.55 + r as f64 * 0.48, -2.92], [0.16, 0.1, 0.05], [60, 230, 140], on, 0.0, 2.0);
            add_box!([sx + 0.1, 0.55 + r as f64 * 0.48, -2.92], [0.55, 0.07, 0.05], [40, 120, 180], 0.5, 0.0, 2.0);
        }
    }
    add_box!([-2.9, 0.55, 0.9], [2.6, 1.1, 1.0], [34, 48, 78], 0.0, 0.25, 7.0);
    add_box!([-2.9, 1.16, 0.9], [2.3, 0.1, 0.8], [20, 90, 125], 0.5, 0.25, 4.0);
    add_box!([3.1, 0.55, 0.7], [2.4, 1.1, 1.0], [34, 48, 78], 0.0, -0.25, 7.0);
    add_box!([3.1, 1.16, 0.7], [2.1, 0.1, 0.8], [20, 90, 125], 0.5, -0.25, 4.0);
    let mut lamp_pts = Vec::new();
    for lx in [-2.6, 0.2, 2.8] {
        add_box!([lx, 5.6, -1.6], [0.07, 1.6, 0.07], [20, 24, 40], 0.0, 0.0, 3.0);
        add_box!([lx, 4.72, -1.6], [0.85, 0.28, 0.85], [240, 180, 60], 0.0, 0.0, 7.0);
        add_box!([lx, 4.5, -1.6], [0.4, 0.18, 0.4], [255, 230, 160], 1.0, 0.0, 3.0);
        lamp_pts.push([lx, 4.45, -1.6]);
    }
    for (i, (fx, fy, fz)) in [(-2.2, 3.1, -0.6), (2.5, 3.6, -1.4), (-3.4, 2.2, 0.6)].iter().enumerate() {
        let bob = 0.16 * (t * 1.7 + i as f64 * 2.1).sin();
        add_box!([*fx, fy + bob, *fz], [0.42, 0.42, 0.42], [40, 170, 210], 0.45, t * 0.7 + i as f64, 5.0);
    }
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
    let char_pos = [-0.75, 0.0, 0.1 - step_back];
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
    for y in 0..H * SS {
        let vy = (y as f64 / (H * SS) as f64 - 0.5) * 1.25;
        for x in 0..W * SS {
            let vx = (x as f64 / (W * SS) as f64 - 0.5) * 1.5;
            let vig = (1.0 - (vx * vx + vy * vy) * 0.55).clamp(0.25, 1.0);
            if vig < 0.999 {
                let i = y * W * SS + x;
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
