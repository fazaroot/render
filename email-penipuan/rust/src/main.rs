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
    let mut scenes: Vec<(f32, f32)> = (0..14).map(|li| {
        let ws: Vec<_> = words.iter().filter(|w| w.2 == li).collect();
        if ws.is_empty() { (li as f32 * 7.0, li as f32 * 7.0 + 6.0) }
        else { (ws[0].0, ws[ws.len() - 1].1) }
    }).collect();
    scenes[0].0 = 0.0;
    for k in 1..14 { scenes[k].0 = scenes[k - 1].1; }
    scenes[13].1 = dur;
    Data { words, mouth, dur, scenes, groups }
}

const TITLE: [&str; 2] = ["EMAIL PENIPUAN", "CEK SENDIRI"];
const PLATES: [&str; 14] = ["email hadiah?", "cek langkah demi langkah",
    "langkah 1: buka header", "header: From (pengirim)",
    "header: Reply-To (balas)", "header: Subject + Date",
    "beda satu huruf", "langkah 2: jangan klik", "buka aplikasi resmi",
    "langkah 3: tanpa otp", "langkah 4: mendesak",
    "ragu? hapus saja", "cek header, jangan klik", "follow ya!"];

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


fn envelope(cv: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, body: Col, flap: Col) {
    cv.shadow_rrect(cx, cy, hw, hh, 44.0);
    cv.rrect(cx, cy, hw, hh, 44.0, body, 1.0);
    cv.poly(&[(cx - hw + 18.0, cy - hh + 22.0), (cx + hw - 18.0, cy - hh + 22.0),
              (cx, cy + hh * 0.28)], flap, 1.0);
    cv.capsule(cx - hw + 30.0, cy + hh - 24.0, cx - hw * 0.18, cy + hh * 0.18, 9.0, (214, 224, 238), 1.0);
    cv.capsule(cx + hw - 30.0, cy + hh - 24.0, cx + hw * 0.18, cy + hh * 0.18, 9.0, (214, 224, 238), 1.0);
}
fn clock_icon(cv: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32) {
    cv.circle(cx, cy, r, WHITE, 1.0);
    cv.sdf((cx - r - 18.0, cy - r - 18.0, cx + r + 18.0, cy + r + 18.0), GOLD, 1.0, |x, y| {
        let d = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
        (d - r).abs() - 16.0
    });
    let a = t * 2.4;
    cv.capsule(cx, cy, cx + a.cos() * r * 0.62, cy + a.sin() * r * 0.62, 13.0, INK, 1.0);
    cv.capsule(cx, cy, cx, cy - r * 0.45, 13.0, CORAL, 1.0);
    cv.circle(cx, cy, 17.0, CORAL, 1.0);
}
fn trash_icon(cv: &mut Canvas, cx: f32, cy: f32, s: f32) {
    cv.poly(&[(cx - s * 0.72, cy - s * 0.45), (cx + s * 0.72, cy - s * 0.45),
              (cx + s * 0.55, cy + s * 0.95), (cx - s * 0.55, cy + s * 0.95)], SKY, 1.0);
    cv.rrect(cx, cy - s * 0.62, s * 0.88, s * 0.17, 18.0, INK, 1.0);
    cv.rrect(cx, cy - s * 0.92, s * 0.34, s * 0.16, 14.0, INK, 1.0);
    for dx in [-0.32f32, 0.0, 0.32] {
        cv.capsule(cx + dx * s, cy - s * 0.15, cx + dx * s * 0.85, cy + s * 0.68, 10.0, WHITE, 1.0);
    }
}
fn bell_icon(cv: &mut Canvas, cx: f32, cy: f32, s: f32, t: f32) {
    let sway = (t * 5.0).sin() * s * 0.08;
    cv.ellipse(cx + sway, cy, s * 0.72, s * 0.85, GOLD, 1.0);
    cv.rrect(cx + sway, cy + s * 0.72, s * 0.85, s * 0.2, 22.0, (235, 175, 60), 1.0);
    cv.circle(cx + sway, cy - s * 0.92, s * 0.2, GOLD, 1.0);
    cv.circle(cx + sway, cy + s * 1.08, s * 0.22, CORAL, 1.0);
    sparkle(cv, cx - s * 1.15, cy - s * 0.55, 18.0, GOLD);
    sparkle(cv, cx + s * 1.15, cy - s * 0.55, 18.0, GOLD);
}
fn link_icon(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Col) {
    for (dx, dy) in [(-0.42f32, 0.25f32), (0.42, -0.25)] {
        let (x, y) = (cx + dx * s, cy + dy * s);
        cv.sdf((x - s * 0.62, y - s * 0.62, x + s * 0.62, y + s * 0.62), c, 1.0, |px, py| {
            let d = ((px - x) * (px - x) + (py - y) * (py - y)).sqrt();
            (d - s * 0.45).abs() - s * 0.16
        });
    }
}
fn addr_bar(cv: &mut Canvas, cx: f32, cy: f32, hw: f32, c: Col, hi: bool) {
    cv.shadow_rrect(cx, cy, hw, 52.0, 40.0);
    cv.rrect(cx, cy, hw, 52.0, 40.0, WHITE, 1.0);
    cv.circle(cx - hw + 52.0, cy, 24.0, c, 1.0);
    cv.rrect(cx + 10.0, cy - 14.0, hw - 110.0, 15.0, 8.0, (200, 210, 226), 1.0);
    cv.rrect(cx + 10.0, cy + 20.0, hw - 160.0, 13.0, 7.0, (222, 230, 242), 1.0);
    if hi { cv.circle(cx + hw - 52.0, cy, 30.0, CORAL, 1.0); }
}

