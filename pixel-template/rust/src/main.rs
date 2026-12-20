// Soft rounded neat-layout template renderer (Rust).
// EP34 iPhone Indonesian script, Dracin C voice timings from audio/timings.txt.
// Fixed zones every scene: title top-center, one large soft central object,
// presenter bottom-left, caption bottom-center with keyword highlight.
// All shapes are SDF-based with anti-aliased soft edges, large rounded
// corners, soft drop shadows, pastel palette. No pixel/chunky upscale.
// Text: fontdue rasterizing Poppins ExtraBold from FONT_PATH. Pixel-art presenter
// bottom-left + soft rounded UI objects. Caption safe zone y1250-1420.
// Output: raw RGB24 frames piped to ffmpeg (see workflow).
use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

const W: i32 = 1080;
const H: i32 = 1920;
const FPS: f32 = 30.0;

type Col = (u8, u8, u8);
const INK: Col = (58, 54, 72);
const PAPER: Col = (253, 250, 243);
const GRID: Col = (222, 230, 240);
const MARGIN: Col = (246, 190, 198);
const PINK: Col = (255, 205, 220);
const YELLOW: Col = (255, 238, 170);
const CORAL: Col = (250, 128, 140);
const PEACH: Col = (255, 196, 140);
const MINT: Col = (140, 220, 180);
const SKY: Col = (160, 205, 245);
const LAV: Col = (198, 188, 240);
const WHITE: Col = (255, 255, 255);
const DARK: Col = (62, 66, 84);
const GOLD: Col = (255, 205, 92);
const RED: Col = (238, 92, 104);

fn clamp(x: f32, a: f32, b: f32) -> f32 { x.max(a).min(b) }
fn lerp(a: f32, b: f32, p: f32) -> f32 { a + (b - a) * p }
fn ease(p: f32) -> f32 { let p = clamp(p, 0.0, 1.0); p * p * (3.0 - 2.0 * p) }

struct Canvas { px: Vec<u8> }
impl Canvas {
    fn new() -> Self { Canvas { px: vec![0; (W * H * 3) as usize] } }
    fn blend(&mut self, x: i32, y: i32, c: Col, a: f32) {
        if x < 0 || y < 0 || x >= W || y >= H || a <= 0.0 { return; }
        let a = clamp(a, 0.0, 1.0);
        let i = ((y * W + x) * 3) as usize;
        for (k, v) in [c.0, c.1, c.2].iter().enumerate() {
            self.px[i + k] = (self.px[i + k] as f32 * (1.0 - a) + *v as f32 * a) as u8;
        }
    }
    // SDF shape: sdf(x,y) -> signed distance (negative inside).
    fn sdf<F: Fn(f32, f32) -> f32>(&mut self, bbox: (f32, f32, f32, f32), c: Col, alpha: f32, f: F) {
        let x0 = bbox.0.floor() as i32; let y0 = bbox.1.floor() as i32;
        let x1 = bbox.2.ceil() as i32; let y1 = bbox.3.ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = f(x as f32 + 0.5, y as f32 + 0.5);
                let a = clamp(0.5 - d, 0.0, 1.0) * alpha;
                if a > 0.003 { self.blend(x, y, c, a); }
            }
        }
    }
    fn rrect(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, c: Col, alpha: f32) {
        let r = r.min(hw).min(hh);
        self.sdf((cx - hw - 2.0, cy - hh - 2.0, cx + hw + 2.0, cy + hh + 2.0), c, alpha, |x, y| {
            let qx = (x - cx).abs() - (hw - r);
            let qy = (y - cy).abs() - (hh - r);
            let ax = qx.max(0.0); let ay = qy.max(0.0);
            (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
        });
    }
    fn shadow_rrect(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) {
        // soft blurred shadow via SDF falloff
        let blur = 26.0;
        let (cx, cy) = (cx, cy + 16.0);
        let r = r.min(hw).min(hh);
        self.sdf((cx - hw - blur, cy - hh - blur, cx + hw + blur, cy + hh + blur),
                 (120, 115, 140), 0.28, |x, y| {
            let qx = (x - cx).abs() - (hw - r);
            let qy = (y - cy).abs() - (hh - r);
            let ax = qx.max(0.0); let ay = qy.max(0.0);
            let d = (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r;
            // map distance to pseudo-sdf so alpha fades over blur px
            d / blur - 0.5
        });
    }
    fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Col, alpha: f32) {
        self.sdf((cx - r - 2.0, cy - r - 2.0, cx + r + 2.0, cy + r + 2.0), c, alpha, |x, y| {
            ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt() - r
        });
    }
    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Col, alpha: f32) {
        self.sdf((cx - rx - 2.0, cy - ry - 2.0, cx + rx + 2.0, cy + ry + 2.0), c, alpha, |x, y| {
            let nx = (x - cx) / rx; let ny = (y - cy) / ry;
            ((nx * nx + ny * ny).sqrt() - 1.0) * rx.min(ry)
        });
    }
    fn capsule(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, r: f32, c: Col, alpha: f32) {
        self.sdf((x1.min(x2) - r - 2.0, y1.min(y2) - r - 2.0,
                  x1.max(x2) + r + 2.0, y1.max(y2) + r + 2.0), c, alpha, |x, y| {
            let (dx, dy) = (x2 - x1, y2 - y1);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 { clamp(((x - x1) * dx + (y - y1) * dy) / len2, 0.0, 1.0) } else { 0.0 };
            let (px, py) = (x1 + dx * t, y1 + dy * t);
            ((x - px) * (x - px) + (y - py) * (y - py)).sqrt() - r
        });
    }
    fn poly(&mut self, pts: &[(f32, f32)], c: Col, alpha: f32) {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts { x0 = x0.min(p.0); y0 = y0.min(p.1); x1 = x1.max(p.0); y1 = y1.max(p.1); }
        let pts = pts.to_vec();
        self.sdf((x0 - 2.0, y0 - 2.0, x1 + 2.0, y1 + 2.0), c, alpha, |x, y| {
            // signed distance: min edge distance, sign by winding (even-odd)
            let mut inside = false;
            let mut dmin = f32::MAX;
            let n = pts.len();
            for i in 0..n {
                let (ax, ay) = pts[i];
                let (bx, by) = pts[(i + 1) % n];
                if (ay > y) != (by > y) {
                    let xi = ax + (y - ay) / (by - ay) * (bx - ax);
                    if x < xi { inside = !inside; }
                }
                let (dx, dy) = (bx - ax, by - ay);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 { clamp(((x - ax) * dx + (y - ay) * dy) / len2, 0.0, 1.0) } else { 0.0 };
                let (px, py) = (ax + dx * t, ay + dy * t);
                dmin = dmin.min(((x - px) * (x - px) + (y - py) * (y - py)).sqrt());
            }
            if inside { -dmin } else { dmin }
        });
    }
    // rounded-top arch / shield-ish blob via polygon with many points
    fn blob(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Col, alpha: f32) {
        self.ellipse(cx, cy, rx, ry, c, alpha);
    }
}

