//! TrueType outline fonts, turned into cut lines.
//!
//! A font file holds drawing instructions (lines and curves) for every letter. We read those
//! instructions and flatten the curves into short straight steps, because a vinyl knife can only
//! follow straight moves between two cuts. The result is the same kind of path a rectangle makes,
//! so it goes through the same offset, overcut and command-building code.
//!
//! Only the plain outline tables are read: TrueType glyph outlines and the horizontal advance
//! widths. Hinting, kerning and colour fonts are ignored on purpose - none of them matter when a
//! blade is following the outline.

use crate::model::Path;
use std::sync::OnceLock;

/// One font file that was read in, with a friendly name for the list in the window.
pub struct FontFace {
    pub name: String,
    data: Vec<u8>,
}

static TABLE: OnceLock<Vec<FontFace>> = OnceLock::new();

/// Look up a font by its index in the list. The reference stays valid for the whole run.
pub fn get(index: usize) -> Option<&'static FontFace> {
    TABLE.get().and_then(|v| v.get(index))
}

pub fn count() -> usize {
    TABLE.get().map(|v| v.len()).unwrap_or(0)
}

pub fn name(index: usize) -> String {

    get(index)
        .map(|f| f.name.clone())
        .unwrap_or_else(|| "engraving font".to_string())
}

/// The names of every font the app can cut text with, in list order.
pub fn names() -> Vec<String> {
    TABLE
        .get()
        .map(|v| v.iter().map(|f| f.name.clone()).collect())
        .unwrap_or_default()
}

/// Read the fonts once, before the window is built.
pub fn init() {
    let _ = TABLE.set(scan());
}

/// Name of the first font that has lower-case letters, used as the default.
pub fn default_index() -> usize {
    let n = count();
    for i in 0..n {
        if let Some(f) = get(i) {
            if face_width(f, "Rg", 10.0) > 0.0 {
                return i;
            }
        }
    }
    0
}

fn looks_like_ttf(data: &[u8]) -> bool {
    matches!(
        data.get(0..4),
        Some([0x00, 0x01, 0x00, 0x00]) | Some([0x4f, 0x54, 0x54, 0x4f]) | Some([0x74, 0x72, 0x75, 0x65])
    )
}

fn scan() -> Vec<FontFace> {
    // fontconfig is the normal way to find installed fonts; if it is missing we fall back to the
    // usual folders
    let mut found: Vec<String> = Vec::new();
    if let Ok(out) = std::process::Command::new("fc-list")
        .arg("--format")
        .arg("%{file}\n")
        .output()
    {
        if out.status.success() {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let l = line.trim();
                if l.to_lowercase().ends_with(".ttf") || l.to_lowercase().ends_with(".otf") {
                    found.push(l.to_string());
                }
            }
        }
    }
    if found.is_empty() {
        for dir in ["/usr/share/fonts", "/usr/local/share/fonts"] {
            walk(dir, 4, &mut found);
        }
    }
    found.sort();
    found.dedup();

    let mut faces: Vec<FontFace> = Vec::new();
    for path in found {
        if faces.len() >= 64 {
            break;
        }
        if let Ok(data) = std::fs::read(&path) {
            if data.len() > 4_000_000 || !looks_like_ttf(&data) {
                continue;
            }
            if let Ok(f) = ttf_parser::Face::parse(&data, 0) {
                let mut n = f
                    .names()
                    .into_iter()
                    .filter(|x| x.name_id == ttf_parser::name_id::FULL_NAME)
                    .filter_map(|x| x.to_string())
                    .next()
                    .unwrap_or_else(|| {
                        std::path::Path::new(&path)
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "font".to_string())
                    });
                n = n.trim().to_string();
                if n.is_empty() {
                    continue;
                }
                faces.push(FontFace { name: n, data });
            }
        }
    }
    faces
}

fn walk(dir: &str, depth: usize, out: &mut Vec<String>) {
    if depth == 0 {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p.to_string_lossy(), depth - 1, out);
            } else {
                let l = p.to_string_lossy().to_lowercase();
                if l.ends_with(".ttf") || l.ends_with(".otf") {
                    out.push(p.to_string_lossy().to_string());
                }
            }
        }
    }
}

/// Collects one glyph's outlines as point lists.
struct ToPts {
    pts: Vec<(f32, f32)>,
    closed: bool,
    out: Vec<Path>,
}

