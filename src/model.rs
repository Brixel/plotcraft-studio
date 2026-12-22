//! Geometry model: design items, the cut paths they produce, blade offset, overcut and nesting.
//! Values and rules come from MECHANICS.md (read out of the original's files and code).

use serde::{Deserialize, Serialize};

pub type Pt = (f64, f64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub pts: Vec<Pt>,
    pub closed: bool,
}

impl Path {
    pub fn bbox(&self) -> (Pt, Pt) {
        let mut lo = (f64::MAX, f64::MAX);
        let mut hi = (f64::MIN, f64::MIN);
        for &(x, y) in &self.pts {
            lo.0 = lo.0.min(x);
            lo.1 = lo.1.min(y);
            hi.0 = hi.0.max(x);
            hi.1 = hi.1.max(y);
        }
        (lo, hi)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Rect,
    Ellipse,
    Line,
    Text,
    Polyline,
    /// outlines taken in from a drawing file (SVG); each path is cut as one run
    Shapes,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: usize,
    pub kind: Kind,
    /// millimetres, measured from the media origin, Y up
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub pts: Vec<Pt>,
    pub text: String,
    pub group: usize,
    /// -1 = the built-in engraving strokes, 0.. = index in the list of TrueType fonts
    pub font: i32,
    /// text alignment: 0=left, 1=center, 2=right
    pub align: u8,
    /// used only by Kind::Shapes: the outlines themselves, already in millimetres
    pub paths: Vec<Path>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    /// 0 = cut, 1 = crease/mark (half cut), 2 = print
    pub mode: usize,
    pub force: f64,
    pub speed: f64,
    pub offset: f64,
    pub overcut: f64,
    pub enabled: bool,
}

impl Default for Group {
    fn default() -> Self {
        Group {
            name: "Cut".to_string(),
            mode: 0,
            force: 120.0,
            speed: 18.0,
            offset: 0.2,
            overcut: 0.2,
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Doc {
    pub items: Vec<Item>,
    pub groups: Vec<Group>,
    pub media_w: f64,
    pub media_h: f64,
    next_id: usize,
}

impl Default for Doc {
    fn default() -> Self {
        let mut d = Doc::empty();
        d.add_text("SIGN", 20.0, 60.0, 40.0, 0);
        d.add_rect(20.0, 70.0, 80.0, 30.0, 0);
        d.add_ellipse(120.0, 70.0, 60.0, 30.0, 0);
        d
    }
}

impl Doc {
    /// A blank sheet: nothing on it, one default cut group.
    pub fn empty() -> Doc {
        Doc {
            items: Vec::new(),
            groups: vec![Group::default()],
            media_w: 630.0,
            media_h: 400.0,
            next_id: 1,
        }
    }
}

impl Doc {
    fn take_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Build a plain item; the extra fields keep their empty defaults.
    fn plain(&mut self, kind: Kind, x: f64, y: f64, w: f64, h: f64, group: usize) -> Item {
        Item {
            id: self.take_id(),
            kind,
            x,
            y,
            w,
            h,
            pts: Vec::new(),
            text: String::new(),
            group,
            font: -1,
            align: 0,
            paths: Vec::new(),
        }
    }

    pub fn add_rect(&mut self, x: f64, y: f64, w: f64, h: f64, group: usize) {
        let it = self.plain(Kind::Rect, x, y, w, h, group);
        self.items.push(it);
    }

    pub fn add_ellipse(&mut self, x: f64, y: f64, w: f64, h: f64, group: usize) {
        let it = self.plain(Kind::Ellipse, x, y, w, h, group);
        self.items.push(it);
    }

    pub fn add_line(&mut self, a: Pt, b: Pt, group: usize) {
        let it = self.plain(Kind::Line, a.0, a.1, b.0 - a.0, b.1 - a.1, group);
        self.items.push(it);
    }

    pub fn add_text(&mut self, text: &str, x: f64, y: f64, size_mm: f64, group: usize) {
        self.add_text_font(text, x, y, size_mm, group, -1, 0);
    }

    /// Add a word written in one of the installed fonts (-1 = the built-in strokes).
    #[allow(clippy::too_many_arguments)]
    pub fn add_text_font(
        &mut self,
        text: &str,
        x: f64,
        y: f64,
        size_mm: f64,
        group: usize,
        font: i32,
        align: u8,
    ) {
        let id = self.take_id();
        let w = if font >= 0 {
            match crate::fontvec::get(font as usize) {
                Some(f) => crate::fontvec::face_width(f, text, size_mm),
                None => crate::strokefont::text_width(text, size_mm),
            }
        } else {
            crate::strokefont::text_width(text, size_mm)
        };
        self.items.push(Item {
            id,
            kind: Kind::Text,
            x,
            y,
            w,
            h: size_mm, // h = character size, not total block height
            pts: Vec::new(),
            text: text.to_string(),
            group,
            font,
            align,
            paths: Vec::new(),
        });
    }

    /// Add outlines taken in from a drawing file, moved so they start at (x, y).
    pub fn add_shapes(&mut self, paths: &[Path], x: f64, y: f64, group: usize) {
        if paths.is_empty() {
            return;
        }
        let pts: Vec<Pt> = paths.iter().flat_map(|p| p.pts.clone()).collect();
        let (lo, hi) = bbox_of(&pts);
        let id = self.take_id();
        self.items.push(Item {
            id,
            kind: Kind::Shapes,
            x,
            y,
            w: hi.0 - lo.0,
            h: hi.1 - lo.1,
            pts: Vec::new(),
            text: String::new(),
            group,
            font: -1,
            align: 0,
            paths: paths.to_vec(),
        });
    }

    pub fn add_polyline(&mut self, pts: Vec<Pt>, group: usize) {
        let (lo, hi) = bbox_of(&pts);
        let id = self.take_id();
        self.items.push(Item {
            id,
            kind: Kind::Polyline,
            x: lo.0,
            y: lo.1,
            w: hi.0 - lo.0,
            h: hi.1 - lo.1,
            pts,
            text: String::new(),
            group,
            font: -1,
            align: 0,
            paths: Vec::new(),
        });
    }

    pub fn item_bounding(&self, it: &Item) -> (f64, f64, f64, f64) {
        match it.kind {
            Kind::Rect | Kind::Ellipse => (
                it.x.min(it.x + it.w),
                it.y.min(it.y + it.h),
                it.x.max(it.x + it.w),
                it.y.max(it.y + it.h),
            ),
            Kind::Line => (
                it.x.min(it.x + it.w),
                it.y.min(it.y + it.h),
                it.x.max(it.x + it.w),
                it.y.max(it.y + it.h),
            ),
            Kind::Text => {
                // text does not fill its box the way a rectangle does, so use the real extents
                // of the drawn letters
                let pts: Vec<Pt> = self
                    .paths_of(it)
                    .iter()
                    .flat_map(|p| p.pts.clone())
                    .collect();
                if pts.is_empty() {
                    (it.x, it.y - it.h, it.x + it.w, it.y)
                } else {
                    let (lo, hi) = bbox_of(&pts);
                    (lo.0, lo.1, hi.0, hi.1)
                }
            }
            Kind::Shapes => {
                let pts: Vec<Pt> = it.paths.iter().flat_map(|p| p.pts.clone()).collect();
                let (lo, hi) = bbox_of(&pts);
                (it.x + lo.0, it.y + lo.1, it.x + hi.0, it.y + hi.1)
            }
            Kind::Polyline => {
                let (lo, hi) = bbox_of(&it.pts);
                (lo.0, lo.1, hi.0, hi.1)
            }
        }
    }

    pub fn hit(&self, it: &Item, p: Pt, tol_mm: f64) -> bool {
        let (x0, y0, x1, y1) = self.item_bounding(it);
        p.0 >= x0 - tol_mm && p.0 <= x1 + tol_mm && p.1 >= y0 - tol_mm && p.1 <= y1 + tol_mm
    }

    /// The box that holds every shape in the list, or nothing.
    pub fn box_of_ids(&self, ids: &[usize]) -> Option<(f64, f64, f64, f64)> {
        let mut b: Option<(f64, f64, f64, f64)> = None;
        for id in ids {
            if let Some(it) = self.items.iter().find(|i| i.id == *id) {
                let n = self.item_bounding(it);
                b = Some(match b {
                    None => n,
                    Some((a0, a1, a2, a3)) => (a0.min(n.0), a1.min(n.1), a2.max(n.2), a3.max(n.3)),
                });
            }
        }
        b
    }

    /// Grow or shrink the listed shapes so their shared box becomes `n`.
    pub fn resize_ids(&mut self, ids: &[usize], o: (f64, f64, f64, f64), n: (f64, f64, f64, f64)) {
        for it in &mut self.items {
            if ids.contains(&it.id) {
                resize_item(it, o, n);
            }
        }
    }

    /// Raw cut paths of one item, in millimetres.
    pub fn paths_of(&self, it: &Item) -> Vec<Path> {
        match it.kind {
            Kind::Rect => vec![Path {
                pts: vec![
                    (it.x, it.y),
                    (it.x + it.w, it.y),
                    (it.x + it.w, it.y + it.h),
                    (it.x, it.y + it.h),
                    (it.x, it.y),
                ],
                closed: true,
            }],
            Kind::Ellipse => {
                let n = 60;
                let cx = it.x + it.w / 2.0;
                let cy = it.y + it.h / 2.0;
                let mut pts = Vec::with_capacity(n + 1);
                for i in 0..=n {
                    let a = std::f64::consts::TAU * i as f64 / n as f64;
                    pts.push((cx + it.w / 2.0 * a.cos(), cy + it.h / 2.0 * a.sin()));
                }
                vec![Path { pts, closed: true }]
            }
            Kind::Line => vec![Path {
                pts: vec![(it.x, it.y), (it.x + it.w, it.y + it.h)],
                closed: false,
            }],
            Kind::Text => {
                let raw = if it.font >= 0 {
                    match crate::fontvec::get(it.font as usize) {
                        Some(f) => crate::fontvec::face_paths(f, &it.text, it.x, it.y, it.h, it.align).0,
                        None => crate::strokefont::text_paths(&it.text, it.x, it.y, it.h, it.align),
                    }
                } else {
                    crate::strokefont::text_paths(&it.text, it.x, it.y, it.h, it.align)
                };
                raw
            }
            Kind::Shapes => it
                .paths
                .iter()
                .map(|p| Path {
                    pts: p.pts.iter().map(|q| (q.0 + it.x, q.1 + it.y)).collect(),
                    closed: p.closed,
                })
                .collect(),
            Kind::Polyline => vec![Path {
                pts: it.pts.clone(),
                closed: false,
            }],
        }
    }
}

pub fn bbox_of(pts: &[Pt]) -> (Pt, Pt) {

    let mut lo = (f64::MAX, f64::MAX);
    let mut hi = (f64::MIN, f64::MIN);
    for &(x, y) in pts {
        lo.0 = lo.0.min(x);
        lo.1 = lo.1.min(y);
        hi.0 = hi.0.max(x);
        hi.1 = hi.1.max(y);
    }
    (lo, hi)
}

/// Blade-offset compensation. The knife trails its centre along the direction of travel, so a
/// closed outline is moved outward and its corners stretched along the bisector.
/// The rule is estimated (see MECHANICS.md §9); the distances are the original's own fields.
pub fn blade_offset(path: &Path, d: f64) -> Path {
    if d.abs() < 1e-9 || path.pts.len() < 3 || !path.closed {
        return path.clone();
    }
    let area = signed_area(&path.pts);
    // make the polygon run counter-clockwise so "left of an edge" is outward
    let mut pts: Vec<Pt> = path.pts.clone();
    if area < 0.0 {
        pts.pop(); // drop duplicated closing point
        pts.reverse();
        pts.push(pts[0]);
    }
    let n = pts.len() - 1;
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        let d1 = norm_dir((cur.0 - prev.0, cur.1 - prev.1));
        let d2 = norm_dir((next.0 - cur.0, next.1 - cur.1));
        let n1 = (-d1.1, d1.0);
        let n2 = (-d2.1, d2.0);
        let mut bis = (n1.0 + n2.0, n1.1 + n2.1);
        let bl = norm(bis);
        if bl < 1e-9 {
            out.push(cur);
            continue;
        }
        bis = (bis.0 / bl, bis.1 / bl);
        let dot = (n1.0 * n2.0 + n1.1 * n2.1).clamp(-1.0, 1.0);
        let half = ((1.0 + dot) / 2.0f64).sqrt().max(0.18); // cap very sharp corners
        let push = d / half;
        out.push((cur.0 + bis.0 * push, cur.1 + bis.1 * push));
    }
    out.push(out[0]);
    Path {
        pts: out,
        closed: true,
    }
}

fn norm(v: (f64, f64)) -> f64 {
    (v.0 * v.0 + v.1 * v.1).sqrt()
}

fn signed_area(pts: &[Pt]) -> f64 {
    let mut s = 0.0;
    let n = pts.len() - 1;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        s += a.0 * b.1 - b.0 * a.1;
    }
    s / 2.0
}

/// Overcut: run past the start and stop so a closed shape is cut through where the blade
/// started and finished.
pub fn overcut(path: &Path, amount: f64) -> Path {
    if amount.abs() < 1e-9 || !path.closed || path.pts.len() < 3 {
        return path.clone();
    }
    let pts = &path.pts;
    let n = pts.len() - 1;
    let start = pts[0];
    let dir_in = norm_dir((start.0 - pts[n - 1].0, start.1 - pts[n - 1].1));
    let dir_out = norm_dir((pts[1].0 - start.0, pts[1].1 - start.1));
    let mut out = Vec::with_capacity(n + 3);
    out.push((start.0 - dir_out.0 * amount, start.1 - dir_out.1 * amount));
    for i in 0..=n {
        out.push(pts[i]);
    }
    out.push((start.0 + dir_in.0 * amount, start.1 + dir_in.1 * amount));
    Path {
        pts: out,
        closed: false,
    }
}

fn norm_dir(v: (f64, f64)) -> (f64, f64) {
    let l = norm(v);
    if l < 1e-12 {
        (0.0, 0.0)
    } else {
        (v.0 / l, v.1 / l)
    }
}

/// Grow or shrink one shape so the box it lived in (`o`) becomes the box `n`, both in
/// millimetres: left, bottom, right, top.
pub fn resize_item(it: &mut Item, o: (f64, f64, f64, f64), n: (f64, f64, f64, f64)) {
    let ow = (o.2 - o.0).max(1e-6);
    let oh = (o.3 - o.1).max(1e-6);
    let sx = (n.2 - n.0) / ow;
    let sy = (n.3 - n.1) / oh;
    let mp = |p: Pt| -> Pt { (n.0 + (p.0 - o.0) * sx, n.1 + (p.1 - o.1) * sy) };
    match it.kind {
        Kind::Rect | Kind::Ellipse | Kind::Line => {
            let a = mp((it.x, it.y));
            it.x = a.0;
            it.y = a.1;
            it.w *= sx;
            it.h *= sy;
        }
        Kind::Text => {
            let a = mp((it.x, it.y));
            it.x = a.0;
            it.y = a.1;
            it.h = (it.h * sy).max(1.0);
            // the drawn width follows the new size, so the border matches what is cut
            it.w = if it.font >= 0 {
                match crate::fontvec::get(it.font as usize) {
                    Some(f) => crate::fontvec::face_width(f, &it.text, it.h),
                    None => crate::strokefont::text_width(&it.text, it.h),
                }
            } else {
                crate::strokefont::text_width(&it.text, it.h)
            };
        }
        Kind::Polyline => {
            for p in &mut it.pts {
                *p = mp(*p);
            }
            let (lo, hi) = bbox_of(&it.pts);
            it.x = lo.0;
            it.y = lo.1;
            it.w = hi.0 - lo.0;
            it.h = hi.1 - lo.1;
        }
        Kind::Shapes => {
            let mut all: Vec<Path> = Vec::with_capacity(it.paths.len());
            for p in &it.paths {
                all.push(Path {
                    pts: p
                        .pts
                        .iter()
                        .map(|q| mp((q.0 + it.x, q.1 + it.y)))
                        .collect(),
                    closed: p.closed,
                });
            }
            let flat: Vec<Pt> = all.iter().flat_map(|p| p.pts.clone()).collect();
            let (lo, hi) = bbox_of(&flat);
            it.x = lo.0;
            it.y = lo.1;
            it.w = hi.0 - lo.0;
            it.h = hi.1 - lo.1;
            for p in &mut all {
                for q in &mut p.pts {
                    q.0 -= lo.0;
                    q.1 -= lo.1;
                }
            }
            it.paths = all;
        }
    }
}

/// Shapes that sit inside other shapes are cut first (the original's own option text:
/// "the holes inside each shape will be cutout first").
pub fn innermost_first(paths: &[Path]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..paths.len()).collect();
    let depth: Vec<usize> = paths
        .iter()
        .map(|p| {
            let (lo, _) = p.bbox();
            let mid = path_mid(p);
            paths
                .iter()
                .filter(|q| {
                    let (a, b) = q.bbox();
                    mid.0 >= a.0 + 0.01
                        && mid.0 <= b.0 - 0.01
                        && mid.1 >= a.1 + 0.01
                        && mid.1 <= b.1 - 0.01
                        && !(lo.0 >= a.0 - 0.01 && lo.1 >= a.1 - 0.01)
                })
                .count()
        })
        .collect();
    order.sort_by_key(|&i| std::cmp::Reverse(depth[i]));
    order
}

fn path_mid(p: &Path) -> Pt {
    let (lo, hi) = p.bbox();
    ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0)
}

/// Shelf packing so several colour groups share one length of vinyl
/// ("Nest all groups in current color to save vinyl").
pub fn nest(boxes: &[(f64, f64, f64, f64)], media_w: f64, margin: f64) -> Vec<(f64, f64)> {
    let mut idx: Vec<usize> = (0..boxes.len()).collect();
    idx.sort_by(|&a, &b| {
        (boxes[b].3 - boxes[b].1)
            .partial_cmp(&(boxes[a].3 - boxes[a].1))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut placed = vec![(0.0, 0.0); boxes.len()];
    let mut x = margin;
    let mut y = margin;
    let mut row_h = 0.0;
    for &i in &idx {
        let (x0, y0, x1, y1) = boxes[i];
        let w = x1 - x0;
        let h = y1 - y0;
        if x > margin && x + w > media_w - margin {
            x = margin;
            y += row_h + margin;
            row_h = 0.0;
        }
        placed[i] = (x - x0, y - y0);
        x += w + margin;
        row_h = row_h.max(h);
    }
    placed
}