// ---------- text (fontdue, rounded font) ----------
struct Texter {
    font: fontdue::Font,
    cache: HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>,
}
impl Texter {
    fn glyph(&mut self, ch: char, px: f32) -> (fontdue::Metrics, Vec<u8>) {
        let key = (ch, px as u32);
        if let Some(g) = self.cache.get(&key) { return (g.0, g.1.clone()); }
        let g = self.font.rasterize(ch, px);
        self.cache.insert(key, (g.0, g.1.clone()));
        g
    }
    fn width(&mut self, s: &str, px: f32, tracking: f32) -> f32 {
        s.chars().map(|ch| self.glyph(ch, px).0.advance_width + tracking).sum::<f32>()
            - if s.is_empty() { 0.0 } else { tracking }
    }
    // draw centered horizontally at cx, vertically centered at cy
    fn center(&mut self, cv: &mut Canvas, s: &str, cx: f32, cy: f32, px: f32, c: Col, tracking: f32) {
        let w = self.width(s, px, tracking);
        self.left(cv, s, cx - w / 2.0, cy, px, c, tracking);
    }
    fn left(&mut self, cv: &mut Canvas, s: &str, x0: f32, cy: f32, px: f32, c: Col, tracking: f32) {
        let mut x = x0;
        // cap-height-ish vertical centering: baseline at cy + px*0.35
        let baseline = cy + px * 0.35;
        for ch in s.chars() {
            let (m, cov) = self.glyph(ch, px);
            if ch != ' ' {
                let gx = (x + m.xmin as f32).round() as i32;
                let gy = (baseline - m.height as f32 - m.ymin as f32).round() as i32;
                for row in 0..m.height {
                    for col in 0..m.width {
                        let a = cov[row * m.width + col] as f32 / 255.0;
                        if a > 0.01 { cv.blend(gx + col as i32, gy + row as i32, c, a); }
                    }
                }
            }
            x += m.advance_width + tracking;
        }
    }
}

