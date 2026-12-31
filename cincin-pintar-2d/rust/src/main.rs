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
const PAPER: Col = (251, 247, 236);
const GRID: Col = (233, 228, 214);
const MARGIN: Col = (246, 190, 198);
const PINK: Col = (244, 164, 184);
const YELLOW: Col = (255, 238, 170);
const CORAL: Col = (238, 92, 104);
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

struct Canvas { px: Vec<u8>, tr: Option<(f32, f32, f32, f32, f32)> }
impl Canvas {
    fn new() -> Self { Canvas { px: vec![0; (W * H * 3) as usize], tr: None } }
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
        let (bbox, tr) = match self.tr {
            Some((sc, scx, scy, dcx, dcy)) => (
                (dcx + (bbox.0 - scx) * sc, dcy + (bbox.1 - scy) * sc,
                 dcx + (bbox.2 - scx) * sc, dcy + (bbox.3 - scy) * sc),
                Some((sc, scx, scy, dcx, dcy))),
            None => (bbox, None),
        };
        let x0 = bbox.0.floor() as i32; let y0 = bbox.1.floor() as i32;
        let x1 = bbox.2.ceil() as i32; let y1 = bbox.3.ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = match tr {
                    Some((sc, scx, scy, dcx, dcy)) =>
                        f(scx + (x as f32 + 0.5 - dcx) / sc,
                          scy + (y as f32 + 0.5 - dcy) / sc) * sc,
                    None => f(x as f32 + 0.5, y as f32 + 0.5),
                };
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
        let blur = 16.0;
        let (cx, cy) = (cx, cy + 16.0);
        let r = r.min(hw).min(hh);
        self.sdf((cx - hw - blur, cy - hh - blur, cx + hw + blur, cy + hh + blur),
                 (150, 140, 125), 0.16, |x, y| {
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
    let mut scenes: Vec<(f32, f32)> = (0..12).map(|li| {
        let ws: Vec<_> = words.iter().filter(|w| w.2 == li).collect();
        if ws.is_empty() { (li as f32 * 7.0, li as f32 * 7.0 + 6.0) }
        else { (ws[0].0, ws[ws.len() - 1].1) }
    }).collect();
    scenes[0].0 = 0.0;
    // hold previous scene through the narration gap; switch just before speech
    for k in 1..12 {
        scenes[k].0 = (scenes[k].0 - 0.2).max(scenes[k - 1].0 + 0.5);
        scenes[k - 1].1 = scenes[k].0;
    }
    scenes[11].1 = dur;
    Data { words, mouth, dur, scenes, groups }
}

const TITLE: [&str; 2] = ["TEKNOLOGI BARU", "CINCIN PINTAR"];
const PLATES: [&str; 12] = ["cincin bisa apa?","cincin pintar","tiga sensor","siang malam","laporan tidur","2 gram 7 hari","follow dulu","bukan alat dokter","periksa ke dokter","data pribadi","aplikasi resmi","follow me!"];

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


fn firework(cv: &mut Canvas, cx: f32, cy: f32, t: f32, c: Col) {
    for k in 0..12 {
        let a = k as f32 * std::f32::consts::PI / 6.0;
        let r1 = 40.0 + (t * 90.0) % 130.0;
        cv.capsule(cx + a.cos() * r1 * 0.55, cy + a.sin() * r1 * 0.55,
                   cx + a.cos() * r1, cy + a.sin() * r1, 7.0, c, 0.95);
        cv.circle(cx + a.cos() * (r1 + 18.0), cy + a.sin() * (r1 + 18.0), 9.0, c, 0.95);
    }
    cv.circle(cx, cy, 12.0, GOLD, 1.0);
}
fn lock(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col) {
    cv.sdf((cx - s * 0.62, cy - s * 1.25, cx + s * 0.62, cy - s * 0.1), INK, 1.0, |x, y| {
        let d = ((x - cx) * (x - cx) + (y - (cy - s * 0.35)) * (y - (cy - s * 0.35))).sqrt();
        (d - s * 0.42).abs() - s * 0.13
    });
    cv.shadow_rrect(cx, cy + s * 0.35, s * 0.72, s * 0.62, 36.0);
    cv.rrect(cx, cy + s * 0.35, s * 0.72, s * 0.62, 36.0, c, 1.0);
    cv.circle(cx, cy + s * 0.22, s * 0.17, WHITE, 1.0);
    cv.rrect(cx, cy + s * 0.48, s * 0.09, s * 0.22, 12.0, WHITE, 1.0);
}
fn gift(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col, ribbon: Col) {
    cv.shadow_rrect(cx, cy + s * 0.3, s * 0.85, s * 0.68, 30.0);
    cv.rrect(cx, cy + s * 0.3, s * 0.85, s * 0.68, 30.0, c, 1.0);
    cv.rrect(cx, cy - s * 0.42, s * 0.95, s * 0.3, 26.0, c, 1.0);
    cv.rrect(cx, cy + s * 0.12, s * 0.16, s * 0.86, 10.0, ribbon, 1.0);
    cv.ellipse(cx - s * 0.34, cy - s * 0.92, s * 0.36, s * 0.24, ribbon, 1.0);
    cv.ellipse(cx + s * 0.34, cy - s * 0.92, s * 0.36, s * 0.24, ribbon, 1.0);
    cv.circle(cx, cy - s * 0.78, s * 0.16, ribbon, 1.0);
}
fn warn_tri(cv: &mut Canvas, cx: f32, cy: f32, s: f32) {
    cv.poly(&[(cx, cy - s), (cx + s * 0.95, cy + s * 0.75), (cx - s * 0.95, cy + s * 0.75)], GOLD, 1.0);
    cv.rrect(cx, cy + s * 0.05, s * 0.11, s * 0.38, s * 0.11, INK, 1.0);
    cv.circle(cx, cy + s * 0.55, s * 0.12, INK, 1.0);
}
fn file_card(cv: &mut Canvas, cx: f32, cy: f32, c: Col, bad: bool) {
    cv.shadow_rrect(cx, cy, 120.0, 150.0, 30.0);
    cv.rrect(cx, cy, 120.0, 150.0, 30.0, WHITE, 1.0);
    cv.poly(&[(cx + 55.0, cy - 150.0), (cx + 120.0, cy - 85.0), (cx + 55.0, cy - 85.0)], (225, 232, 242), 1.0);
    cv.rrect(cx, cy + 55.0, 88.0, 42.0, 20.0, c, 1.0);
    if bad {
        cv.capsule(cx - 55.0, cy - 95.0, cx + 55.0, cy + 5.0, 14.0, RED, 1.0);
        cv.capsule(cx + 55.0, cy - 95.0, cx - 55.0, cy + 5.0, 14.0, RED, 1.0);
    }
}
fn chat_bubble(cv: &mut Canvas, cx: f32, cy: f32, hw: f32, c: Col) {
    cv.shadow_rrect(cx, cy, hw, 62.0, 42.0);
    cv.rrect(cx, cy, hw, 62.0, 42.0, c, 1.0);
    cv.poly(&[(cx - hw + 40.0, cy + 45.0), (cx - hw + 95.0, cy + 45.0), (cx - hw + 35.0, cy + 105.0)], c, 1.0);
}

fn face(cv: &mut Canvas, cx: f32, cy: f32, s: f32, skin: Col, fake: bool) {
    cv.circle(cx, cy, s, skin, 1.0);
    cv.ellipse(cx, cy - s * 0.72, s * 0.95, s * 0.5, DARK, 1.0);
    cv.circle(cx - s * 0.36, cy - s * 0.08, s * 0.09, INK, 1.0);
    cv.circle(cx + s * 0.36, cy - s * 0.08, s * 0.09, INK, 1.0);
    if fake {
        cv.capsule(cx - s * 0.32, cy + s * 0.48, cx + s * 0.05, cy + s * 0.38, s * 0.07, INK, 1.0);
        cv.capsule(cx + s * 0.05, cy + s * 0.38, cx + s * 0.34, cy + s * 0.55, s * 0.07, INK, 1.0);
        for i in 0..4 {
            cv.rrect(cx - s * 0.8 + i as f32 * s * 0.45, cy - s * 0.35 + (i % 2) as f32 * s * 0.5,
                     s * 0.18, s * 0.06, 4.0, SKY, 0.75);
        }
    } else {
        cv.capsule(cx - s * 0.3, cy + s * 0.42, cx, cy + s * 0.55, s * 0.07, INK, 1.0);
        cv.capsule(cx, cy + s * 0.55, cx + s * 0.3, cy + s * 0.42, s * 0.07, INK, 1.0);
    }
    cv.circle(cx - s * 0.62, cy + s * 0.3, s * 0.16, PINK, 0.8);
    cv.circle(cx + s * 0.62, cy + s * 0.3, s * 0.16, PINK, 0.8);
}

fn wifi_icon(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col, t: f32) {
    for i in 0..3 {
        let r = s * (0.45 + i as f32 * 0.42);
        let alpha = if ((t * 2.0) as i32 % 3) == i { 1.0 } else { 0.55 };
        cv.sdf((cx - r - 16.0, cy - r - 16.0, cx + r + 16.0, cy + 20.0), c, alpha, |x, y| {
            if y > cy { return 100.0; }
            let d = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
            (d - r).abs() - s * 0.13
        });
    }
    cv.circle(cx, cy + s * 0.12, s * 0.17, c, 1.0);
}
fn cup(cv: &mut Canvas, cx: f32, cy: f32, s: f32) {
    cv.shadow_rrect(cx, cy, s * 0.85, s * 0.72, 34.0);
    cv.rrect(cx, cy, s * 0.85, s * 0.72, 34.0, WHITE, 1.0);
    cv.sdf((cx + s * 0.7, cy - s * 0.55, cx + s * 1.45, cy + s * 0.55), CORAL, 1.0, |x, y| {
        let d = ((x - (cx + s * 0.95)) * (x - (cx + s * 0.95)) + (y - cy) * (y - cy)).sqrt();
        (d - s * 0.42).abs() - s * 0.13
    });
    cv.rrect(cx, cy - s * 0.72, s * 0.95, s * 0.2, 22.0, CORAL, 1.0);
    heart(cv, cx, cy + s * 0.05, s * 0.34, CORAL);
}
fn eye(cv: &mut Canvas, cx: f32, cy: f32, s: f32) {
    cv.ellipse(cx, cy, s, s * 0.58, WHITE, 1.0);
    cv.circle(cx, cy, s * 0.42, SKY, 1.0);
    cv.circle(cx, cy, s * 0.2, INK, 1.0);
    cv.circle(cx + s * 0.1, cy - s * 0.12, s * 0.07, WHITE, 1.0);
}

fn qr_code(cv: &mut Canvas, cx: f32, cy: f32, s: f32, dark: Col, seed: u32) {
    cv.shadow_rrect(cx, cy, s, s, 34.0);
    cv.rrect(cx, cy, s, s, 34.0, WHITE, 1.0);
    let n = 11i32;
    let cell = (s * 1.62) / n as f32;
    let x0 = cx - cell * n as f32 / 2.0;
    let y0 = cy - cell * n as f32 / 2.0;
    let finder = |cv: &mut Canvas, fx: i32, fy: i32| {
        cv.rrect(x0 + (fx as f32 + 1.5) * cell, y0 + (fy as f32 + 1.5) * cell,
                 cell * 1.5, cell * 1.5, 8.0, dark, 1.0);
        cv.rrect(x0 + (fx as f32 + 1.5) * cell, y0 + (fy as f32 + 1.5) * cell,
                 cell * 0.95, cell * 0.95, 6.0, WHITE, 1.0);
        cv.rrect(x0 + (fx as f32 + 1.5) * cell, y0 + (fy as f32 + 1.5) * cell,
                 cell * 0.5, cell * 0.5, 4.0, dark, 1.0);
    };
    for gy in 0..n { for gx in 0..n {
        if (gx < 3 && gy < 3) || (gx > n - 4 && gy < 3) || (gx < 3 && gy > n - 4) { continue; }
        let h = (gx as u32).wrapping_mul(73856093) ^ (gy as u32).wrapping_mul(19349663) ^ seed;
        if h % 100 < 42 {
            cv.rrect(x0 + (gx as f32 + 0.5) * cell, y0 + (gy as f32 + 0.5) * cell,
                     cell * 0.46, cell * 0.46, 3.0, dark, 1.0);
        }
    }}
    finder(cv, 0, 0); finder(cv, n - 3, 0); finder(cv, 0, n - 3);
}
fn coin(cv: &mut Canvas, cx: f32, cy: f32, r: f32) {
    cv.circle(cx, cy, r, GOLD, 1.0);
    cv.circle(cx, cy, r * 0.74, (255, 222, 130), 1.0);
    cv.rrect(cx, cy, r * 0.12, r * 0.42, r * 0.12, (205, 150, 40), 1.0);
}
fn storefront(cv: &mut Canvas, cx: f32, cy: f32, s: f32) {
    cv.shadow_rrect(cx, cy + s * 0.25, s, s * 0.78, 36.0);
    cv.rrect(cx, cy + s * 0.25, s, s * 0.78, 36.0, WHITE, 1.0);
    for i in 0..5 {
        let x = cx - s * 0.8 + i as f32 * s * 0.4;
        cv.rrect(x, cy - s * 0.62, s * 0.21, s * 0.34, 18.0,
                 if i % 2 == 0 { CORAL } else { WHITE }, 1.0);
    }
    cv.rrect(cx - s * 0.42, cy + s * 0.42, s * 0.4, s * 0.6, 22.0, SKY, 1.0);
    cv.rrect(cx + s * 0.45, cy + s * 0.5, s * 0.34, s * 0.52, 22.0, (190, 222, 250), 1.0);
}
fn arrow(cv: &mut Canvas, x1: f32, y1: f32, x2: f32, y2: f32, c: Col) {
    cv.capsule(x1, y1, x2, y2, 17.0, c, 1.0);
    let a = (y2 - y1).atan2(x2 - x1);
    for da in [2.65f32, -2.65] {
        cv.capsule(x2, y2, x2 + (a + da).cos() * 72.0, y2 + (a + da).sin() * 72.0, 17.0, c, 1.0);
    }
}
fn magnifier(cv: &mut Canvas, cx: f32, cy: f32, r: f32) {
    cv.sdf((cx - r - 20.0, cy - r - 20.0, cx + r + 20.0, cy + r + 20.0), CORAL, 1.0, |x, y| {
        let d = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
        (d - r).abs() - 17.0
    });
    cv.capsule(cx + r * 0.72, cy + r * 0.72, cx + r * 1.45, cy + r * 1.45, 24.0, CORAL, 1.0);
}


fn bank_building(cv: &mut Canvas, cx: f32, cy: f32, s: f32) {
    cv.poly(&[(cx - s * 1.05, cy - s * 0.55), (cx, cy - s * 1.15), (cx + s * 1.05, cy - s * 0.55)], CORAL, 1.0);
    cv.rrect(cx, cy - s * 0.42, s * 1.0, s * 0.14, 14.0, GOLD, 1.0);
    for i in 0..4 {
        let x = cx - s * 0.72 + i as f32 * s * 0.48;
        cv.rrect(x, cy + s * 0.28, s * 0.15, s * 0.62, 16.0, WHITE, 1.0);
    }
    cv.rrect(cx, cy + s * 0.98, s * 1.05, s * 0.16, 14.0, (190, 222, 250), 1.0);
    coin(cv, cx, cy - s * 0.78, s * 0.2);
}
fn key_icon(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col) {
    cv.sdf((cx - s * 1.1, cy - s * 0.62, cx - s * 0.05, cy + s * 0.62), c, 1.0, |x, y| {
        let d = ((x - (cx - s * 0.58)) * (x - (cx - s * 0.58)) + (y - cy) * (y - cy)).sqrt();
        (d - s * 0.42).abs() - s * 0.17
    });
    cv.capsule(cx - s * 0.2, cy, cx + s * 0.95, cy, s * 0.16, c, 1.0);
    cv.capsule(cx + s * 0.55, cy, cx + s * 0.55, cy + s * 0.42, s * 0.14, c, 1.0);
    cv.capsule(cx + s * 0.95, cy, cx + s * 0.95, cy + s * 0.52, s * 0.14, c, 1.0);
}
fn handset(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col, flip: bool) {
    let dir = if flip { -1.0 } else { 1.0 };
    cv.capsule(cx - s * 0.85, cy + dir * s * 0.25, cx, cy - dir * s * 0.15, s * 0.3, c, 1.0);
    cv.capsule(cx, cy - dir * s * 0.15, cx + s * 0.85, cy + dir * s * 0.25, s * 0.3, c, 1.0);
    cv.rrect(cx - s * 0.85, cy + dir * s * 0.42, s * 0.3, s * 0.34, 20.0, c, 1.0);
    cv.rrect(cx + s * 0.85, cy + dir * s * 0.42, s * 0.3, s * 0.34, 20.0, c, 1.0);
}
fn id_card(cv: &mut Canvas, cx: f32, cy: f32, c: Col) {
    cv.shadow_rrect(cx, cy, 240.0, 150.0, 36.0);
    cv.rrect(cx, cy, 240.0, 150.0, 36.0, c, 1.0);
    cv.rrect(cx, cy - 95.0, 240.0, 42.0, 20.0, INK, 1.0);
    cv.rrect(cx - 120.0, cy + 55.0, 95.0, 20.0, 10.0, WHITE, 1.0);
    cv.rrect(cx + 90.0, cy + 55.0, 95.0, 20.0, 10.0, GOLD, 1.0);
    coin(cv, cx + 150.0, cy - 15.0, 46.0);
}


fn bell(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col, t: f32) {
    let sway = (t * 6.0).sin() * s * 0.08;
    cv.circle(cx, cy - s * 0.78, s * 0.18, c, 1.0);
    cv.ellipse(cx + sway, cy - s * 0.1, s * 0.72, s * 0.85, c, 1.0);
    cv.rrect(cx + sway, cy + s * 0.62, s * 0.95, s * 0.22, s * 0.22, c, 1.0);
    cv.circle(cx + sway, cy + s * 1.02, s * 0.24, GOLD, 1.0);
}

fn obj_scene(cv: &mut Canvas, scene: usize, t: f32, lt: f32, ox: f32, oy: f32) {
    let (cx, cy) = (540.0 + ox, 860.0 + oy);
    match scene {
        0 => { // SMS claiming bank/package/aid: phone + bubble + warn
            phone(cv, cx - 190.0, cy, 185.0, 330.0, WHITE);
            chat_bubble(cv, cx - 190.0, cy - 170.0, 130.0, (214, 234, 252));
            bank_building(cv, cx - 190.0, cy - 175.0, 62.0);
            cv.rrect(cx - 190.0, cy + 10.0, 115.0, 24.0, 12.0, (200, 210, 226), 1.0);
            cv.rrect(cx - 190.0, cy + 80.0, 90.0, 24.0, 12.0, (200, 210, 226), 1.0);
            gift(cv, cx + 270.0, cy - 190.0 + (t * 2.2).sin() * 10.0, 110.0, GOLD, CORAL);
            coin(cv, cx + 270.0, cy + 80.0 + (t * 2.6).sin() * 12.0, 72.0);
            warn_tri(cv, cx + 270.0, cy + 290.0, 78.0);
            sparkle(cv, cx + 390.0, cy - 330.0, 22.0, GOLD);
        }
        1 => { // sender name can be faked: official vs lookalike cards
            cv.shadow_rrect(cx, cy - 210.0, 360.0, 105.0, 40.0);
            cv.rrect(cx, cy - 210.0, 360.0, 105.0, 40.0, (214, 245, 226), 1.0);
            cv.circle(cx - 265.0, cy - 210.0, 58.0, (110, 200, 155), 1.0);
            check(cv, cx - 265.0, cy - 210.0, 42.0, WHITE);
            cv.rrect(cx + 40.0, cy - 245.0, 210.0, 26.0, 13.0, (150, 205, 175), 1.0);
            cv.rrect(cx + 40.0, cy - 175.0, 150.0, 26.0, 13.0, (180, 225, 200), 1.0);
            cv.shadow_rrect(cx, cy + 90.0, 360.0, 105.0, 40.0);
            cv.rrect(cx, cy + 90.0, 360.0, 105.0, 40.0, (252, 222, 222), 1.0);
            cv.circle(cx - 265.0, cy + 90.0, 58.0, CORAL, 1.0);
            cv.capsule(cx - 292.0, cy + 63.0, cx - 238.0, cy + 117.0, 15.0, WHITE, 1.0);
            cv.capsule(cx - 238.0, cy + 63.0, cx - 292.0, cy + 117.0, 15.0, WHITE, 1.0);
            cv.rrect(cx + 40.0, cy + 55.0, 210.0, 26.0, 13.0, (238, 170, 170), 1.0);
            cv.rrect(cx + 40.0, cy + 125.0, 150.0, 26.0, 13.0, (245, 195, 195), 1.0);
            face(cv, cx + 300.0, cy + 320.0, 88.0, (255, 214, 178), true);
            warn_tri(cv, cx - 300.0, cy + 320.0, 62.0);
        }
        2 => { // step 1: check sender number, magnifier over phone
            phone(cv, cx - 170.0, cy, 185.0, 330.0, WHITE);
            cv.circle(cx - 170.0, cy - 190.0, 72.0, SKY, 1.0);
            face(cv, cx - 170.0, cy - 190.0, 52.0, (255, 224, 196), false);
            for i in 0..3 {
                cv.rrect(cx - 170.0, cy - 40.0 + i as f32 * 85.0, 115.0 - i as f32 * 22.0, 26.0, 13.0,
                         (200, 210, 226), 1.0);
            }
            magnifier(cv, cx + 240.0, cy - 80.0 + (t * 2.0).sin() * 10.0, 140.0);
            eye(cv, cx + 240.0, cy - 80.0 + (t * 2.0).sin() * 10.0, 82.0);
            cv.circle(cx + 300.0, cy + 240.0, 84.0, GOLD, 1.0);
            warn_tri(cv, cx + 300.0, cy + 240.0, 52.0);
        }
        3 => { // official number vs ordinary mobile / lookalike name
            id_card(cv, cx - 40.0, cy - 230.0, (165, 228, 195));
            cv.circle(cx + 300.0, cy - 230.0, 62.0, (110, 200, 155), 1.0);
            check(cv, cx + 300.0, cy - 230.0, 44.0, WHITE);
            phone(cv, cx - 260.0, cy + 170.0, 120.0, 215.0, (252, 238, 238));
            face(cv, cx - 260.0, cy + 90.0, 62.0, (255, 214, 178), true);
            cv.rrect(cx - 260.0, cy + 235.0, 78.0, 22.0, 11.0, (238, 170, 170), 1.0);
            cv.capsule(cx - 350.0, cy + 40.0, cx - 170.0, cy + 300.0, 16.0, CORAL, 1.0);
            cv.capsule(cx - 170.0, cy + 40.0, cx - 350.0, cy + 300.0, 16.0, CORAL, 1.0);
            magnifier(cv, cx + 240.0, cy + 150.0 + (t * 2.0).sin() * 10.0, 115.0);
            cv.rrect(cx + 240.0, cy + 150.0 + (t * 2.0).sin() * 10.0, 62.0, 24.0, 12.0, CORAL, 1.0);
        }
        4 => { // step 2: do not click link in SMS
            phone(cv, cx - 170.0, cy, 185.0, 330.0, WHITE);
            cv.sdf((cx - 330.0, cy - 230.0, cx - 90.0, cy - 60.0), SKY, 1.0, |x, y| {
                let d = ((x - (cx - 245.0)) * (x - (cx - 245.0)) + (y - (cy - 145.0)) * (y - (cy - 145.0))).sqrt();
                (d - 62.0).abs() - 24.0
            });
            cv.sdf((cx - 250.0, cy - 230.0, cx - 10.0, cy - 60.0), CORAL, 1.0, |x, y| {
                let d = ((x - (cx - 135.0)) * (x - (cx - 135.0)) + (y - (cy - 145.0)) * (y - (cy - 145.0))).sqrt();
                (d - 62.0).abs() - 24.0
            });
            cv.capsule(cx - 300.0, cy - 260.0, cx - 40.0, cy - 30.0, 17.0, CORAL, 1.0);
            cv.capsule(cx - 40.0, cy - 260.0, cx - 300.0, cy - 30.0, 17.0, CORAL, 1.0);
            cv.rrect(cx - 170.0, cy + 90.0, 115.0, 48.0, 24.0, (252, 222, 222), 1.0);
            cv.rrect(cx - 170.0, cy + 200.0, 90.0, 24.0, 12.0, (200, 210, 226), 1.0);
            shield(cv, cx + 270.0, cy - 60.0 + (t * 1.8).sin() * 8.0, 165.0, (110, 200, 155), (165, 228, 195));
            check(cv, cx + 270.0, cy - 60.0, 72.0, WHITE);
            warn_tri(cv, cx + 270.0, cy + 260.0, 68.0);
        }
        5 => { // step 3: real institution never asks PIN/OTP/fee transfer
            lock(cv, cx - 220.0, cy - 80.0 + (t * 1.8).sin() * 8.0, 180.0, GOLD);
            for i in 0..4 {
                cv.circle(cx - 355.0 + i as f32 * 90.0, cy + 260.0, 30.0, INK, 1.0);
            }
            chat_bubble(cv, cx + 250.0, cy - 220.0, 170.0, (214, 234, 252));
            key_icon(cv, cx + 250.0, cy - 225.0, 95.0, CORAL);
            cv.capsule(cx + 140.0, cy - 330.0, cx + 360.0, cy - 110.0, 17.0, CORAL, 1.0);
            cv.capsule(cx + 360.0, cy - 330.0, cx + 140.0, cy - 110.0, 17.0, CORAL, 1.0);
            coin(cv, cx + 250.0, cy + 90.0 + (t * 2.6).sin() * 10.0, 78.0);
            cv.capsule(cx + 185.0, cy + 25.0, cx + 315.0, cy + 155.0, 16.0, CORAL, 1.0);
            cv.capsule(cx + 315.0, cy + 25.0, cx + 185.0, cy + 155.0, 16.0, CORAL, 1.0);
            bank_building(cv, cx + 250.0, cy + 310.0, 92.0);
        }
        6 => { // step 4: verify via official app / official number
            phone(cv, cx - 200.0, cy, 175.0, 320.0, (238, 243, 252));
            shield(cv, cx - 200.0, cy - 90.0 + (t * 1.8).sin() * 7.0, 118.0, (110, 200, 155), (165, 228, 195));
            check(cv, cx - 200.0, cy - 90.0, 54.0, WHITE);
            cv.rrect(cx - 200.0, cy + 130.0, 105.0, 26.0, 13.0, (170, 205, 235), 1.0);
            cv.rrect(cx - 200.0, cy + 195.0, 80.0, 26.0, 13.0, (195, 220, 245), 1.0);
            bank_building(cv, cx + 260.0, cy - 150.0, 150.0);
            handset(cv, cx + 260.0, cy + 170.0 + (t * 3.0).sin() * 8.0, 130.0, (110, 200, 155), false);
            cv.circle(cx + 340.0, cy + 300.0, 66.0, (110, 200, 155), 1.0);
            check(cv, cx + 340.0, cy + 300.0, 46.0, WHITE);
        }
        7 => { // verdict
            shield(cv, cx, cy - 90.0 + (t * 1.8).sin() * 8.0, 250.0 + (t * 1.8).sin() * 6.0, (110, 200, 155), (165, 228, 195));
            check(cv, cx, cy - 90.0, 110.0, WHITE);
            cv.rrect(cx, cy + 300.0, 380.0, 56.0, 56.0, (185, 226, 180), 1.0);
            chat_bubble(cv, cx - 320.0, cy - 300.0, 110.0, (252, 222, 222));
            cv.capsule(cx - 365.0, cy - 345.0, cx - 275.0, cy - 255.0, 14.0, CORAL, 1.0);
            cv.capsule(cx - 275.0, cy - 345.0, cx - 365.0, cy - 255.0, 14.0, CORAL, 1.0);
            magnifier(cv, cx + 320.0, cy - 290.0 + (t * 2.0).sin() * 9.0, 88.0);
            heart(cv, cx - 340.0, cy + 140.0, 58.0, CORAL);
            heart(cv, cx + 340.0, cy + 140.0, 58.0, CORAL);
        }
        _ => { // closing FOLLOW ME
            cv.shadow_rrect(cx, cy + 120.0, 300.0, 92.0, 92.0);
            cv.rrect(cx, cy + 120.0, 300.0, 92.0, 92.0, CORAL, 1.0);
            cv.circle(cx - 185.0, cy + 120.0, 52.0, WHITE, 1.0);
            cv.capsule(cx - 185.0, cy + 88.0, cx - 185.0, cy + 152.0, 15.0, CORAL, 1.0);
            cv.capsule(cx - 217.0, cy + 120.0, cx - 153.0, cy + 120.0, 15.0, CORAL, 1.0);
            bell(cv, cx - 300.0, cy + 330.0, 95.0, GOLD, t);
            heart(cv, cx + 300.0, cy + 330.0 + (t * 2.8).sin() * 10.0, 78.0, CORAL);
            sparkle(cv, cx - 380.0, cy - 60.0, 22.0, GOLD);
            sparkle(cv, cx + 380.0, cy - 60.0, 22.0, GOLD);
            shield(cv, cx, cy - 180.0 + (t * 1.8).sin() * 8.0, 120.0, (110, 200, 155), (165, 228, 195));
            check(cv, cx, cy - 180.0, 54.0, WHITE);
        }
    }
    let _ = lt;
}


// ---------- stickman 2D presenter (previous style, visibly moving) ----------
fn stickman(cv: &mut Canvas, cx: f32, feet: f32, h: f32, t: f32, frame: usize,
            mouth_v: f32, shirt: Col, pose: i32, flip: f32) {
    // pose: 0 idle/talk, 1 point right, 2 wave, 3 warn (both hands up), 4 sleepy lean
    let bob = (t * 3.2).sin() * h * 0.012;
    let step = (t * 5.2).sin();
    let hip_y = feet - h * 0.46 + bob;
    let sh_y = feet - h * 0.78 + bob;
    let head_r = h * 0.145;
    let head_cy = sh_y - head_r * 1.08;
    let sway = (t * 2.1).sin() * h * 0.02;
    let hx = cx + sway;
    cv.ellipse(cx, feet + 10.0, h * 0.30, h * 0.028, (150, 140, 125), 0.35);
    let lw = h * 0.045; // limb half-width
    // legs stepping (feet alternate lift, grounded shadow stays)
    let lift_l = (step.max(0.0)) * h * 0.07;
    let lift_r = ((-step).max(0.0)) * h * 0.07;
    let knee_l = (cx - h * 0.10 + step * h * 0.05, (hip_y + feet) / 2.0 - lift_l * 0.4);
    let knee_r = (cx + h * 0.10 - step * h * 0.05, (hip_y + feet) / 2.0 - lift_r * 0.4);
    let foot_l = (cx - h * 0.13 + step * h * 0.09, feet - lift_l);
    let foot_r = (cx + h * 0.13 - step * h * 0.09, feet - lift_r);
    cv.capsule(cx, hip_y, knee_l.0, knee_l.1, lw, INK, 1.0);
    cv.capsule(knee_l.0, knee_l.1, foot_l.0, foot_l.1, lw, INK, 1.0);
    cv.capsule(cx, hip_y, knee_r.0, knee_r.1, lw, INK, 1.0);
    cv.capsule(knee_r.0, knee_r.1, foot_r.0, foot_r.1, lw, INK, 1.0);
    cv.capsule(foot_l.0 - h * 0.02, foot_l.1, foot_l.0 + h * 0.07, foot_l.1, lw * 0.9, CORAL, 1.0);
    cv.capsule(foot_r.0 - h * 0.02, foot_r.1, foot_r.0 + h * 0.07, foot_r.1, lw * 0.9, CORAL, 1.0);
    // torso (shirt thick capsule)
    cv.capsule(hx, sh_y, cx, hip_y, h * 0.075, shirt, 1.0);
    // arms by pose
    let gest = (t * 4.4).sin() * h * 0.05;
    let (hand_l, hand_r): ((f32,f32),(f32,f32)) = match pose {
        1 => ((cx - h*0.24, hip_y - h*0.05 + gest*0.5),
              (cx + flip * h*0.42, sh_y - h*0.06 + gest)),
        2 => ((cx - h*0.24, hip_y - h*0.02),
              (cx + h*0.30 + (t*7.0).sin()*h*0.06, head_cy - h*0.16)),
        3 => ((cx - h*0.34, sh_y - h*0.20 + gest*0.6),
              (cx + h*0.34, sh_y - h*0.20 - gest*0.6)),
        _ => ((cx - h*0.26, hip_y - h*0.10 + gest),
              (cx + h*0.26, hip_y - h*0.10 - gest)),
    };
    let elb_l = ((hx + hand_l.0)/2.0 - h*0.05, (sh_y + hand_l.1)/2.0 + h*0.06);
    let elb_r = ((hx + hand_r.0)/2.0 + h*0.05, (sh_y + hand_r.1)/2.0 + h*0.06);
    cv.capsule(hx, sh_y + h*0.03, elb_l.0, elb_l.1, lw, shirt, 1.0);
    cv.capsule(elb_l.0, elb_l.1, hand_l.0, hand_l.1, lw*0.85, INK, 1.0);
    cv.capsule(hx, sh_y + h*0.03, elb_r.0, elb_r.1, lw, shirt, 1.0);
    cv.capsule(elb_r.0, elb_r.1, hand_r.0, hand_r.1, lw*0.85, INK, 1.0);
    cv.circle(hand_l.0, hand_l.1, lw*1.15, (255, 224, 196), 1.0);
    cv.circle(hand_r.0, hand_r.1, lw*1.15, (255, 224, 196), 1.0);
    // head: white fill, ink outline, hair, eyes blink, mouth by narration
    cv.circle(hx, head_cy, head_r, WHITE, 1.0);
    cv.sdf((hx-head_r-16.0, head_cy-head_r-16.0, hx+head_r+16.0, head_cy+head_r+16.0), INK, 1.0, |x,y| {
        let d = ((x-hx)*(x-hx)+(y-head_cy)*(y-head_cy)).sqrt();
        (d - head_r).abs() - h*0.016
    });
    cv.ellipse(hx, head_cy - head_r*0.78, head_r*0.82, head_r*0.42, INK, 1.0);
    cv.circle(hx - head_r*0.85, head_cy + head_r*0.1, head_r*0.18, (255,224,196), 1.0);
    cv.circle(hx + head_r*0.85, head_cy + head_r*0.1, head_r*0.18, (255,224,196), 1.0);
    if frame % 105 < 3 {
        cv.capsule(hx-head_r*0.48, head_cy, hx-head_r*0.20, head_cy, h*0.012, INK, 1.0);
        cv.capsule(hx+head_r*0.20, head_cy, hx+head_r*0.48, head_cy, h*0.012, INK, 1.0);
    } else {
        cv.circle(hx - head_r*0.34, head_cy - head_r*0.05, head_r*0.11, INK, 1.0);
        cv.circle(hx + head_r*0.34, head_cy - head_r*0.05, head_r*0.11, INK, 1.0);
    }
    cv.circle(hx - head_r*0.58, head_cy + head_r*0.38, head_r*0.17, PINK, 0.75);
    cv.circle(hx + head_r*0.58, head_cy + head_r*0.38, head_r*0.17, PINK, 0.75);
    if mouth_v > 0.08 {
        let mh = head_r * (0.10 + mouth_v * 0.30);
        cv.ellipse(hx, head_cy + head_r*0.48, head_r*0.24, mh, (170, 70, 85), 1.0);
        cv.ellipse(hx, head_cy + head_r*0.48 + mh*0.35, head_r*0.15, mh*0.45, (230, 130, 140), 1.0);
    } else {
        cv.capsule(hx-head_r*0.26, head_cy+head_r*0.50, hx, head_cy+head_r*0.60, h*0.013, INK, 1.0);
        cv.capsule(hx, head_cy+head_r*0.60, hx+head_r*0.26, head_cy+head_r*0.50, h*0.013, INK, 1.0);
    }
}
fn presenter(cv: &mut Canvas, t: f32, frame: usize, scene: usize, mouth_v: f32) {
    let pose = match scene { 0 => 0, 6 | 11 => 2, 7 | 9 | 10 => 3, _ => 1 };
    let walk_x = 320.0 + (t * 0.55).sin() * 36.0;
    stickman(cv, walk_x, 1035.0, 560.0, t, frame, mouth_v, (62, 66, 84), pose, 1.0);
    // smart ring on pointing hand (small gold ring)
    if scene != 0 {
        let gest = (t * 4.4).sin() * 28.0;
        let (rx, ry) = if pose == 2 { (walk_x + 168.0 + (t*7.0).sin()*34.0, 1035.0 - 560.0*0.78 - 81.0 - 90.0) }
                       else if pose == 3 { (walk_x + 190.0, 1035.0 - 560.0*0.78 - 112.0 - gest*0.6) }
                       else { (walk_x + 235.0, 1035.0 - 560.0*0.78 - 34.0 + gest) };
        cv.sdf((rx-30.0, ry-30.0, rx+30.0, ry+30.0), GOLD, 1.0, |x,y| {
            let d = ((x-rx)*(x-rx)+(y-ry)*(y-ry)).sqrt();
            (d - 20.0).abs() - 7.0
        });
        sparkle(cv, rx + 34.0, ry - 30.0, 13.0, GOLD);
    }
}
fn questioner(cv: &mut Canvas, tex: &mut Texter, t: f32, frame: usize, mouth_v: f32, active: bool) {
    let pose = if active { 1 } else { 0 };
    stickman(cv, 880.0, 1035.0, 430.0, t + 1.3, frame, if active { mouth_v } else { 0.0 },
             (90, 140, 190), pose, -1.0);
    if active {
        let bob = (t * 3.0).sin() * 8.0;
        cv.circle(880.0, 500.0 + bob, 46.0, GOLD, 1.0);
        cv.poly(&[(900.0, 532.0 + bob), (932.0, 526.0 + bob), (916.0, 562.0 + bob)], GOLD, 1.0);
        tex.center(cv, "?", 880.0, 500.0 + bob, 64.0, INK, 0.0);
    }
}

// ---------- 2D room: tech store, ring etalase, health screen ----------
fn mini_ring(cv: &mut Canvas, cx: f32, cy: f32, r: f32, c: Col) {
    cv.sdf((cx-r-14.0, cy-r-14.0, cx+r+14.0, cy+r+14.0), c, 1.0, |x,y| {
        let d = ((x-cx)*(x-cx)+(y-cy)*(y-cy)).sqrt();
        (d - r).abs() - r*0.34
    });
    cv.circle(cx, cy - r, r*0.20, WHITE, 0.9);
}
fn room(cv: &mut Canvas, tex: &mut Texter, scene: usize, t: f32) {
    // wall + floor (flowing: lamps sway, poster glow pulses, screen animates)
    cv.rrect(540.0, 660.0, 540.0, 380.0, 4.0, (238, 244, 248), 1.0);
    cv.rrect(540.0, 1010.0, 540.0, 55.0, 4.0, (222, 205, 180), 1.0);
    for i in 0..9 {
        let x = 60.0 + i as f32 * 120.0 - ((t * 18.0) % 120.0);
        cv.capsule(x, 1062.0, x + 55.0, 1062.0, 3.0, (198, 178, 150), 0.8);
    }
    // hanging lamps swaying
    for (lx, ph) in [(210.0f32, 0.0f32), (540.0, 2.1), (870.0, 4.2)] {
        let sway = (t * 1.4 + ph).sin() * 14.0;
        cv.capsule(lx, 285.0, lx + sway, 345.0, 4.0, INK, 0.8);
        cv.poly(&[(lx+sway-42.0, 385.0), (lx+sway+42.0, 385.0), (lx+sway+18.0, 340.0), (lx+sway-18.0, 340.0)], GOLD, 1.0);
        cv.circle(lx + sway, 392.0, 15.0, (255, 240, 190), 1.0);
        cv.circle(lx + sway, 410.0, 52.0, (255, 240, 190), 0.22);
    }
    // etalase shelves left & right back wall with ring rows (behind characters)
    for (ex, flip) in [(150.0f32, 1.0f32), (930.0, -1.0)] {
        let _ = flip;
        cv.shadow_rrect(ex, 640.0, 105.0, 250.0, 26.0);
        cv.rrect(ex, 640.0, 105.0, 250.0, 26.0, WHITE, 0.92);
        cv.rrect(ex, 640.0, 88.0, 232.0, 20.0, (214, 234, 252), 0.85);
        for row in 0..3 {
            let sy = 520.0 + row as f32 * 130.0;
            cv.rrect(ex, sy + 52.0, 88.0, 8.0, 8.0, (170, 150, 125), 1.0);
            for col in 0..2 {
                let rx = ex - 42.0 + col as f32 * 84.0;
                let bob = (t * 2.0 + row as f32 + col as f32 * 1.7).sin() * 4.0;
                let c = [GOLD, (190,195,210), (240,180,150)][(row + col) % 3];
                mini_ring(cv, rx, sy + bob, 27.0, c);
            }
        }
        tex.center(cv, "CINCIN", ex, 425.0, 30.0, INK, 1.0);
    }
    // health report screen center-back
    let pulse = 1.0 + (t * 2.4).sin() * 0.012;
    cv.shadow_rrect(620.0, 520.0, 205.0 * pulse, 150.0, 30.0);
    cv.rrect(620.0, 520.0, 205.0 * pulse, 150.0, 30.0, DARK, 1.0);
    cv.rrect(620.0, 520.0, 188.0 * pulse, 133.0, 24.0, (232, 248, 240), 1.0);
    tex.center(cv, "LAPORAN SEHAT", 620.0, 425.0, 34.0, INK, 0.0);
    // heart + ECG line flowing
    let beat = 1.0 + ((t * 3.6) % 1.0 < 0.18) as i32 as f32 * 0.22;
    heart(cv, 500.0, 500.0, 42.0 * beat, CORAL);
    let mut prev = (555.0f32, 500.0f32);
    for i in 1..=16 {
        let x = 555.0 + i as f32 * 13.0;
        let ph = ((x * 0.045) - t * 6.0) % 6.283;
        let y = 500.0 - if ph < 0.7 { (ph / 0.7 * 3.141).sin() * 46.0 } else { (ph * 2.0).sin() * 7.0 };
        cv.capsule(prev.0, prev.1, x, y, 5.0, (60, 180, 130), 1.0);
        prev = (x, y);
    }
    // sleep bars + energy
    for i in 0..5 {
        let bh = 26.0 + ((i * 37) % 40) as f32 + (t * 2.0 + i as f32).sin() * 4.0;
        cv.rrect(485.0 + i as f32 * 52.0, 625.0 - bh / 2.0, 17.0, bh / 2.0, 10.0, SKY, 1.0);
    }
    tex.left(cv, "tidur", 455.0, 648.0, 30.0, INK, 0.0);
    tex.left(cv, "energi 85", 660.0, 600.0, 34.0, (60, 150, 105), 0.0);
    cv.rrect(715.0, 632.0, 70.0, 12.0, 12.0, (205, 230, 215), 1.0);
    cv.rrect(680.0, 632.0, 35.0 + (t * 1.8).sin() * 4.0, 12.0, 12.0, (60, 180, 130), 1.0);
    let _ = scene;
}
fn ring_hero(cv: &mut Canvas, scene: usize, t: f32) {
    // large floating smart ring center, slowly turning (ellipse width oscillates)
    let cx = 585.0 + (t * 0.9).sin() * 16.0;
    let cy = 815.0 + (t * 1.9).sin() * 10.0;
    let fx = 0.72 + (t * 1.5).cos().abs() * 0.28;
    cv.ellipse(cx, cy + 150.0, 130.0 * fx, 18.0, (150, 140, 125), 0.30);
    ellipse_ring(cv, cx, cy + 8.0, 118.0 * fx, 118.0, 34.0, (205, 150, 40), 0.9);
    ellipse_ring(cv, cx, cy, 118.0 * fx, 118.0, 34.0, GOLD, 1.0);
    ellipse_ring(cv, cx - 10.0 * fx, cy - 12.0, 100.0 * fx, 100.0, 10.0, (255, 230, 160), 0.85);
    // three sensor dots inside bottom of ring, blinking in turn
    for i in 0..3 {
        let a = 0.9 + i as f32 * 0.65;
        let sx = cx + a.cos() * 92.0 * fx;
        let sy = cy + a.sin() * 92.0;
        let on = ((t * 2.2) as i32 % 3) == i;
        cv.circle(sx, sy, if on { 17.0 } else { 12.0 },
                  if on { (60, 220, 150) } else { (120, 160, 140) }, 1.0);
        cv.circle(sx - 4.0, sy - 4.0, 4.0, WHITE, 0.9);
    }
    sparkle(cv, cx + 140.0 * fx, cy - 105.0, 17.0, GOLD);
    sparkle(cv, cx - 145.0 * fx, cy - 60.0, 12.0, GOLD);
    match scene {
        2 => { heart(cv, cx, cy - 6.0, 40.0 + (t*3.6).sin().abs()*8.0, CORAL); }
        3 => { // moon + Zzz
            cv.circle(cx, cy - 8.0, 44.0, GOLD, 1.0);
            cv.circle(cx + 26.0, cy - 24.0, 38.0, (238, 244, 248), 1.0);
        }
        5 => { // battery
            cv.rrect(cx, cy, 62.0, 34.0, 14.0, WHITE, 1.0);
            cv.rrect(cx - 26.0, cy, 30.0, 24.0, 10.0, (60, 200, 140), 1.0);
            cv.rrect(cx + 70.0, cy, 8.0, 16.0, 6.0, INK, 1.0);
        }
        7 | 8 => warn_tri(cv, cx, cy - 4.0, 52.0),
        9 | 10 => lock(cv, cx, cy - 6.0, 58.0, GOLD),
        6 | 11 => { bell(cv, cx - 22.0, cy - 14.0, 46.0, GOLD, t);
                    heart(cv, cx + 52.0, cy + 30.0, 30.0, CORAL); }
        _ => {}
    }
}

// ---------- pre/code window replicated from news.fazablogs.eu.org ----------
// Exact CSS (.code-window/.code-head/.code-pre/.code-ln/.tok-* in app.css):
// window #1E1E1E, border rgba(255,255,255,.12), radius 14px, shadow
// 0 14px 34px rgba(0,0,0,.4); head #2D2D2D min-height 42px, dots 12px
// #FF5F57/#FEBC2E/#28C840 gap 7px; lang #CCCCCC mono bold; copy button
// rgba(255,255,255,.07) bg, rgba(255,255,255,.14) border, #D4D4D4 text,
// radius 8px; pre padding 14px 0, Cascadia/mono 13.5px/1.65 color #D4D4D4;
// line numbers width 46px right-aligned #858585 on #1E1E1E; line hover
// rgba(255,255,255,.035); tokens keyword #569CD6 string #CE9178 comment
// #6A9955 italic number #B5CEA8 variable/key #9CDCFE function #DCDCAA
// type #4EC9B0; selection rgba(255,121,0,.55). Scaled ~1.55x for 1080 wide.
// The running narration is typed INSIDE this pre block, word by word.
const CODE_BG: Col = (30, 30, 30);        // #1E1E1E
const CODE_BAR: Col = (45, 45, 45);       // #2D2D2D
const CODE_BORDER: Col = (61, 61, 61);    // rgba(255,255,255,.12) on #1E1E1E
const CODE_TXT: Col = (212, 212, 212);    // #D4D4D4
const CODE_LANG: Col = (204, 204, 204);   // #CCCCCC
const CODE_LN: Col = (133, 133, 133);     // #858585
const TOK_KW: Col = (86, 156, 214);       // #569CD6
const TOK_STR: Col = (206, 145, 120);     // #CE9178
const TOK_CMT: Col = (106, 153, 85);      // #6A9955
const TOK_NUM: Col = (181, 206, 168);     // #B5CEA8
const TOK_VAR: Col = (156, 220, 254);     // #9CDCFE
const TOK_FN: Col = (220, 220, 170);      // #DCDCAA
const TOK_TYPE: Col = (78, 201, 176);     // #4EC9B0
const TOK_BAD: Col = (255, 92, 112);      // site --red #FF5C70 (fake domain)
const TOK_OK: Col = (54, 211, 153);       // site --green #36D399 (official)
const SEL_ORANGE: Col = (255, 121, 0);    // ::selection rgba(255,121,0,.55)

type Seg = (&'static str, Col);





fn scene_code(scene: usize) -> Vec<Vec<Seg>> {
    match scene {
        0 => vec![
            vec![("// cincin sekarang", TOK_CMT)],
            vec![("cincin", TOK_VAR), (" = ", CODE_TXT), ("\"bisa memeriksa badan?\"", TOK_STR), (";", CODE_TXT)],
            vec![("// teknologi baru", TOK_CMT)],
        ],
        1 => vec![
            vec![("// ini cincin pintar", TOK_CMT)],
            vec![("sensor", TOK_VAR), (" = ", CODE_TXT), ("\"tiga sensor kecil\"", TOK_STR), (";", CODE_TXT)],
            vec![("di_dalam", TOK_FN), ("(\"cincin\");", CODE_TXT)],
        ],
        2 => vec![
            vec![("// mencatat badan", TOK_CMT)],
            vec![("gerakan", TOK_VAR), (" + ", CODE_TXT), ("denyut_jantung", TOK_VAR), (";", CODE_TXT)],
            vec![("suhu_kulit", TOK_OK), (" = ", CODE_TXT), ("\"siang dan malam\"", TOK_STR), (";", CODE_TXT)],
        ],
        3 => vec![
            vec![("// dipakai di jari", TOK_CMT)],
            vec![("bekerja", TOK_FN), ("(\"terus\");", CODE_TXT)],
            vec![("saat_tidur", TOK_OK), (" = ", CODE_TXT), ("\"tetap mencatat\"", TOK_STR), (";", CODE_TXT)],
        ],
        4 => vec![
            vec![("// hasil di aplikasi HP", TOK_CMT)],
            vec![("laporan_tidur", TOK_VAR), (" = ", CODE_TXT), ("\"muncul di HP\"", TOK_STR), (";", CODE_TXT)],
            vec![("skor_energi", TOK_OK), (" = ", CODE_TXT), ("\"setiap hari\"", TOK_STR), (";", CODE_TXT)],
        ],
        5 => vec![
            vec![("// ringan dan awet", TOK_CMT)],
            vec![("berat", TOK_VAR), (" = ", CODE_TXT), ("\"sekitar 2 gram\"", TOK_STR), (";", CODE_TXT)],
            vec![("baterai", TOK_VAR), (" = ", CODE_TXT), ("\"sampai 7 hari\"", TOK_STR), (";", CODE_TXT)],
        ],
        6 => vec![
            vec![("// jangan ketinggalan", TOK_CMT)],
            vec![("follow_dulu", TOK_FN), ("();", CODE_TXT)],
            vec![("teknologi_baru", TOK_OK), (" = ", CODE_TXT), ("\"berikutnya\"", TOK_STR), (";", CODE_TXT)],
        ],
        7 => vec![
            vec![("// tapi hati-hati", TOK_CMT)],
            vec![("cincin_pintar", TOK_BAD), (" = ", CODE_TXT), ("\"bukan alat dokter\"", TOK_STR), (";", CODE_TXT)],
            vec![("diagnosis", TOK_BAD), (" = ", CODE_TXT), ("\"tidak bisa\"", TOK_STR), (";", CODE_TXT)],
        ],
        8 => vec![
            vec![("// kalau badan sakit", TOK_CMT)],
            vec![("periksa", TOK_FN), ("(\"ke dokter\");", CODE_TXT)],
            vec![("jangan_tunda", TOK_OK), (" = ", CODE_TXT), ("\"tetap periksa\"", TOK_STR), (";", CODE_TXT)],
        ],
        9 => vec![
            vec![("// data kesehatan", TOK_CMT)],
            vec![("data_kesehatan", TOK_BAD), (" = ", CODE_TXT), ("\"data pribadi\"", TOK_STR), (";", CODE_TXT)],
            vec![("jaga", TOK_FN), ("(\"baik-baik\");", CODE_TXT)],
        ],
        10 => vec![
            vec![("// aplikasi tidak resmi", TOK_CMT)],
            vec![("hubungkan", TOK_BAD), ("(\"jangan asal\");", CODE_TXT)],
            vec![("makin_bijak", TOK_OK), (" = ", CODE_TXT), ("\"kita juga\"", TOK_STR), (";", CODE_TXT)],
        ],
        _ => vec![
            vec![("// terima kasih sudah menonton", TOK_CMT)],
            vec![("follow_me", TOK_FN), ("();", CODE_TXT)],
            vec![("bagikan_ke_keluarga", TOK_FN), ("();", CODE_TXT)],
            vec![("sampai_jumpa", TOK_VAR), (" = ", CODE_TXT), ("\"video berikutnya\"", TOK_STR), (";", CODE_TXT)],
        ],
    }
}

fn code_window(cv: &mut Canvas, tex: &mut Texter, d: &Data, scene: usize, t: f32, slide: f32, dy: f32) {
    let (cx, cy) = (540.0 + slide, 1425.0 + dy);
    let (hw, hh) = (470.0f32, 345.0f32); // x 70..1010, y 1080..1770
    let radius = 22.0f32; // 14px scaled
    // deep extruded depth layers behind window (parallax thickness)
    for i in (1..=3).rev() {
        cv.rrect(cx + i as f32 * 7.0, cy + i as f32 * 10.0, hw, hh, radius, (196, 182, 158), 0.28);
    }
    // shadow 0 14px 34px rgba(0,0,0,.4)
    cv.sdf((cx - hw - 40.0, cy - hh - 10.0, cx + hw + 40.0, cy + hh + 60.0),
           (0, 0, 0), 0.32, |x, y| {
        let (sx, sy) = (cx, cy + 22.0);
        let qx = (x - sx).abs() - (hw - radius);
        let qy = (y - sy).abs() - (hh - radius);
        let ax = qx.max(0.0); let ay = qy.max(0.0);
        let dist = (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - radius;
        dist / 34.0 - 0.5
    });
    // border + window body
    cv.rrect(cx, cy, hw, hh, radius, CODE_BORDER, 1.0);
    cv.rrect(cx, cy, hw - 2.0, hh - 2.0, radius - 2.0, CODE_BG, 1.0);
    // head bar #2D2D2D, min-height 42px scaled to 66, square bottom corners
    let head_h = 66.0f32;
    let top = cy - hh;
    cv.rrect(cx, top + head_h / 2.0, hw - 2.0, head_h / 2.0, radius - 2.0, CODE_BAR, 1.0);
    cv.rrect(cx, top + head_h - 14.0, hw - 2.0, 14.0, 2.0, CODE_BAR, 1.0);
    // dots 12px scaled, gap 7px scaled
    let dot_y = top + head_h / 2.0;
    for (i, c) in [(255, 95, 87), (254, 188, 46), (40, 200, 64)].iter().enumerate() {
        cv.circle(cx - hw + 42.0 + i as f32 * 30.0, dot_y, 9.5, *c, 1.0);
    }
    // lang label
    let lang = match scene {
        7 | 8 => "hati-hati.txt",
        9 | 10 => "data-pribadi.txt",
        _ => "cincin-pintar.txt",
    };
    tex.left(cv, lang, cx - hw + 140.0, dot_y, 30.0, CODE_LANG, 0.0);
    // copy button: rgba(255,255,255,.07) bg, .14 border, radius 8px scaled
    let (bw, bh) = (128.0f32, 46.0f32);
    let bx = cx + hw - 24.0 - bw / 2.0;
    cv.rrect(bx, dot_y, bw / 2.0, bh / 2.0, 12.0, (70, 70, 70), 1.0);
    cv.rrect(bx, dot_y, bw / 2.0 - 2.0, bh / 2.0 - 2.0, 10.0, (52, 52, 52), 1.0);
    // copy icon: two overlapping squares
    cv.rrect(bx - 38.0, dot_y + 4.0, 11.0, 11.0, 3.0, CODE_TXT, 1.0);
    cv.rrect(bx - 38.0, dot_y + 4.0, 8.0, 8.0, 2.0, (52, 52, 52), 1.0);
    cv.rrect(bx - 30.0, dot_y - 4.0, 11.0, 11.0, 3.0, CODE_TXT, 1.0);
    cv.rrect(bx - 30.0, dot_y - 4.0, 8.0, 8.0, 2.0, (52, 52, 52), 1.0);
    tex.left(cv, "Copy", bx - 8.0, dot_y, 30.0, CODE_TXT, 0.0);

    // body: pre padding 14px 0 scaled; mono 13.5px/1.65 scaled
    let px = 38.0f32;
    let lh = 57.0f32;
    let gutter_r = cx - hw + 92.0; // line-number column right edge (46px scaled)
    let x0 = gutter_r + 30.0;
    let y_start = top + head_h + 44.0;
    let lines = scene_code(scene);
    // active header rows get the line-hover wash, stronger for video
    let active_rows: &[usize] = match scene {
        _ => &[],
    };
    let mut row = 0usize;
    let mut draw_row = |tex: &mut Texter, cv: &mut Canvas, row: usize| {
        let y = y_start + row as f32 * lh;
        let n = format!("{}", row + 1);
        let nw = tex.width(&n, px, 0.0);
        tex.left(cv, &n, gutter_r - nw, y, px, CODE_LN, 0.0);
        y
    };
    for (i, segs) in lines.iter().enumerate() {
        let y = y_start + row as f32 * lh;
        if active_rows.contains(&i) {
            cv.rrect(cx, y, hw - 4.0, lh / 2.0, 4.0, (255, 255, 255), 0.07);
        }
        draw_row(tex, cv, row);
        let mut x = x0;
        for (txt, col) in segs {
            tex.left(cv, txt, x, y, px, *col, 0.0);
            x += tex.width(txt, px, 0.0);
        }
        row += 1;
    }
    // divider comment, then the RUNNING narration typed inside the pre block
    let y = draw_row(tex, cv, row);
    tex.left(cv, "// narasi:", x0, y, px, TOK_CMT, 0.0);
    row += 1;
    let words: Vec<&(f32, f32, usize, String)> =
        d.words.iter().filter(|w| w.2 == scene).collect();
    // wrap into code lines of <= 34 chars
    let mut wrapped: Vec<Vec<usize>> = Vec::new();
    let mut cur: Vec<usize> = Vec::new();
    let mut cur_len = 0usize;
    for (wi, w) in words.iter().enumerate() {
        let wl = w.3.chars().count();
        if !cur.is_empty() && cur_len + 1 + wl > 29 {
            wrapped.push(cur); cur = Vec::new(); cur_len = 0;
        }
        if !cur.is_empty() { cur_len += 1; }
        cur_len += wl;
        cur.push(wi);
    }
    if !cur.is_empty() { wrapped.push(cur); }
    let space_w = tex.width(" ", px, 0.0);
    let mut cursor: Option<(f32, f32)> = None;
    for line_words in &wrapped {
        let y = y_start + row as f32 * lh;
        // active narration line wash
        let line_active = line_words.iter().any(|&wi| {
            words[wi].0 <= t && t <= words[wi].1 + 0.3
        });
        if line_active {
            cv.rrect(cx, y, hw - 4.0, lh / 2.0, 4.0, (255, 255, 255), 0.07);
        }
        draw_row(tex, cv, row);
        let mut x = x0 + space_w * 3.0;
        for &wi in line_words {
            let w = words[wi];
            let full_w = tex.width(&w.3, px, 0.0);
            if t >= w.0 {
                // typing: reveal chars across the word's spoken span
                let prog = clamp((t - w.0) / (w.1 - w.0).max(0.05), 0.0, 1.0);
                let nch = ((w.3.chars().count() as f32) * prog).ceil() as usize;
                let shown: String = w.3.chars().take(nch.max(1)).collect();
                let is_active = t <= w.1 + 0.05;
                if is_active {
                    // site selection orange behind the running word
                    cv.rrect(x + full_w / 2.0, y, full_w / 2.0 + 5.0, px * 0.60, 4.0,
                             SEL_ORANGE, 0.55);
                }
                tex.left(cv, &shown, x, y, px,
                         if is_active { WHITE } else { CODE_TXT }, 0.0);
                cursor = Some((x + tex.width(&shown, px, 0.0) + 6.0, y));
            }
            x += full_w + space_w;
        }
        row += 1;
    }
    // blinking block cursor after the last typed character
    if let Some((cux, cuy)) = cursor {
        if (t * 1.8) % 1.0 < 0.62 {
            cv.rrect(cux + 7.0, cuy, 7.0, px * 0.55, 2.0, CODE_TXT, 0.9);
        }
    }
    let _ = row;
}


fn bug(cv: &mut Canvas, cx: f32, cy: f32, s: f32, t: f32) {
    let wig = (t * 7.0).sin() * s * 0.06;
    for i in 0..3 {
        let y = cy - s * 0.35 + i as f32 * s * 0.38;
        cv.capsule(cx - s * 0.45, y, cx - s * 0.95, y + s * 0.28 + wig, s * 0.11, INK, 1.0);
        cv.capsule(cx + s * 0.45, y, cx + s * 0.95, y + s * 0.28 - wig, s * 0.11, INK, 1.0);
    }
    cv.capsule(cx - s * 0.18, cy - s * 0.78, cx - s * 0.55, cy - s * 1.12, s * 0.09, INK, 1.0);
    cv.capsule(cx + s * 0.18, cy - s * 0.78, cx + s * 0.55, cy - s * 1.12, s * 0.09, INK, 1.0);
    cv.circle(cx - s * 0.58, cy - s * 1.14, s * 0.13, CORAL, 1.0);
    cv.circle(cx + s * 0.58, cy - s * 1.14, s * 0.13, CORAL, 1.0);
    cv.ellipse(cx, cy, s * 0.58, s * 0.78, CORAL, 1.0);
    cv.circle(cx, cy - s * 0.72, s * 0.36, INK, 1.0);
    cv.circle(cx - s * 0.14, cy - s * 0.78, s * 0.08, WHITE, 1.0);
    cv.circle(cx + s * 0.14, cy - s * 0.78, s * 0.08, WHITE, 1.0);
    cv.capsule(cx, cy - s * 0.35, cx, cy + s * 0.68, s * 0.07, INK, 0.55);
    cv.circle(cx - s * 0.28, cy + s * 0.18, s * 0.11, INK, 0.6);
    cv.circle(cx + s * 0.3, cy + s * 0.42, s * 0.11, INK, 0.6);
}


fn package_icon(cv: &mut Canvas, cx: f32, cy: f32, s: f32) {
    // isometric-ish parcel: top face lighter, front face, side face darker (depth)
    cv.poly(&[(cx - s, cy - s * 0.35), (cx, cy - s * 0.85), (cx + s, cy - s * 0.35), (cx, cy + s * 0.15)], (255, 222, 170), 1.0);
    cv.poly(&[(cx - s, cy - s * 0.35), (cx, cy + s * 0.15), (cx, cy + s), (cx - s, cy + s * 0.5)], PEACH, 1.0);
    cv.poly(&[(cx + s, cy - s * 0.35), (cx, cy + s * 0.15), (cx, cy + s), (cx + s, cy + s * 0.5)], (232, 160, 105), 1.0);
    cv.capsule(cx, cy - s * 0.85, cx, cy + s * 0.15, s * 0.09, (205, 140, 80), 1.0);
    cv.capsule(cx - s * 0.5, cy - s * 0.6, cx + s * 0.5, cy - s * 0.6, s * 0.07, (205, 140, 80), 0.8);
    cv.rrect(cx - s * 0.5, cy + s * 0.45, s * 0.34, s * 0.2, 6.0, WHITE, 1.0);
    cv.rrect(cx - s * 0.5, cy + s * 0.45, s * 0.24, s * 0.07, 3.0, (200, 210, 226), 1.0);
}
fn link_icon(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col) {
    // chain link: two interlocking rounded rings diagonal
    for (ox, oy) in [(-0.42f32, 0.42f32), (0.42, -0.42)] {
        cv.sdf((cx + ox * s - s * 0.75, cy + oy * s - s * 0.75, cx + ox * s + s * 0.75, cy + oy * s + s * 0.75), c, 1.0, |x, y| {
            let dx = x - (cx + ox * s); let dy = y - (cy + oy * s);
            let u = (dx - dy) * 0.7071; let v = (dx + dy) * 0.7071;
            let qx = u.abs() - s * 0.42; let qy = v.abs() - s * 0.2;
            let ax = qx.max(0.0); let ay = qy.max(0.0);
            ((ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - s * 0.2).abs() - s * 0.13
        });
    }
}
fn cross_x(cv: &mut Canvas, cx: f32, cy: f32, s: f32) {
    cv.capsule(cx - s, cy - s, cx + s, cy + s, 8.0, CORAL, 1.0);
    cv.capsule(cx + s, cy - s, cx - s, cy + s, 8.0, CORAL, 1.0);
}



fn feather(cv: &mut Canvas, cx: f32, cy: f32, s: f32, t: f32) {
    let sway = (t * 2.4).sin() * s * 0.18;
    cv.ellipse(cx + sway, cy, s * 0.55, s, (190, 225, 252), 1.0);
    cv.capsule(cx + sway, cy + s * 0.95, cx + sway, cy - s * 0.9, s * 0.09, SKY, 1.0);
    for i in 0..3 {
        let y = cy - s * 0.5 + i as f32 * s * 0.42;
        cv.capsule(cx + sway, y, cx + sway + s * 0.42, y - s * 0.3, s * 0.06, WHITE, 0.9);
        cv.capsule(cx + sway, y, cx + sway - s * 0.42, y - s * 0.3, s * 0.06, WHITE, 0.9);
    }
}

// ---------- 3D-per-frame AI glasses hero (isometric, slowly rotating) ----------
fn ellipse_ring(cv: &mut Canvas, cx: f32, cy: f32, rx: f32, ry: f32, thick: f32, c: Col, alpha: f32) {
    cv.sdf((cx - rx - thick - 2.0, cy - ry - thick - 2.0, cx + rx + thick + 2.0, cy + ry + thick + 2.0), c, alpha, |x, y| {
        let nx = (x - cx) / rx; let ny = (y - cy) / ry;
        (((nx * nx + ny * ny).sqrt() - 1.0) * rx.min(ry)).abs() - thick * 0.5
    });
    // punch inner hole by repainting handled by caller order (glass drawn after)
}
fn glasses_3d(cv: &mut Canvas, cx: f32, cy: f32, s: f32, t: f32) {
    // yaw oscillates so glasses turn left-right every frame (per-frame 3D)
    let yaw = (t * 0.75).sin() * 0.62;
    let fx = yaw.cos().max(0.52);           // horizontal foreshortening
    let dx = yaw.sin() * s * 0.55;          // depth offset of temple arms
    let bob = (t * 1.9).sin() * 7.0;
    let cy = cy + bob;
    // ground contact shadow (soft, moves opposite yaw)
    cv.ellipse(cx - dx * 0.25, cy + s * 0.62, s * 1.05 * fx, s * 0.14, (150, 140, 125), 0.30);
    let lens_rx = s * 0.44 * fx;
    let lens_ry = s * 0.40;
    let gap = s * 0.16 * fx;
    let lx = cx - gap - lens_rx;
    let rx2 = cx + gap + lens_rx;
    // temple arms going back in depth (top/side faces, darker)
    for (ex, dir) in [(lx - lens_rx, -1.0f32), (rx2 + lens_rx, 1.0f32)] {
        let bx = ex + dx + dir * s * 0.10;
        let by = cy - s * 0.34;
        cv.capsule(ex, cy - s * 0.18, bx, by, s * 0.085, (44, 42, 58), 1.0);       // side face
        cv.capsule(ex, cy - s * 0.26, bx, by - s * 0.08, s * 0.05, (96, 92, 116), 1.0); // top face highlight
        cv.circle(bx, by - s * 0.04, s * 0.075, CORAL, 1.0); // arm tip
    }
    // extruded frame layers (thickness)
    for (ox, oy, col) in [(10.0f32, 12.0f32, (214, 196, 170)), (6.0, 7.0, CORAL), (3.0, 3.5, (96, 92, 116))] {
        ellipse_ring(cv, lx + ox, cy + oy, lens_rx, lens_ry, s * 0.13, col, 0.95);
        ellipse_ring(cv, rx2 + ox, cy + oy, lens_rx, lens_ry, s * 0.13, col, 0.95);
        cv.capsule(lx + lens_rx + ox, cy - s * 0.10 + oy, rx2 - lens_rx + ox, cy - s * 0.10 + oy, s * 0.07, col, 0.95);
    }
    // glass lenses (sky tint, diagonal shine sweeping with yaw)
    for ex in [lx, rx2] {
        cv.ellipse(ex, cy, lens_rx, lens_ry, (190, 225, 252), 0.88);
        cv.ellipse(ex - lens_rx * 0.25, cy - lens_ry * 0.30, lens_rx * 0.55, lens_ry * 0.42, WHITE, 0.35);
        let shine_x = ex + yaw.sin() * lens_rx * 0.7;
        cv.capsule(shine_x - lens_rx * 0.35, cy + lens_ry * 0.55, shine_x + lens_rx * 0.25, cy - lens_ry * 0.60, s * 0.045, WHITE, 0.75);
    }
    // main frame rings + bridge + top bar
    ellipse_ring(cv, lx, cy, lens_rx, lens_ry, s * 0.13, INK, 1.0);
    ellipse_ring(cv, rx2, cy, lens_rx, lens_ry, s * 0.13, INK, 1.0);
    cv.capsule(lx + lens_rx, cy - s * 0.12, rx2 - lens_rx, cy - s * 0.12, s * 0.075, INK, 1.0);
    cv.capsule(lx - lens_rx * 0.7, cy - lens_ry - s * 0.05, rx2 + lens_rx * 0.7, cy - lens_ry - s * 0.05, s * 0.055, INK, 1.0);
    // nose pads
    cv.circle(cx - gap * 0.7, cy + s * 0.16, s * 0.05, (96, 92, 116), 1.0);
    cv.circle(cx + gap * 0.7, cy + s * 0.16, s * 0.05, (96, 92, 116), 1.0);
    // camera module on right temple (12MP) + blinking record light
    let camx = rx2 + lens_rx * 0.82;
    let camy = cy - lens_ry * 0.72;
    cv.circle(camx, camy, s * 0.13, DARK, 1.0);
    cv.circle(camx, camy, s * 0.085, SKY, 1.0);
    cv.circle(camx, camy, s * 0.04, INK, 1.0);
    cv.circle(camx - s * 0.035, camy - s * 0.035, s * 0.018, WHITE, 1.0);
    if (t * 1.4) % 1.0 < 0.55 {
        cv.circle(camx + s * 0.17, camy - s * 0.10, s * 0.045, CORAL, 1.0);
    }
    // speaker / assistant sparkle on left temple
    sparkle(cv, lx - lens_rx * 0.95, cy - lens_ry * 0.95, s * 0.10, GOLD);
    sparkle(cv, cx + s * 1.15 * fx, cy - s * 0.55, s * 0.08, GOLD);
}

// soft lively icon badge overlapping the window's top-right corner
fn icon_badge(cv: &mut Canvas, tex: &mut Texter, scene: usize, t: f32, slide: f32, lt: f32) {
    let bob = (t * 2.2).sin() * 9.0;
    let (cx, cy) = (958.0 + slide, 335.0 + bob);
    // smooth zoom pop at scene start (spring settle) + gentle breathing
    let pop = 1.0 - 0.34 * (-lt * 9.0).exp() * (lt * 16.0).cos();
    let zoom = pop * (1.0 + (t * 1.6).sin() * 0.015);
    cv.tr = Some((zoom, cx, cy, cx, cy));
    cv.circle(cx, cy, 84.0, (255, 240, 214), 0.55);
    // extruded depth shadow layers (fake 3D thickness)
    for i in (1..=4).rev() {
        cv.circle(cx + i as f32 * 3.5, cy + i as f32 * 5.0, 66.0, (214, 196, 170), 0.35);
    }
    cv.shadow_rrect(cx, cy, 66.0, 66.0, 66.0);
    cv.circle(cx, cy, 66.0, WHITE, 1.0);
    cv.sdf((cx - 70.0, cy - 70.0, cx + 70.0, cy + 70.0), (255, 149, 30), 1.0, |x, y| {
        let d = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
        (d - 66.0).abs() - 3.0
    });
    match scene {
        0 => { mini_ring(cv, cx, cy + 4.0, 34.0, GOLD); }
        1 => { mini_ring(cv, cx - 8.0, cy + 6.0, 32.0, GOLD);
               sparkle(cv, cx + 42.0, cy - 38.0, 14.0, GOLD); }
        2 => { heart(cv, cx - 14.0, cy - 6.0, 38.0, CORAL);
               sparkle(cv, cx + 40.0, cy + 32.0, 13.0, GOLD); }
        3 => { cv.circle(cx - 10.0, cy - 6.0, 36.0, GOLD, 1.0);
               cv.circle(cx + 12.0, cy - 20.0, 30.0, WHITE, 1.0); }
        4 => { phone(cv, cx, cy, 34.0, 52.0, (232, 248, 240));
               heart(cv, cx, cy - 8.0, 20.0, CORAL); }
        5 => { cv.rrect(cx - 6.0, cy, 42.0, 24.0, 12.0, WHITE, 1.0);
               cv.rrect(cx - 24.0, cy, 22.0, 16.0, 8.0, (60, 200, 140), 1.0);
               cv.rrect(cx + 42.0, cy, 7.0, 13.0, 5.0, INK, 1.0); }
        6 => { bell(cv, cx - 16.0, cy - 8.0, 38.0, GOLD, t);
               heart(cv, cx + 38.0, cy + 30.0, 24.0, CORAL); }
        7 | 8 => { warn_tri(cv, cx, cy, 44.0); }
        9 => { lock(cv, cx, cy - 6.0, 46.0, GOLD); }
        10 => { shield(cv, cx - 14.0, cy - 6.0, 42.0, (110, 200, 155), (165, 228, 195));
                check(cv, cx - 14.0, cy - 10.0, 25.0, INK);
                heart(cv, cx + 40.0, cy + 30.0, 22.0, CORAL); }
        _ => bell(cv, cx, cy - 10.0, 38.0, GOLD, t),
    }
    cv.tr = None;
    let _ = tex;
}

// ---------- frame ----------
fn paper_bg() -> Vec<u8> {
    let mut cv = Canvas::new();
    for y in 0..H { for x in 0..W {
        let i = ((y * W + x) * 3) as usize;
        cv.px[i] = PAPER.0; cv.px[i + 1] = PAPER.1; cv.px[i + 2] = PAPER.2;
    }}
    let mut x = 0;
    while x < W { for y in 0..H { cv.blend(x, y, GRID, 0.75); } x += 45; }
    let mut y = 0;
    while y < H { for x in 0..W { cv.blend(x, y, GRID, 0.75); } y += 45; }
    for y in 0..H { cv.blend(86, y, MARGIN, 0.55); }
    cv.px
}

fn scene_at(d: &Data, t: f32) -> (usize, f32) {
    for (k, (a, b)) in d.scenes.iter().enumerate() {
        if t >= *a && t < *b { return (k, (t - a) / (b - a).max(0.01)); }
    }
    (11, 1.0)
}

fn render_frame(d: &Data, tex: &mut Texter, pix: &mut Texter, bg: &[u8], frame: usize) -> Vec<u8> {
    let t = frame as f32 / FPS;
    let (scene, lt) = scene_at(d, t);
    let mut cv = Canvas { px: bg.to_vec(), tr: None };
    // far parallax layer: large soft blobs drifting slowly (depth)
    for i in 0..4 {
        let bx = 140.0 + i as f32 * 300.0 + (t * 0.22 + i as f32 * 2.1).sin() * 26.0;
        let by = 520.0 + ((i * 397) % 900) as f32 + (t * 0.18 + i as f32).cos() * 22.0;
        let bc = [PINK, SKY, MINT, LAV][i % 4];
        cv.circle(bx, by, 150.0 + i as f32 * 28.0, bc, 0.16);
        cv.circle(bx + 60.0, by - 70.0, 70.0, bc, 0.12);
    }
    for (i, s) in TITLE.iter().enumerate() {
        let y = 140.0 + i as f32 * 74.0;
        // extruded 3D title: stacked offset copies
        for k in (1..=5).rev() {
            pix.left(&mut cv, s, 110.0 + k as f32 * 1.6, y + k as f32 * 1.8, 34.0, CORAL, 2.0);
        }
        pix.left(&mut cv, s, 110.0, y, 34.0, INK, 2.0);
    }
    let enter = ease(clamp(lt / 0.14, 0.0, 1.0));
    let slide = (1.0 - enter) * 300.0;
    let dy = (1.0 - enter) * 80.0;
    let floaty = (t * 1.6).sin() * 10.0;
    // soft pastel halo glow behind the code window, breathing gently
    let halo_r = 430.0 + (t * 1.6).sin() * 16.0;
    cv.circle(540.0 + slide, 1425.0 + floaty, halo_r, (255, 240, 214), 0.45);
    cv.circle(540.0 + slide, 1425.0 + floaty, halo_r * 0.72, (255, 228, 196), 0.35);
    // drifting soft dots for a living background
    for i in 0..7 {
        let dx = 150.0 + (i as f32) * 135.0 + ((t * 1.1 + i as f32 * 1.7).sin() * 22.0);
        let dy = 700.0 + ((i * 173) % 560) as f32 + ((t * 1.3 + i as f32).cos() * 26.0);
        let dc = [PINK, SKY, MINT, GOLD][i % 4];
        cv.circle(dx, dy, 9.0 + ((t * 2.0 + i as f32).sin() * 2.5).abs(), dc, 0.5);
    }
    // 2D room flowing behind stickmen
    room(&mut cv, tex, scene, t);
    // running narration typed INSIDE the pre/code block, no outside caption
    code_window(&mut cv, tex, d, scene, t, slide, dy);
    icon_badge(&mut cv, tex, scene, t, slide, lt);
    if scene < 11 { ring_hero(&mut cv, scene, t); }
    if scene == 6 {
        // mid-video follow CTA banner (pulsing)
        let pulse = 1.0 + (t * 4.0).sin() * 0.03;
        cv.shadow_rrect(540.0, 985.0, 330.0 * pulse, 54.0, 54.0);
        cv.rrect(540.0, 985.0, 330.0 * pulse, 54.0, 54.0, CORAL, 1.0);
        cv.circle(330.0, 985.0, 32.0, WHITE, 1.0);
        cv.capsule(330.0, 966.0, 330.0, 1004.0, 10.0, CORAL, 1.0);
        cv.capsule(311.0, 985.0, 349.0, 985.0, 10.0, CORAL, 1.0);
        pix.center(&mut cv, "FOLLOW DULU", 590.0, 985.0, 38.0, WHITE, 2.0);
    }
    // foreground parallax: big soft out-of-focus circles at edges, fastest layer
    for i in 0..3 {
        let fx = if i % 2 == 0 { -60.0 + (t * 1.7 + i as f32 * 2.4).sin() * 34.0 }
                 else { 1140.0 + (t * 1.7 + i as f32 * 2.4).cos() * 34.0 };
        let fy = 420.0 + i as f32 * 560.0 + (t * 1.4 + i as f32).sin() * 40.0;
        cv.circle(fx, fy, 120.0, [GOLD, PINK, SKY][i % 3], 0.13);
    }
    let step_no: Option<&str> = None;
    if let Some(n) = step_no {
        cv.circle(100.0, 338.0, 50.0, GOLD, 1.0);
        cv.circle(100.0, 338.0, 41.0, (255, 243, 214), 1.0);
        pix.center(&mut cv, n, 100.0, 338.0, 26.0, INK, 0.0);
    }
    if scene == 11 {
        pix.center(&mut cv, "FOLLOW ME", 546.0, 330.0, 52.0, CORAL, 2.0);
        pix.center(&mut cv, "FOLLOW ME", 540.0, 324.0, 52.0, INK, 2.0);
    }
    let mv = if frame < d.mouth.len() { d.mouth[frame] } else { 0.0 };
    let asking = scene == 0;
    presenter(&mut cv, t, frame, scene, if asking { 0.0 } else { mv });
    questioner(&mut cv, tex, t, frame, mv, asking);
    if scene < 11 {
        let (label, bgc) = if asking { ("tanya:", GOLD) } else { ("jawab:", (165, 228, 195)) };
        let lx = if step_no.is_some() { 248.0 } else { 185.0 };
        cv.rrect(lx, 300.0, 78.0, 34.0, 30.0, bgc, 1.0);
        tex.center(&mut cv, label, lx, 300.0, 42.0, INK, 0.0);
    }
    cv.px
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let base = args.get(1).cloned().unwrap_or_else(|| ".".to_string());
    let d = load_data(&format!("{}/audio/timings.txt", base));
    let font_path = std::env::var("FONT_PATH")
        .unwrap_or_else(|_| "fonts/CourierPrime-Bold.ttf".to_string());
    let font_bytes = std::fs::read(&font_path)
        .unwrap_or_else(|e| panic!("font {}: {}", font_path, e));
    let font = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default())
        .expect("parse font");
    let mut tex = Texter { font, cache: HashMap::new() };
    let pix_path = std::env::var("PIXEL_FONT_PATH")
        .unwrap_or_else(|_| "fonts/PressStart2P-Regular.ttf".to_string());
    let pix_bytes = std::fs::read(&pix_path)
        .unwrap_or_else(|e| panic!("pixel font {}: {}", pix_path, e));
    let pix_font = fontdue::Font::from_bytes(pix_bytes, fontdue::FontSettings::default())
        .expect("parse pixel font");
    let mut pix = Texter { font: pix_font, cache: HashMap::new() };
    let bg = paper_bg();
    let total = (d.dur * FPS) as usize;
    eprintln!("frames {} dur {:.2} font {}", total, d.dur, font_path);

    // pipe rawvideo + narration into ffmpeg
    let out = format!("{}/CINCIN_PINTAR_2D_1080x1920.mp4", base);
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
        let px = render_frame(&d, &mut tex, &mut pix, &bg, frame);
        stdin.write_all(&px).expect("pipe frame");
        if frame % 300 == 0 { eprintln!("{}/{}", frame, total); }
    }
    drop(stdin);
    let status = ff.wait().expect("ffmpeg wait");
    assert!(status.success(), "ffmpeg failed");
    eprintln!("done {}", out);
}