fn obj_scene(cv: &mut Canvas, scene: usize, t: f32, lt: f32, ox: f32, oy: f32) {
    let (cx, cy) = (540.0 + ox, 860.0 + oy);
    match scene {
        0 => { // email hadiah dari bank?
            envelope(cv, cx, cy - 60.0, 340.0, 230.0, WHITE, (214, 232, 252));
            gift(cv, cx, cy - 300.0 + (t * 2.2).sin() * 12.0, 120.0, CORAL, GOLD);
            cv.circle(cx + 360.0, cy + 190.0, 82.0, GOLD, 1.0);
            warn_tri(cv, cx - 360.0, cy + 210.0, 72.0);
            sparkle(cv, cx - 380.0, cy - 320.0, 22.0, GOLD);
            sparkle(cv, cx + 380.0, cy - 320.0, 22.0, GOLD);
        }
        1 => { // cek langkah demi langkah
            envelope(cv, cx - 230.0, cy - 140.0, 240.0, 165.0, WHITE, (214, 232, 252));
            magnifier(cv, cx + 190.0, cy - 120.0, 150.0);
            eye(cv, cx + 190.0, cy - 120.0, 92.0);
            for i in 0..4 {
                let x = cx - 330.0 + i as f32 * 220.0;
                let bob = (t * 2.6 + i as f32 * 1.1).sin() * 12.0;
                cv.circle(x, cy + 300.0 + bob, 74.0, [MINT, SKY, GOLD, PINK][i], 1.0);
                check(cv, x, cy + 300.0 + bob, 42.0, INK);
            }
        }
        2..=5 => { // header detail: VSCode code panel overlay drawn in render_frame
            envelope(cv, cx, cy - 250.0, 300.0, 200.0, WHITE, (196, 238, 214));
            sparkle(cv, cx - 380.0, cy - 320.0, 22.0, GOLD);
            sparkle(cv, cx + 380.0, cy - 320.0, 22.0, GOLD);
        }
        6 => { // alamat mirip, beda satu huruf
            addr_bar(cv, cx, cy - 260.0, 400.0, (110, 200, 155), false);
            check(cv, cx + 335.0, cy - 260.0, 48.0, (110, 200, 155));
            addr_bar(cv, cx, cy - 60.0, 400.0, CORAL, true);
            magnifier(cv, cx + 250.0, cy + 190.0, 145.0);
            warn_tri(cv, cx + 250.0, cy + 185.0, 66.0);
            envelope(cv, cx - 290.0, cy + 250.0, 210.0, 145.0, (252, 240, 240), (250, 205, 210));
            cv.capsule(cx - 420.0, cy + 130.0, cx - 160.0, cy + 370.0, 17.0, CORAL, 1.0);
            cv.capsule(cx - 160.0, cy + 130.0, cx - 420.0, cy + 370.0, 17.0, CORAL, 1.0);
        }
        7 => { // langkah 2: jangan klik link/tombol
            envelope(cv, cx, cy - 260.0, 320.0, 210.0, WHITE, (214, 232, 252));
            link_icon(cv, cx - 220.0, cy + 170.0, 150.0, CORAL);
            cv.rrect(cx + 210.0, cy + 170.0, 215.0, 82.0, 82.0, CORAL, 1.0);
            cv.circle(cx + 210.0, cy + 170.0, 34.0, WHITE, 1.0);
            cv.capsule(cx - 430.0, cy + 40.0, cx + 430.0, cy + 320.0, 20.0, CORAL, 1.0);
            cv.capsule(cx + 430.0, cy + 40.0, cx - 430.0, cy + 320.0, 20.0, CORAL, 1.0);
        }
        8 => { // buka aplikasi resmi sendiri
            phone(cv, cx - 180.0, cy, 190.0, 340.0, (238, 252, 244));
            shield(cv, cx - 180.0, cy - 130.0, 118.0, (110, 200, 155), (165, 228, 195));
            check(cv, cx - 180.0, cy - 135.0, 64.0, INK);
            bank_building(cv, cx - 180.0, cy + 190.0, 120.0);
            face(cv, cx + 300.0, cy - 170.0, 112.0, (255, 214, 178), false);
            check(cv, cx + 300.0, cy + 90.0, 78.0, (110, 200, 155));
            sparkle(cv, cx + 380.0, cy + 280.0, 24.0, GOLD);
        }
        9 => { // langkah 3: tidak minta PIN/OTP/password
            envelope(cv, cx - 250.0, cy - 230.0, 250.0, 170.0, WHITE, (214, 232, 252));
            lock(cv, cx + 280.0, cy - 190.0, 115.0, GOLD);
            key_icon(cv, cx - 240.0, cy + 150.0, 145.0, CORAL);
            for i in 0..4 {
                cv.circle(cx + 130.0 + i as f32 * 88.0, cy + 150.0, 30.0, GOLD, 1.0);
            }
            cv.capsule(cx - 430.0, cy + 40.0, cx + 430.0, cy + 300.0, 18.0, CORAL, 1.0);
            cv.capsule(cx + 430.0, cy + 40.0, cx - 430.0, cy + 300.0, 18.0, CORAL, 1.0);
        }
        10 => { // langkah 4: bahasa mendesak
            chat_bubble(cv, cx - 150.0, cy - 270.0, 300.0, (252, 240, 240));
            warn_tri(cv, cx - 150.0, cy - 275.0, 66.0);
            clock_icon(cv, cx - 260.0, cy + 130.0, 175.0, t);
            envelope(cv, cx + 260.0, cy + 160.0, 230.0, 160.0, (252, 240, 240), (250, 205, 210));
            face(cv, cx + 330.0, cy - 270.0, 96.0, (255, 214, 178), true);
        }
        11 => { // ragu: hapus, tanya keluarga, nomor resmi
            trash_icon(cv, cx - 320.0, cy - 60.0, 165.0);
            envelope(cv, cx - 320.0, cy - 320.0 + (t * 2.0).sin() * 10.0, 165.0, 112.0, WHITE, (214, 232, 252));
            face(cv, cx + 40.0, cy - 190.0, 100.0, (255, 214, 178), false);
            face(cv, cx + 290.0, cy - 190.0, 100.0, (255, 224, 196), false);
            heart(cv, cx + 165.0, cy - 330.0, 56.0, CORAL);
            id_card(cv, cx + 130.0, cy + 230.0, SKY);
            handset(cv, cx - 320.0, cy + 300.0, 105.0, (110, 200, 155), false);
        }
        12 => { // verdict
            shield(cv, cx, cy - 140.0 + (t * 1.8).sin() * 8.0, 235.0 + (t * 1.8).sin() * 6.0, (110, 200, 155), (165, 228, 195));
            envelope(cv, cx, cy - 140.0, 150.0, 102.0, WHITE, (196, 238, 214));
            cv.rrect(cx, cy + 300.0, 380.0, 54.0, 54.0, (185, 226, 180), 1.0);
            check(cv, cx - 300.0, cy + 300.0, 44.0, INK);
            link_icon(cv, cx + 300.0, cy + 300.0, 62.0, CORAL);
            heart(cv, cx - 360.0, cy + 110.0, 56.0, CORAL);
            heart(cv, cx + 360.0, cy + 110.0, 56.0, CORAL);
        }
        _ => { // closing FOLLOW ME
            bell_icon(cv, cx + 330.0, cy - 300.0, 105.0, t);
            heart(cv, cx - 340.0, cy - 300.0 + (t * 2.4).sin() * 14.0, 88.0, CORAL);
            envelope(cv, cx - 300.0, cy + 40.0, 190.0, 132.0, WHITE, (196, 238, 214));
            shield(cv, cx + 300.0, cy + 40.0, 118.0, (110, 200, 155), (165, 228, 195));
            check(cv, cx + 300.0, cy + 35.0, 64.0, INK);
            cv.shadow_rrect(cx, cy + 330.0, 330.0, 88.0, 88.0);
            cv.rrect(cx, cy + 330.0, 330.0, 88.0, 88.0, CORAL, 1.0);
            cv.circle(cx - 235.0, cy + 330.0, 42.0, WHITE, 1.0);
            cv.capsule(cx - 235.0, cy + 308.0, cx - 235.0, cy + 352.0, 11.0, CORAL, 1.0);
            cv.capsule(cx - 257.0, cy + 330.0, cx - 213.0, cy + 330.0, 11.0, CORAL, 1.0);
            for i in 0..5 {
                let x = cx - 420.0 + i as f32 * 210.0;
                sparkle(cv, x, cy - 460.0 + ((t * 3.0 + i as f32).sin() * 16.0), 22.0, GOLD);
            }
            heart(cv, cx, cy - 60.0 + (t * 2.6).sin() * 12.0, 76.0, PINK);
        }
    }
    let _ = lt;
}