// ---------- data ----------
struct Data {
    words: Vec<(f32, f32, usize, String)>,
    mouth: Vec<f32>,
    dur: f32,
    scenes: Vec<(f32, f32)>,
    groups: Vec<(usize, usize)>,
}
fn load_data(path: &str) -> Data {
    let txt = std::fs::read_to_string(path).expect("timings.txt");
    let (mut words, mut mouth, mut dur) = (Vec::new(), Vec::new(), 55.0f32);
    for line in txt.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.is_empty() { continue; }
        match p[0] {
            "DUR" => dur = p[1].parse().unwrap(),
            "WORD" => words.push((p[1].parse().unwrap(), p[2].parse().unwrap(),
                                  p[3].parse().unwrap(), p[4].to_string())),
            "MOUTH" => mouth = p[1..].iter().map(|s| s.parse().unwrap()).collect(),
            _ => {}
        }
    }
    let mut groups = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let mut n = 4;
        while n > 1 && (i + n > words.len() || words[i + n - 1].2 != words[i].2) { n -= 1; }
        groups.push((i, i + n - 1)); i += n;
    }
    let mut scenes: Vec<(f32, f32)> = (0..8).map(|li| {
        let ws: Vec<_> = words.iter().filter(|w| w.2 == li).collect();
        if ws.is_empty() { (li as f32 * 7.0, li as f32 * 7.0 + 6.0) }
        else { (ws[0].0, ws[ws.len() - 1].1) }
    }).collect();
    scenes[0].0 = 0.0;
    for k in 1..8 { scenes[k].0 = scenes[k - 1].1; }
    scenes[7].1 = dur;
    Data { words, mouth, dur, scenes, groups }
}

const TITLE: [&str; 2] = ["iPhone: Aplikasi Bisa", "Merekam Password Kamu"];
const PLATES: [&str; 8] = ["password kamu direkam", "iOS 27.3 · 137 perbaikan",
    "CVE-2026-145401", "akses root = kendali penuh", "belum ada serangan dilaporkan",
    "rinciannya sudah publik", "Pengaturan > Umum > Pembaruan", "iPhone 11 ke atas"];

// ---------- soft central objects (box center 540,830) ----------
fn phone(cv: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, screen: Col) {
    cv.shadow_rrect(cx, cy, hw, hh, 56.0);
    cv.rrect(cx, cy, hw, hh, 56.0, DARK, 1.0);
    cv.rrect(cx, cy, hw - 14.0, hh - 14.0, 44.0, screen, 1.0);
    cv.rrect(cx, cy - hh + 34.0, 44.0, 11.0, 11.0, DARK, 1.0); // notch pill
    cv.rrect(cx + hw + 4.0, cy - 70.0, 5.0, 42.0, 5.0, DARK, 1.0); // side button
    cv.rrect(cx, cy + hh - 30.0, 34.0, 6.0, 6.0, (185, 205, 228), 1.0); // home bar
}
fn shield(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col, inner: Col) {
    // smooth shield outline via sampled curve
    let mut pts = Vec::new();
    for i in 0..=24 {
        let t = i as f32 / 24.0;
        let a = std::f32::consts::PI * (0.15 + 1.7 * t);
        let rx = s * (0.92 + 0.08 * (a * 2.0).cos());
        pts.push((cx + a.cos() * rx, cy - s * 0.15 + a.sin() * s * 1.05));
    }
    // simpler: symmetric bezier-ish shield points
    pts.clear();
    let raw = [(0.0, -1.0), (0.62, -0.78), (0.95, -0.62), (0.95, 0.05),
               (0.72, 0.62), (0.0, 1.05), (-0.72, 0.62), (-0.95, 0.05),
               (-0.95, -0.62), (-0.62, -0.78)];
    // Catmull-Rom smoothing
    let n = raw.len();
    for i in 0..n {
        let p0 = raw[(i + n - 1) % n]; let p1 = raw[i];
        let p2 = raw[(i + 1) % n]; let p3 = raw[(i + 2) % n];
        for j in 0..8 {
            let t = j as f32 / 8.0; let t2 = t * t; let t3 = t2 * t;
            let x = 0.5 * ((2.0 * p1.0) + (-p0.0 + p2.0) * t
                + (2.0 * p0.0 - 5.0 * p1.0 + 4.0 * p2.0 - p3.0) * t2
                + (-p0.0 + 3.0 * p1.0 - 3.0 * p2.0 + p3.0) * t3);
            let y = 0.5 * ((2.0 * p1.1) + (-p0.1 + p2.1) * t
                + (2.0 * p0.1 - 5.0 * p1.1 + 4.0 * p2.1 - p3.1) * t2
                + (-p0.1 + 3.0 * p1.1 - 3.0 * p2.1 + p3.1) * t3);
            pts.push((cx + x * s, cy + y * s));
        }
    }
    cv.poly(&pts, c, 1.0);
    let inner_pts: Vec<(f32, f32)> = pts.iter()
        .map(|p| (cx + (p.0 - cx) * 0.78, cy + (p.1 - cy) * 0.78)).collect();
    cv.poly(&inner_pts, inner, 1.0);
}
fn check(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col) {
    cv.capsule(cx - s * 0.55, cy + s * 0.05, cx - s * 0.15, cy + s * 0.45, s * 0.16, c, 1.0);
    cv.capsule(cx - s * 0.15, cy + s * 0.45, cx + s * 0.6, cy - s * 0.45, s * 0.16, c, 1.0);
}
fn heart(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col) {
    cv.circle(cx - s * 0.42, cy - s * 0.25, s * 0.48, c, 1.0);
    cv.circle(cx + s * 0.42, cy - s * 0.25, s * 0.48, c, 1.0);
    cv.poly(&[(cx - s * 0.85, cy - s * 0.05), (cx + s * 0.85, cy - s * 0.05),
              (cx, cy + s * 0.95)], c, 1.0);
}
fn sparkle(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col) {
    cv.capsule(cx - s, cy, cx + s, cy, s * 0.28, c, 1.0);
    cv.capsule(cx, cy - s, cx, cy + s, s * 0.28, c, 1.0);
}