impl ToPts {
    fn finish(&mut self) {
        if self.pts.len() > 2 {
            // close the ring if the last point is not the first
            let (a, b) = (self.pts[0], self.pts[self.pts.len() - 1]);
            if (a.0 - b.0).abs() + (a.1 - b.1).abs() > 0.5 {
                self.pts.push(a);
            } else {
                self.closed = true;
            }
            let pts = std::mem::take(&mut self.pts);
            self.out.push(Path {
                pts: pts.iter().map(|p| (p.0 as f64, p.1 as f64)).collect(),
                closed: true,
            });
        }
        self.pts.clear();
        self.closed = false;
    }
}

impl ttf_parser::OutlineBuilder for ToPts {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish();
        self.pts.push((x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pts.push((x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (sx, sy) = *self.pts.last().unwrap_or(&(0.0, 0.0));
        let steps = curve_steps((sx - x1).abs() + (sy - y1).abs() + (x1 - x).abs() + (y - y1).abs());
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            self.pts.push((
                u * u * sx + 2.0 * u * t * x1 + t * t * x,
                u * u * sy + 2.0 * u * t * y1 + t * t * y,
            ));
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (sx, sy) = *self.pts.last().unwrap_or(&(0.0, 0.0));
        let steps = curve_steps(
            (sx - x1).abs()
                + (x1 - x2).abs()
                + (x2 - x).abs()
                + (sy - y1).abs()
                + (y1 - y2).abs()
                + (y2 - y).abs(),
        );
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            self.pts.push((
                u * u * u * sx + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * x,
                u * u * u * sy + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * y,
            ));
        }
    }
    fn close(&mut self) {
        self.closed = true;
        self.finish();
    }
}

fn curve_steps(len: f32) -> usize {
    (len as usize / 40).clamp(6, 28)
}

/// Draw text with a TrueType font. `x`/`y` in millimetres is the baseline start (where a letter
/// sits on the line), `size_mm` is the letter height. Returns the outlines and how wide the word
/// came out, so the design knows its size.
pub fn face_paths(face: &FontFace, text: &str, x: f64, y: f64, size_mm: f64, align: u8) -> (Vec<Path>, f64) {
    let tt = match ttf_parser::Face::parse(&face.data, 0) {
        Ok(f) => f,
        Err(_) => return (Vec::new(), 0.0),
    };
    let upem = tt.units_per_em() as f64;
    if upem <= 0.0 {
        return (Vec::new(), 0.0);
    }
    let s = size_mm / upem;
    let line_h = upem * 1.4; // line spacing in font units

    // compute per-line widths for alignment
    let lines: Vec<&str> = text.split('\n').collect();
    let mut line_widths = Vec::with_capacity(lines.len());
    let mut max_pen = 0.0f64;
    for line in &lines {
        let mut w = 0.0f64;
        for ch in line.chars() {
            if ch == ' ' {
                w += tt.glyph_hor_advance(tt.glyph_index(' ').unwrap_or_default()).unwrap_or(0) as f64;
            } else {
                let gid = tt.glyph_index(ch).unwrap_or_default();
                w += tt.glyph_hor_advance(gid).unwrap_or(0) as f64;
            }
        }
        line_widths.push(w);
        if w > max_pen {
            max_pen = w;
        }
    }

    let mut out: Vec<Path> = Vec::new();
    let mut line_y = y; // doc Y-up: first line at y, subsequent lines go DOWN
    for (li, line) in lines.iter().enumerate() {
        // per-line X offset for alignment
        let offset = match align {
            1 => (max_pen - line_widths[li]) / 2.0,  // centre
            2 => max_pen - line_widths[li],           // right
            _ => 0.0,                                 // left
        };
        let mut pen = offset;
        for ch in line.chars() {
            if ch == ' ' {
                pen += tt.glyph_hor_advance(tt.glyph_index(' ').unwrap_or_default()).unwrap_or(0) as f64;
                continue;
            }
            let gid = match tt.glyph_index(ch) {
                Some(g) => g,
                None => continue,
            };
            let mut b = ToPts {
                pts: Vec::new(),
                closed: false,
                out: Vec::new(),
            };
            tt.outline_glyph(gid, &mut b);
            b.finish();
            for p in b.out {
                out.push(Path {
                    pts: p
                        .pts
                        .iter()
                        .map(|&(px, py)| (x + (pen + px) * s, line_y + py * s))
                        .collect(),
                    closed: true,
                });
            }
            pen += tt.glyph_hor_advance(gid).unwrap_or(0) as f64;
        }
        line_y -= line_h * s; // go down in doc space
    }
    (out, max_pen * s)
}

/// Width of a word in millimetres, used to size the design item before it is drawn.
pub fn face_width(face: &FontFace, text: &str, size_mm: f64) -> f64 {
    face_paths(face, text, 0.0, 0.0, size_mm, 0).1
}