// ---------- slim pixel presenter (bottom-left, grounded) ----------
// Slim tall pixel sprite (8px cells): small head, narrow torso, long legs,
// feet planted on a ground line with contact shadow. No floating: legs and
// feet static, only head/torso sway by at most one cell. Our identity:
// dark hood, white face, coral shoes, pointing arm.
fn px(cv: &mut Canvas, gx: i32, gy: i32, w: i32, h: i32, c: Col) {
    for y in gy..gy + h { for x in gx..gx + w { cv.blend(x, y, c, 1.0); } }
}
fn presenter(cv: &mut Canvas, t: f32, frame: usize, scene: usize, mouth_v: f32) {
    let cell = 8i32;
    let ox = 118i32;
    let feet = 1568i32;
    let oy = feet - 48 * cell;
    let sway = (t * 2.4).sin().round() as i32;
    let g = |cv: &mut Canvas, cx: i32, cy: i32, w: i32, h: i32, c: Col| {
        px(cv, ox + cx * cell, oy + cy * cell, w * cell, h * cell, c);
    };
    let gu = |cv: &mut Canvas, cx: i32, cy: i32, w: i32, h: i32, c: Col| {
        px(cv, ox + (cx + sway) * cell, oy + cy * cell, w * cell, h * cell, c);
    };
    cv.ellipse(ox as f32 + 56.0, feet as f32 + 8.0, 78.0, 11.0, (160, 150, 135), 0.35);
    for x in 70..390 { cv.blend(x, feet + 3, (196, 186, 168), 0.9); }
    gu(cv, 7, 0, 2, 1, DARK); gu(cv, 6, 1, 3, 1, DARK);
    gu(cv, 4, 2, 7, 1, DARK); gu(cv, 3, 3, 9, 8, DARK);
    gu(cv, 5, 4, 6, 6, WHITE);
    if frame % 105 < 3 {
        gu(cv, 6, 7, 1, 1, INK); gu(cv, 9, 7, 1, 1, INK);
    } else {
        gu(cv, 6, 6, 1, 2, INK); gu(cv, 9, 6, 1, 2, INK);
    }
    if [0, 6, 10].contains(&scene) {
        gu(cv, 5, 5, 2, 1, INK); gu(cv, 9, 5, 2, 1, INK);
    }
    if mouth_v > 0.08 {
        let mh = if mouth_v > 0.55 { 2 } else { 1 };
        gu(cv, 7, 9, 2, mh, (190, 95, 105));
    } else {
        gu(cv, 7, 9, 2, 1, INK);
    }
    gu(cv, 6, 11, 3, 1, WHITE);
    gu(cv, 4, 12, 7, 10, DARK);
    gu(cv, 5, 22, 5, 2, DARK);
    gu(cv, 6, 18, 3, 2, (84, 90, 112));
    gu(cv, 2, 13, 2, 9, DARK); gu(cv, 2, 22, 2, 2, WHITE);
    if (1..=12).contains(&scene) {
        let lift = ((t * 3.6).sin() * 0.6).round() as i32;
        gu(cv, 11, 14 - lift, 6, 2, DARK);
        gu(cv, 17, 14 - lift, 2, 2, WHITE);
    } else {
        let wave = ((t * 7.0).sin() * 0.8).round() as i32;
        gu(cv, 11, 10, 2, 5, DARK);
        gu(cv, 12, 6 + wave, 2, 4, DARK);
        gu(cv, 12, 4 + wave, 2, 2, WHITE);
    }
    g(cv, 4, 24, 3, 21, (84, 90, 112));
    g(cv, 8, 24, 3, 21, (84, 90, 112));
    g(cv, 3, 45, 5, 2, CORAL);
    g(cv, 8, 45, 5, 2, CORAL);
    g(cv, 3, 47, 5, 1, WHITE);
    g(cv, 8, 47, 5, 1, WHITE);
}