fn obj_scene(cv: &mut Canvas, scene: usize, t: f32, lt: f32, ox: f32, oy: f32) {
    let (cx, cy) = (540.0 + ox, 860.0 + oy);
    match scene {
        0 => { // phone + keyboard + flying letters + shadow app + eye
            phone(cv, cx - 60.0, cy, 138.0, 282.0, (228, 240, 252));
            for k in 0..4 { cv.circle(cx - 150.0 + k as f32 * 56.0, cy - 170.0, 15.0, INK, 1.0); }
            cv.rrect(cx - 60.0, cy - 105.0, 95.0, 13.0, 13.0, (185, 205, 228), 1.0);
            for r in 0..4 { for c in 0..5 {
                let hot = (r * 5 + c) == ((t * 3.0) as i32 % 20);
                cv.rrect(cx - 158.0 + c as f32 * 49.0, cy + 10.0 + r as f32 * 62.0,
                         20.0, 24.0, 12.0, if hot { CORAL } else { WHITE }, 1.0);
            }}
            for k in 0..7 {
                let p = (t * 0.45 + k as f32 / 7.0) % 1.0;
                let x = lerp(cx + 110.0, cx + 268.0, p);
                let y = cy - 190.0 + (p * 6.0 + k as f32).sin() * 42.0 - p * 40.0;
                cv.circle(x, y, 15.0, if k % 2 == 0 { CORAL } else { GOLD }, 0.95);
            }
            cv.shadow_rrect(cx + 300.0, cy - 245.0, 72.0, 72.0, 30.0);
            cv.rrect(cx + 300.0, cy - 245.0, 72.0, 72.0, 30.0, (96, 90, 116), 1.0);
            if (t * 2.0) as i32 % 2 == 0 { cv.circle(cx + 300.0, cy - 245.0, 24.0, RED, 1.0); }
            cv.ellipse(cx - 300.0, cy - 215.0, 62.0, 42.0, WHITE, 1.0);
            cv.circle(cx - 300.0, cy - 215.0, 24.0, INK, 1.0);
            cv.circle(cx - 292.0, cy - 223.0, 8.0, WHITE, 1.0);
        }
        1 => { // shield + patch sparkles (counter text drawn in frame)
            shield(cv, cx, cy - 30.0, 250.0, (110, 200, 155), (165, 228, 195));
            check(cv, cx, cy - 40.0, 120.0, WHITE);
            for k in 0..14 {
                let x = cx - 340.0 + ((k * 137) % 680) as f32;
                let y = cy - 330.0 + ((k as f32 * 173.0 + t * 130.0) % 640.0);
                sparkle(cv, x, y, 15.0, GOLD);
            }
        }
        2 => { // vault with crack + leaking dots
            cv.shadow_rrect(cx, cy, 270.0, 270.0, 64.0);
            cv.rrect(cx, cy, 270.0, 270.0, 64.0, (168, 178, 200), 1.0);
            cv.rrect(cx, cy, 228.0, 228.0, 52.0, (198, 206, 224), 1.0);
            cv.circle(cx, cy, 138.0, (232, 236, 246), 1.0);
            cv.circle(cx, cy, 104.0, (244, 246, 252), 1.0);
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::PI / 3.0 + t * 0.15;
                cv.circle(cx + a.cos() * 120.0, cy + a.sin() * 120.0, 17.0, INK, 1.0);
            }
            cv.circle(cx, cy, 34.0, GOLD, 1.0);
            let pts = [(120.0, -230.0), (86.0, -120.0), (128.0, -30.0), (92.0, 90.0), (130.0, 210.0)];
            for w in pts.windows(2) {
                cv.capsule(cx + w[0].0, cy + w[0].1, cx + w[1].0, cy + w[1].1, 8.0, RED, 1.0);
            }
            for k in 0..5 {
                let p = (t * 0.5 + k as f32 / 5.0) % 1.0;
                cv.circle(cx + 150.0 + p * 190.0, cy - 40.0 + (p * 7.0 + k as f32).sin() * 46.0,
                          15.0, CORAL, 0.95);
            }
        }
        3 => { // crown over phone + roots
            phone(cv, cx, cy + 190.0, 105.0, 165.0, (228, 240, 252));
            let bob = (t * 2.2).sin() * 14.0;
            let y = cy - 120.0 + bob;
            let crown = [(cx - 230.0, y + 110.0), (cx - 230.0, y - 60.0), (cx - 115.0, y + 30.0),
                         (cx, y - 130.0), (cx + 115.0, y + 30.0), (cx + 230.0, y - 60.0),
                         (cx + 230.0, y + 110.0)];
            cv.poly(&crown, GOLD, 1.0);
            cv.rrect(cx, y + 135.0, 230.0, 34.0, 34.0, (245, 182, 80), 1.0);
            for (dx, c) in [(-150.0, RED), (0.0, SKY), (150.0, MINT)] {
                cv.circle(cx + dx, y + 70.0, 26.0, c, 1.0);
            }
            for dx in [-230.0, 0.0, 230.0] {
                cv.circle(cx + dx, y - if dx == 0.0 { 145.0 } else { 75.0 }, 26.0, GOLD, 1.0);
            }
            for (k, x0) in [-150.0, -55.0, 55.0, 150.0].iter().enumerate() {
                let mut prev = (cx + x0, y + 170.0);
                for s in 1..=6 {
                    let p = (cx + x0 + (s as f32 * 0.9 + k as f32 * 2.0 + t * 2.0).sin() * 20.0,
                             y + 170.0 + s as f32 * 26.0);
                    cv.capsule(prev.0, prev.1, p.0, p.1, 10.0, (168, 128, 92), 1.0);
                    prev = p;
                }
            }
        }
        4 => { // calm: sun, cloud, blue shield, grass
            cv.circle(cx + 250.0, cy - 265.0, 66.0, (255, 226, 130), 1.0);
            for (dx, dy, r) in [(-210.0, -240.0, 58.0), (-130.0, -268.0, 76.0), (-45.0, -238.0, 56.0)] {
                cv.circle(cx + dx, cy + dy, r, WHITE, 1.0);
            }
            cv.rrect(cx - 128.0, cy - 215.0, 140.0, 42.0, 42.0, WHITE, 1.0);
            shield(cv, cx, cy + 60.0, 205.0, (140, 200, 238), (185, 224, 250));
            check(cv, cx, cy + 50.0, 96.0, WHITE);
            cv.rrect(cx, cy + 330.0, 360.0, 30.0, 30.0, (175, 222, 175), 1.0);
            for k in 0..12 {
                let x = cx - 320.0 + k as f32 * 58.0;
                cv.capsule(x, cy + 312.0, x + 8.0, cy + 278.0 - (k % 3) as f32 * 12.0,
                           7.0, (130, 195, 130), 1.0);
            }
        }
        5 => { // blueprint card + holes + magnifier
            cv.shadow_rrect(cx, cy, 300.0, 320.0, 56.0);
            cv.rrect(cx, cy, 300.0, 320.0, 56.0, (110, 160, 220), 1.0);
            cv.rrect(cx, cy, 262.0, 282.0, 44.0, (140, 185, 235), 1.0);
            cv.rrect(cx, cy - 10.0, 92.0, 190.0, 36.0, (110, 160, 220), 1.0);
            cv.rrect(cx, cy - 10.0, 78.0, 176.0, 30.0, WHITE, 0.35);
            for k in 0..4 { cv.circle(cx - 48.0 + k as f32 * 32.0, cy - 60.0, 9.0, WHITE, 1.0); }
            for r in 0..3 {
                let y = cy - 180.0 + r as f32 * 130.0;
                cv.rrect(cx - 195.0, y, 52.0, 10.0, 10.0, (215, 232, 252), 1.0);
                cv.rrect(cx + 195.0, y, 52.0, 10.0, 10.0, (215, 232, 252), 1.0);
            }
            for (dx, dy) in [(-185.0, 190.0), (190.0, -170.0), (180.0, 190.0)] {
                cv.circle(cx + dx, cy + dy, 38.0, (255, 226, 130), 1.0);
                cv.circle(cx + dx, cy + dy, 22.0, INK, 1.0);
            }
            let mx = cx + 185.0 + (t * 1.4).sin() * 26.0;
            let my = cy + 95.0 + (t * 1.4).cos() * 26.0;
            cv.circle(mx, my, 66.0, WHITE, 0.30);
            // ring: draw circle outline via SDF band
            cv.sdf((mx - 78.0, my - 78.0, mx + 78.0, my + 78.0), INK, 1.0, |x, y| {
                (((x - mx) * (x - mx) + (y - my) * (y - my)).sqrt() - 66.0).abs() - 11.0
            });
            cv.capsule(mx + 48.0, my + 48.0, mx + 108.0, my + 118.0, 17.0, INK, 1.0);
        }
        6 => { // settings phone: gear, menu rows, progress
            phone(cv, cx, cy, 175.0, 335.0, (252, 252, 250));
            let (gx, gy) = (cx, cy - 185.0);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::PI / 4.0 + t * 0.8;
                cv.circle(gx + a.cos() * 72.0, gy + a.sin() * 72.0, 26.0, (168, 178, 200), 1.0);
            }
            cv.circle(gx, gy, 74.0, (190, 198, 218), 1.0);
            cv.circle(gx, gy, 32.0, WHITE, 1.0);
            let active = ((lt * 3.0) as usize).min(2);
            for r in 0..3 {
                let y = cy - 30.0 + r as f32 * 88.0;
                cv.rrect(cx, y, 122.0, 34.0, 34.0,
                         if r == active { YELLOW } else { (238, 241, 248) }, 1.0);
                cv.rrect(cx - 40.0, y, 62.0 - r as f32 * 14.0, 11.0, 11.0, INK, 1.0);
            }
            let p = clamp(lt * 1.15, 0.0, 1.0);
            cv.rrect(cx, cy + 268.0, 122.0, 17.0, 17.0, (228, 233, 243), 1.0);
            if p > 0.02 {
                cv.rrect(cx - 122.0 + 122.0 * p, cy + 268.0, 122.0 * p, 17.0, 17.0, MINT, 1.0);
            }
        }
        _ => { // family house sunrise + shield heart + phones
            cv.circle(cx, cy + 190.0, 150.0, (255, 210, 140), 1.0);
            cv.rrect(cx, cy + 300.0, 380.0, 62.0, 62.0, (185, 226, 180), 1.0);
            cv.shadow_rrect(cx, cy + 95.0, 190.0, 118.0, 36.0);
            cv.rrect(cx, cy + 95.0, 190.0, 118.0, 36.0, (255, 246, 230), 1.0);
            cv.poly(&[(cx - 225.0, cy - 5.0), (cx, cy - 165.0), (cx + 225.0, cy - 5.0)],
                    (232, 140, 120), 1.0);
            cv.rrect(cx, cy + 140.0, 44.0, 72.0, 22.0, (185, 140, 105), 1.0);
            cv.rrect(cx - 118.0, cy + 70.0, 38.0, 38.0, 18.0, (195, 230, 252), 1.0);
            cv.rrect(cx + 118.0, cy + 70.0, 38.0, 38.0, 18.0, (195, 230, 252), 1.0);
            let bob = (t * 2.0).sin() * 12.0;
            shield(cv, cx, cy - 250.0 + bob, 92.0, (110, 200, 155), (165, 228, 195));
            heart(cv, cx, cy - 255.0 + bob, 52.0, CORAL);
            for dx in [-300.0, 300.0] {
                phone(cv, cx + dx, cy + 215.0, 46.0, 82.0, (228, 240, 252));
            }
        }
    }
}

// ---------- pixel-art presenter (bottom-left, below caption safe zone) ----------
// Chunky pixel sprite (10px cells, hard edges) of our stickman: dark pointed
// hood, big white face, dark body, coral shoes. Pointing arm to the right,
// mouth opens with narration envelope, blink + mood brows. Top of sprite
// ~y1460 so it never collides with the caption zone (y1250-1420).
fn px(cv: &mut Canvas, gx: i32, gy: i32, w: i32, h: i32, c: Col) {
    for y in gy..gy + h { for x in gx..gx + w { cv.blend(x, y, c, 1.0); } }
}
fn presenter(cv: &mut Canvas, t: f32, frame: usize, scene: usize, mouth_v: f32) {
    let cell = 10i32;
    let ox = 62i32;                 // sprite left edge
    let bob = ((t * 3.2).sin() * 0.6).round() as i32; // 0/+-1 cell bob
    let oy = 1452 + bob * cell;     // sprite top (hood tip)
    let g = |cv: &mut Canvas, cx: i32, cy: i32, w: i32, h: i32, c: Col| {
        px(cv, ox + cx * cell, oy + cy * cell, w * cell, h * cell, c);
    };
    // ground shadow (soft ellipse under pixel feet)
    cv.ellipse(ox as f32 + 115.0, oy as f32 + 402.0, 115.0, 17.0, (150, 145, 165), 0.35);
    // hood tip (stepped point)
    g(cv, 11, 0, 2, 1, DARK); g(cv, 10, 1, 3, 1, DARK); g(cv, 9, 2, 4, 1, DARK);
    // hood block with stepped corners
    g(cv, 6, 3, 12, 1, DARK); g(cv, 4, 4, 16, 2, DARK);
    g(cv, 3, 6, 18, 10, DARK); g(cv, 4, 16, 16, 1, DARK);
    // white pixel face
    g(cv, 6, 6, 12, 1, WHITE); g(cv, 5, 7, 14, 8, WHITE); g(cv, 6, 15, 12, 1, WHITE);
    // eyes / blink
    if frame % 105 < 3 {
        g(cv, 7, 10, 3, 1, INK); g(cv, 14, 10, 3, 1, INK);
    } else {
        g(cv, 8, 9, 2, 3, INK); g(cv, 14, 9, 2, 3, INK);
        g(cv, 9, 9, 1, 1, WHITE); g(cv, 15, 9, 1, 1, WHITE);
    }
    // mood brows
    if [0, 2, 3, 5].contains(&scene) {
        g(cv, 7, 8, 3, 1, INK); g(cv, 14, 8, 3, 1, INK);
    }
    // cheeks
    g(cv, 5, 12, 2, 1, PINK); g(cv, 17, 12, 2, 1, PINK);
    // mouth synced to envelope (pixel rows)
    if mouth_v > 0.08 {
        let mh = if mouth_v > 0.55 { 3 } else if mouth_v > 0.3 { 2 } else { 1 };
        g(cv, 10, 13, 4, mh, (190, 95, 105));
    } else {
        g(cv, 10, 13, 4, 1, INK);
    }
    // body (stepped trapezoid hoodie) + pocket
    g(cv, 5, 17, 14, 2, DARK); g(cv, 4, 19, 16, 8, DARK); g(cv, 5, 27, 14, 1, DARK);
    g(cv, 9, 23, 6, 3, (84, 90, 112));
    // left arm down + white hand
    g(cv, 2, 19, 3, 7, DARK); g(cv, 2, 26, 3, 2, WHITE);
    // right arm: pointing (stepped diagonal) or waving
    if [0, 1, 2, 3, 5, 6].contains(&scene) {
        let lift = ((t * 4.0).sin() * 0.7).round() as i32;
        g(cv, 19, 19 - lift, 3, 2, DARK);
        g(cv, 21, 18 - lift, 3, 2, DARK);
        g(cv, 23, 17 - lift, 3, 2, DARK);
        g(cv, 26, 17 - lift, 2, 2, WHITE); // pointing hand
    } else {
        let wave = ((t * 7.0).sin() * 0.8).round() as i32;
        g(cv, 19, 16, 3, 4, DARK);
        g(cv, 21, 12 + wave, 3, 4, DARK);
        g(cv, 21, 10 + wave, 3, 2, WHITE); // waving hand
    }
    // legs + coral pixel shoes (step when walking scenes)
    let step = if scene == 0 || scene == 6 { ((t * 6.0).sin()).round() as i32 } else { 0 };
    g(cv, 6, 28, 4, 8, (84, 90, 112)); g(cv, 14, 28, 4, 8, (84, 90, 112));
    g(cv, 5 + step, 36, 6, 2, CORAL); g(cv, 13 - step, 36, 6, 2, CORAL);
}