fn questioner(cv: &mut Canvas, tex: &mut Texter, t: f32, frame: usize, mouth_v: f32, active: bool) {
    let cell = 6i32;
    let ox = 838i32;
    let feet = 1568i32;
    let oy = feet - 48 * cell;
    let sway = (t * 2.4 + 1.0).sin().round() as i32;
    let g = |cv: &mut Canvas, cx: i32, cy: i32, w: i32, h: i32, c: Col| {
        px(cv, ox + cx * cell, oy + cy * cell, w * cell, h * cell, c);
    };
    let gu = |cv: &mut Canvas, cx: i32, cy: i32, w: i32, h: i32, c: Col| {
        px(cv, ox + (cx + sway) * cell, oy + cy * cell, w * cell, h * cell, c);
    };
    cv.ellipse(ox as f32 + 42.0, feet as f32 + 8.0, 60.0, 10.0, (160, 150, 135), 0.35);
    gu(cv, 4, 2, 7, 2, (90, 140, 190)); gu(cv, 3, 4, 9, 7, (90, 140, 190));
    gu(cv, 5, 5, 6, 6, (255, 224, 196));
    if frame % 115 < 3 { gu(cv, 6, 8, 1, 1, INK); gu(cv, 9, 8, 1, 1, INK); }
    else { gu(cv, 6, 7, 1, 2, INK); gu(cv, 9, 7, 1, 2, INK); }
    if active && mouth_v > 0.08 {
        let mh = if mouth_v > 0.55 { 2 } else { 1 };
        gu(cv, 7, 10, 2, mh, (190, 95, 105));
    } else { gu(cv, 7, 10, 2, 1, INK); }
    gu(cv, 4, 12, 7, 10, (110, 170, 220));
    gu(cv, 5, 22, 5, 2, (90, 140, 190));
    // arm pointing left toward presenter when asking
    if active {
        let lift = ((t * 3.6).sin() * 0.6).round() as i32;
        gu(cv, -3, 14 - lift, 7, 2, (110, 170, 220));
        gu(cv, -5, 14 - lift, 2, 2, (255, 224, 196));
    } else {
        gu(cv, 11, 13, 2, 9, (110, 170, 220)); gu(cv, 11, 22, 2, 2, (255, 224, 196));
    }
    gu(cv, 2, 13, 2, 9, (110, 170, 220)); gu(cv, 2, 22, 2, 2, (255, 224, 196));
    g(cv, 4, 24, 3, 21, (70, 90, 130));
    g(cv, 8, 24, 3, 21, (70, 90, 130));
    g(cv, 3, 45, 5, 2, GOLD);
    g(cv, 8, 45, 5, 2, GOLD);
    g(cv, 3, 47, 5, 1, WHITE);
    g(cv, 8, 47, 5, 1, WHITE);
    if active {
        let bob = (t * 3.0).sin() * 8.0;
        cv.circle(ox as f32 + 8.0, oy as f32 - 52.0 + bob, 44.0, GOLD, 1.0);
        cv.poly(&[(ox as f32 + 28.0, oy as f32 - 22.0 + bob),
                  (ox as f32 + 58.0, oy as f32 - 28.0 + bob),
                  (ox as f32 + 44.0, oy as f32 + 8.0 + bob)], GOLD, 1.0);
        tex.center(cv, "?", ox as f32 + 8.0, oy as f32 - 52.0 + bob, 62.0, INK, 0.0);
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
            vec![("// email masuk", TOK_CMT)],
            vec![("From: ", TOK_VAR), ("\"Bank Aman\"", TOK_STR)],
            vec![("Subject: ", TOK_VAR), ("\"SELAMAT, menang hadiah!\"", TOK_STR)],
            vec![("hadiah", TOK_VAR), (" = ", CODE_TXT), ("true", TOK_KW),
                 (";  ", CODE_TXT), ("// beneran?", TOK_CMT)],
        ],
        1 => vec![
            vec![("// kita cek sendiri", TOK_CMT)],
            vec![("langkah", TOK_VAR), (" = [", CODE_TXT), ("1", TOK_NUM),
                 (", ", CODE_TXT), ("2", TOK_NUM), (", ", CODE_TXT),
                 ("3", TOK_NUM), (", ", CODE_TXT), ("4", TOK_NUM), ("]", CODE_TXT)],
            vec![("cek_header", TOK_FN), ("();  ", CODE_TXT), ("// gampang kok", TOK_CMT)],
        ],
        2 => vec![
            vec![("// buka header di Gmail", TOK_CMT)],
            vec![("1. ", TOK_NUM), ("buka emailnya", CODE_TXT)],
            vec![("2. ", TOK_NUM), ("ketuk titik tiga ", CODE_TXT), ("...", TOK_FN)],
            vec![("3. ", TOK_NUM), ("pilih ", CODE_TXT), ("\"Lihat detail\"", TOK_STR)],
            vec![("4. ", TOK_NUM), ("cek baris ini:", CODE_TXT)],
            vec![("   ", CODE_TXT), ("From", TOK_VAR), (" / ", CODE_TXT), ("Reply-To", TOK_VAR)],
            vec![("   ", CODE_TXT), ("Subject", TOK_VAR), (" / ", CODE_TXT), ("Date", TOK_VAR)],
        ],
        3 | 4 | 5 => vec![
            vec![("From: ", TOK_VAR), ("\"Bank Aman\"", TOK_STR)],
            vec![("  <hadiah@", CODE_TXT), ("bankk-aman.example", TOK_BAD), (">", CODE_TXT)],
            vec![("Reply-To:", TOK_VAR)],
            vec![("  <balas@", CODE_TXT), ("hadiah-cepat.example", TOK_BAD), (">", CODE_TXT)],
            vec![("Subject: ", TOK_VAR), ("\"SELAMAT, menang hadiah!\"", TOK_STR)],
            vec![("Date: ", TOK_VAR), ("Senin, pukul 08.15 WIB", CODE_TXT)],
            vec![("To: ", TOK_VAR), ("kamu@email.example", CODE_TXT)],
            vec![("// contoh fiktif, bukan bank asli", TOK_CMT)],
            vec![("resmi: @", TOK_OK), ("bank-aman.example", TOK_OK)],
        ],
        6 => vec![
            vec![("// bandingkan huruf demi huruf", TOK_CMT)],
            vec![("resmi: @", TOK_OK), ("bank-aman.example", TOK_OK)],
            vec![("palsu: @bank", CODE_TXT), ("k", TOK_BAD), ("-aman.example", TOK_BAD)],
            vec![("// beda satu huruf: ", TOK_CMT), ("\"k\"", TOK_STR)],
            vec![("// mirip, bukan berarti asli", TOK_CMT)],
        ],
        7 => vec![
            vec![("// langkah 2", TOK_CMT)],
            vec![("klik_link", TOK_VAR), (" = ", CODE_TXT), ("false", TOK_KW), (";", CODE_TXT)],
            vec![("klik_tombol", TOK_VAR), (" = ", CODE_TXT), ("false", TOK_KW), (";", CODE_TXT)],
        ],
        8 => vec![
            vec![("// buka sendiri", TOK_CMT)],
            vec![("aplikasi_resmi", TOK_FN), (".", CODE_TXT), ("buka", TOK_FN), ("();", CODE_TXT)],
            vec![("dari_email", TOK_VAR), (" = ", CODE_TXT), ("false", TOK_KW), (";", CODE_TXT)],
        ],
        9 => vec![
            vec![("// langkah 3", TOK_CMT)],
            vec![("bank_asli", TOK_TYPE), (".", CODE_TXT), ("minta", TOK_FN),
                 ("(", CODE_TXT), ("PIN", TOK_VAR), (", ", CODE_TXT),
                 ("OTP", TOK_VAR), (")", CODE_TXT)],
            vec![("  = ", CODE_TXT), ("false", TOK_KW), (";  ", CODE_TXT),
                 ("// tidak pernah", TOK_CMT)],
        ],
        10 => vec![
            vec![("// langkah 4", TOK_CMT)],
            vec![("Subject: ", TOK_VAR), ("\"SEGERA! akun diblokir!\"", TOK_STR)],
            vec![("mendesak", TOK_VAR), (" = ", CODE_TXT), ("true", TOK_KW),
                 (";  ", CODE_TXT), ("// tanda penipu", TOK_CMT)],
        ],
        11 => vec![
            vec![("// kalau masih ragu", TOK_CMT)],
            vec![("email", TOK_VAR), (".", CODE_TXT), ("hapus", TOK_FN), ("();", CODE_TXT)],
            vec![("tanya_keluarga", TOK_FN), ("();", CODE_TXT)],
            vec![("hubungi", TOK_FN), ("(", CODE_TXT), ("nomor_resmi", TOK_VAR), (");", CODE_TXT)],
        ],
        12 => vec![
            vec![("// ingat", TOK_CMT)],
            vec![("cek_header", TOK_FN), ("();", CODE_TXT)],
            vec![("jangan_klik_link", TOK_FN), ("();", CODE_TXT)],
        ],
        _ => vec![
            vec![("// terima kasih sudah menonton", TOK_CMT)],
            vec![("follow_me", TOK_FN), ("();", CODE_TXT)],
            vec![("edukasi", TOK_VAR), (".", CODE_TXT), ("bagikan", TOK_FN), ("();", CODE_TXT)],
        ],
    }
}