// ---------- frame ----------
fn paper_bg() -> Vec<u8> {
    let mut cv = Canvas::new();
    for y in 0..H { for x in 0..W {
        let i = ((y * W + x) * 3) as usize;
        cv.px[i] = PAPER.0; cv.px[i + 1] = PAPER.1; cv.px[i + 2] = PAPER.2;
    }}
    // soft pastel blobs in corners for warmth
    cv.circle(90.0, 90.0, 190.0, (255, 232, 238), 0.55);
    cv.circle(1010.0, 420.0, 170.0, (226, 240, 255), 0.55);
    cv.circle(980.0, 1780.0, 200.0, (255, 242, 214), 0.55);
    cv.circle(60.0, 1500.0, 150.0, (230, 248, 236), 0.5);
    // graph grid
    let mut x = 0;
    while x < W { for y in 0..H { cv.blend(x, y, GRID, 0.8); cv.blend(x + 1, y, GRID, 0.8); } x += 54; }
    let mut y = 0;
    while y < H { for x in 0..W { cv.blend(x, y, GRID, 0.8); cv.blend(x, y + 1, GRID, 0.8); } y += 54; }
    for y in 0..H { for dx in 0..3 { cv.blend(86 + dx, y, MARGIN, 0.9); } }
    cv.px
}

fn scene_at(d: &Data, t: f32) -> (usize, f32) {
    for (k, (a, b)) in d.scenes.iter().enumerate() {
        if t >= *a && t < *b { return (k, (t - a) / (b - a).max(0.01)); }
    }
    (7, 1.0)
}

fn render_frame(d: &Data, tex: &mut Texter, bg: &[u8], frame: usize) -> Vec<u8> {
    let t = frame as f32 / FPS;
    let (scene, lt) = scene_at(d, t);
    let mut cv = Canvas { px: bg.to_vec() };
    // title zone (fixed): rounded marker underline pill
    for (i, s) in TITLE.iter().enumerate() {
        tex.center(&mut cv, s, 540.0, 308.0 + i as f32 * 84.0, 70.0, INK, 0.0);
    }
    cv.rrect(540.0, 452.0, 215.0, 13.0, 13.0, YELLOW, 1.0);
    // central object (slide-in + gentle float)
    let slide = if lt < 0.07 { (1.0 - ease(lt / 0.07)) * 460.0 } else { 0.0 };
    let floaty = (t * 1.8).sin() * 10.0;
    obj_scene(&mut cv, scene, t, lt, slide, floaty);
    // counter scene 1
    if scene == 1 {
        let n = (lerp(0.0, 137.0, ease(clamp(lt * 1.6, 0.0, 1.0)))) as i32;
        tex.center(&mut cv, &format!("{} perbaikan", n), 540.0, 1132.0, 56.0, INK, 0.0);
    }
    // plate label: soft white pill, soft shadow, no hard outline
    let plate = PLATES[scene];
    let tw = tex.width(plate, 42.0, 0.0);
    let pw = tw / 2.0 + 44.0;
    cv.shadow_rrect(540.0, 1212.0, pw, 38.0, 38.0);
    cv.rrect(540.0, 1212.0, pw, 38.0, 38.0, WHITE, 1.0);
    tex.center(&mut cv, plate, 540.0, 1212.0, 42.0, INK, 0.0);
    // presenter zone
    let mv = if frame < d.mouth.len() { d.mouth[frame] } else { 0.0 };
    presenter(&mut cv, t, frame, scene, mv);
    // caption zone: dark rounded text, active keyword on soft marker pill
    let mut grp = None;
    for (a, b) in &d.groups {
        if d.words[*a].0 - 0.05 <= t && t <= d.words[*b].1 + 0.25 { grp = Some((*a, *b)); break; }
    }
    if let Some((a, b)) = grp {
        let toks: Vec<&str> = (a..=b).map(|k| d.words[k].3.as_str()).collect();
        let mut active = a;
        for k in a..=b { if d.words[k].0 <= t { active = k; } }
        // SAFE ZONE: fixed y=1362 (zone 1250-1420, above bottom 400px UI),
        // center x=470 (slightly left, clear of right 150px button column).
        let mut px = 72.0f32;
        let mut widths: Vec<f32> = toks.iter().map(|s| tex.width(s, px, 0.0)).collect();
        let mut total: f32 = widths.iter().sum::<f32>() + 24.0 * (toks.len() - 1) as f32;
        while total > 790.0 && px > 54.0 {
            px -= 4.0;
            widths = toks.iter().map(|s| tex.width(s, px, 0.0)).collect();
            total = widths.iter().sum::<f32>() + 24.0 * (toks.len() - 1) as f32;
        }
        let cx = 470.0f32;
        let cy = 1362.0f32;
        let mut x = cx - total / 2.0;
        for (k, tok) in toks.iter().enumerate() {
            if a + k == active {
                cv.rrect(x + widths[k] / 2.0, cy, widths[k] / 2.0 + 18.0, px * 0.72, px * 0.72,
                         if scene % 2 == 0 { PINK } else { YELLOW }, 1.0);
            }
            tex.left(&mut cv, tok, x, cy, px, INK, 0.0);
            x += widths[k] + 24.0;
        }
    }
    cv.px
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let base = args.get(1).cloned().unwrap_or_else(|| ".".to_string());
    let d = load_data(&format!("{}/audio/timings.txt", base));
    let font_path = std::env::var("FONT_PATH")
        .unwrap_or_else(|_| "/usr/share/fonts/truetype/poppins/Poppins-ExtraBold.ttf".to_string());
    let font_bytes = std::fs::read(&font_path)
        .unwrap_or_else(|e| panic!("font {}: {}", font_path, e));
    let font = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default())
        .expect("parse font");
    let mut tex = Texter { font, cache: HashMap::new() };
    let bg = paper_bg();
    let total = (d.dur * FPS) as usize;
    eprintln!("frames {} dur {:.2} font {}", total, d.dur, font_path);

    // pipe rawvideo + narration into ffmpeg
    let out = format!("{}/PIXEL_TEST_1080x1920.mp4", base);
    let mut ff = Command::new("ffmpeg")
        .args(["-y", "-v", "error",
               "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", &format!("{}x{}", W, H), "-r", "30", "-i", "-",
               "-i", &format!("{}/audio/vo.wav", base),
               "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18",
               "-preset", "medium", "-c:a", "aac", "-b:a", "160k",
               "-shortest", &out])
        .stdin(Stdio::piped())
        .spawn().expect("spawn ffmpeg");
    let mut stdin = ff.stdin.take().unwrap();
    for frame in 0..total {
        let px = render_frame(&d, &mut tex, &bg, frame);
        stdin.write_all(&px).expect("pipe frame");
        if frame % 300 == 0 { eprintln!("{}/{}", frame, total); }
    }
    drop(stdin);
    let status = ff.wait().expect("ffmpeg wait");
    assert!(status.success(), "ffmpeg failed");
    eprintln!("done {}", out);
}