fn code_window(cv: &mut Canvas, tex: &mut Texter, d: &Data, scene: usize, t: f32, slide: f32) {
    let (cx, cy) = (540.0 + slide, 858.0);
    let (hw, hh) = (470.0f32, 420.0f32); // x 70..1010, y 470..1310
    let radius = 22.0f32; // 14px scaled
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
        2 => "cara-buka-header.txt",
        3 | 4 | 5 => "header-email.txt",
        6 => "bandingkan-domain.txt",
        _ => "cek-email.txt",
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
        3 => &[0, 1], 4 => &[2, 3], 5 => &[4, 5], 6 => &[1, 2], _ => &[],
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

// soft lively icon badge overlapping the window's top-right corner
fn icon_badge(cv: &mut Canvas, scene: usize, t: f32, slide: f32) {
    let bob = (t * 2.2).sin() * 9.0;
    let (cx, cy) = (958.0 + slide, 388.0 + bob);
    cv.circle(cx, cy, 84.0, (255, 240, 214), 0.55);
    cv.shadow_rrect(cx, cy, 66.0, 66.0, 66.0);
    cv.circle(cx, cy, 66.0, WHITE, 1.0);
    cv.sdf((cx - 70.0, cy - 70.0, cx + 70.0, cy + 70.0), (255, 149, 30), 1.0, |x, y| {
        let d = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
        (d - 66.0).abs() - 3.0
    });
    match scene {
        0 | 2 => envelope(cv, cx, cy, 46.0, 32.0, (238, 246, 255), (160, 205, 245)),
        1 | 3 => { magnifier(cv, cx - 6.0, cy - 6.0, 34.0); eye(cv, cx - 6.0, cy - 6.0, 24.0); }
        4 | 10 => warn_tri(cv, cx, cy, 40.0),
        5 => clock_icon(cv, cx, cy, 40.0, t),
        6 => eye(cv, cx, cy, 44.0),
        7 => link_icon(cv, cx, cy, 42.0, CORAL),
        8 | 12 => { shield(cv, cx, cy, 42.0, (110, 200, 155), (165, 228, 195));
                    check(cv, cx, cy - 3.0, 24.0, INK); }
        9 => lock(cv, cx, cy - 8.0, 40.0, GOLD),
        11 => trash_icon(cv, cx, cy, 42.0),
        _ => bell_icon(cv, cx, cy, 38.0, t),
    }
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
    (13, 1.0)
}

fn render_frame(d: &Data, tex: &mut Texter, pix: &mut Texter, bg: &[u8], frame: usize) -> Vec<u8> {
    let t = frame as f32 / FPS;
    let (scene, lt) = scene_at(d, t);
    let mut cv = Canvas { px: bg.to_vec(), tr: None };
    for (i, s) in TITLE.iter().enumerate() {
        let y = 196.0 + i as f32 * 78.0;
        pix.left(&mut cv, s, 116.0, y + 6.0, 34.0, CORAL, 2.0);
        pix.left(&mut cv, s, 110.0, y, 34.0, INK, 2.0);
    }
    let slide = if lt < 0.10 { (1.0 - ease(lt / 0.10)) * 260.0 } else { 0.0 };
    let floaty = (t * 1.6).sin() * 10.0;
    let pulse = 0.56 + (t * 2.0).sin() * 0.008;
    // soft pastel halo glow behind the central object, breathing gently
    let halo_r = 430.0 + (t * 1.6).sin() * 16.0;
    cv.circle(540.0 + slide, 890.0 + floaty, halo_r, (255, 240, 214), 0.45);
    cv.circle(540.0 + slide, 890.0 + floaty, halo_r * 0.72, (255, 228, 196), 0.35);
    // drifting soft dots for a living background
    for i in 0..7 {
        let dx = 150.0 + (i as f32) * 135.0 + ((t * 0.7 + i as f32 * 1.7).sin() * 14.0);
        let dy = 700.0 + ((i * 173) % 560) as f32 + ((t * 0.9 + i as f32).cos() * 18.0);
        let dc = [PINK, SKY, MINT, GOLD][i % 4];
        cv.circle(dx, dy, 9.0 + ((t * 2.0 + i as f32).sin() * 2.5).abs(), dc, 0.5);
    }
    let _ = (pulse, floaty, lt);
    code_window(&mut cv, tex, d, scene, t, slide);
    icon_badge(&mut cv, scene, t, slide);
    let step_no = match scene { 2 => Some("1"), 7 => Some("2"), 9 => Some("3"), 10 => Some("4"), _ => None };
    if let Some(n) = step_no {
        cv.circle(108.0, 432.0, 54.0, GOLD, 1.0);
        cv.circle(108.0, 432.0, 44.0, (255, 243, 214), 1.0);
        pix.center(&mut cv, n, 108.0, 432.0, 40.0, INK, 0.0);
    }
    if scene == 13 {
        pix.center(&mut cv, "FOLLOW ME", 546.0, 378.0, 56.0, CORAL, 2.0);
        pix.center(&mut cv, "FOLLOW ME", 540.0, 372.0, 56.0, INK, 2.0);
    }
    let mv = if frame < d.mouth.len() { d.mouth[frame] } else { 0.0 };
    let asking = scene == 0;
    presenter(&mut cv, t, frame, scene, if asking { 0.0 } else { mv });
    questioner(&mut cv, tex, t, frame, mv, asking);
    if scene < 13 {
        let (label, bgc) = if asking { ("tanya:", GOLD) } else { ("jawab:", (165, 228, 195)) };
        cv.rrect(185.0, 392.0, 78.0, 34.0, 30.0, bgc, 1.0);
        tex.center(&mut cv, label, 185.0, 392.0, 42.0, INK, 0.0);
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
    let out = format!("{}/EMAIL_PENIPUAN_1080x1920.mp4", base);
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
