//! Small hand-drawn vector icons for the buttons, so the toolbar needs no words.
//! The shapes are plain data (lines, boxes, circles in a 0..1 box), so the same icon can be
//! painted into the window by egui and into the saved picture by our own pixel writer.

use eframe::egui;

#[derive(Clone, Copy)]
pub enum Piece {
    /// a straight line between two points
    Seg(f32, f32, f32, f32),
    /// an outlined box
    Box(f32, f32, f32, f32),
    /// an outlined circle: centre and radius, in the same 0..1 space
    Circle(f32, f32, f32),
    /// an open or closed polyline
    Path(&'static [(f32, f32)], bool),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    New,
    Open,
    Save,
    Cut,
    Export,
    Reset,
    TestSquare,
    WidthTest,
    Port,
    Import,
    Select,
    Rect,
    Ellipse,
    Line,
    Text,
    Freehand,
    CropMarks,
    Gear,
    Settings,
    Undo,
    Redo,
    SelectAll,
    About,
}

/// The shapes of one icon, in a unit square (0 = left/top, 1 = right/bottom).
pub fn shapes(kind: Icon) -> Vec<Piece> {
    use Piece::*;
    let v: Vec<Piece> = match kind {
        Icon::New => vec![
            // a sheet of vinyl with a folded corner, and a plus on it
            Path(
                &[
                    (0.22, 0.10),
                    (0.66, 0.10),
                    (0.82, 0.28),
                    (0.82, 0.90),
                    (0.22, 0.90),
                ],
                true,
            ),
            Path(&[(0.66, 0.10), (0.66, 0.28), (0.82, 0.28)], false),
            Seg(0.38, 0.58, 0.66, 0.58),
            Seg(0.52, 0.44, 0.52, 0.72),
        ],
        Icon::Open => vec![
            // an open folder
            Path(&[(0.10, 0.30), (0.38, 0.30), (0.46, 0.22), (0.10, 0.22)], true),
            Path(
                &[(0.10, 0.30), (0.10, 0.84), (0.90, 0.84), (0.82, 0.42), (0.20, 0.42)],
                false,
            ),
        ],
        Icon::Save => vec![
            // a floppy disk: outline, label, shutter
            Path(
                &[
                    (0.14, 0.14),
                    (0.76, 0.14),
                    (0.86, 0.24),
                    (0.86, 0.86),
                    (0.14, 0.86),
                ],
                true,
            ),
            Box(0.30, 0.56, 0.70, 0.86),
            Seg(0.34, 0.14, 0.34, 0.34),
            Seg(0.56, 0.14, 0.56, 0.34),
        ],
        Icon::Cut => vec![
            // scissors: two rings and crossing blades
            Circle(0.32, 0.74, 0.11),
            Circle(0.68, 0.74, 0.11),
            Seg(0.38, 0.66, 0.80, 0.14),
            Seg(0.62, 0.66, 0.20, 0.14),
        ],
        Icon::Export => vec![
            // send the job out to a file: arrow down into a tray
            Seg(0.50, 0.10, 0.50, 0.60),
            Seg(0.50, 0.60, 0.34, 0.44),
            Seg(0.50, 0.60, 0.66, 0.44),
            Path(&[(0.16, 0.66), (0.16, 0.88), (0.84, 0.88), (0.84, 0.66)], false),
        ],
        Icon::Reset => {
            // circular arrow with a head
            const ARC: &[(f32, f32)] = &[
                (0.745, 0.295),
                (0.659, 0.222),
                (0.554, 0.185),
                (0.443, 0.185),
                (0.338, 0.224),
                (0.253, 0.296),
                (0.199, 0.393),
                (0.180, 0.503),
                (0.200, 0.612),
                (0.257, 0.708),
                (0.343, 0.779),
                (0.448, 0.816),
                (0.560, 0.814),
                (0.664, 0.775),
                (0.748, 0.702),
            ];
            vec![
                Path(ARC, false),
                Seg(0.748, 0.702, 0.614, 0.742),
                Seg(0.748, 0.702, 0.788, 0.568),
            ]
        }
        Icon::TestSquare => vec![Box(0.20, 0.20, 0.80, 0.80)],
        Icon::WidthTest => vec![
            // measure across the vinyl
            Seg(0.12, 0.50, 0.88, 0.50),
            Seg(0.24, 0.36, 0.12, 0.50),
            Seg(0.24, 0.64, 0.12, 0.50),
            Seg(0.76, 0.36, 0.88, 0.50),
            Seg(0.76, 0.64, 0.88, 0.50),
            Seg(0.12, 0.18, 0.12, 0.82),
            Seg(0.88, 0.18, 0.88, 0.82),
        ],
        Icon::Port => vec![

            // a plug
            Box(0.26, 0.22, 0.74, 0.56),
            Seg(0.40, 0.56, 0.40, 0.74),
            Seg(0.60, 0.56, 0.60, 0.74),
            Seg(0.50, 0.22, 0.50, 0.08),
        ],
        Icon::Import => vec![
            // a page with an arrow coming into it
            Path(
                &[
                    (0.16, 0.14),
                    (0.62, 0.14),
                    (0.84, 0.36),
                    (0.84, 0.86),
                    (0.16, 0.86),
                    (0.16, 0.14),
                ],
                true,
            ),
            Seg(0.28, 0.56, 0.62, 0.56),
            Seg(0.50, 0.44, 0.62, 0.56),
            Seg(0.50, 0.68, 0.62, 0.56),
        ],
        Icon::Select => vec![Path(
            &[
                (0.26, 0.12),
                (0.26, 0.78),
                (0.42, 0.64),
                (0.54, 0.90),
                (0.64, 0.86),
                (0.52, 0.60),
                (0.74, 0.58),
            ],
            true,
        )],
        Icon::Rect => vec![Box(0.16, 0.26, 0.84, 0.74)],
        Icon::Ellipse => vec![Circle(0.5, 0.5, 0.33)],
        Icon::Line => vec![Seg(0.18, 0.82, 0.82, 0.18)],
        Icon::Text => vec![
            // the letter T
            Seg(0.20, 0.20, 0.80, 0.20),
            Seg(0.50, 0.20, 0.50, 0.86),
            Seg(0.34, 0.86, 0.66, 0.86),
        ],
        Icon::Freehand => {
            const P: &[(f32, f32)] = &[
                (0.12, 0.50),
                (0.17, 0.33),
                (0.26, 0.24),
                (0.36, 0.30),
                (0.44, 0.47),
                (0.52, 0.66),
                (0.62, 0.75),
                (0.72, 0.68),
                (0.80, 0.51),
                (0.88, 0.34),
            ];
            vec![Path(P, false)]
        }
        Icon::CropMarks => vec![
            // registration marks: four corner brackets
            Seg(0.22, 0.22, 0.42, 0.22),
            Seg(0.22, 0.22, 0.22, 0.42),
            Seg(0.78, 0.22, 0.58, 0.22),
            Seg(0.78, 0.22, 0.78, 0.42),
            Seg(0.22, 0.78, 0.42, 0.78),
            Seg(0.22, 0.78, 0.22, 0.58),
            Seg(0.78, 0.78, 0.58, 0.78),
            Seg(0.78, 0.78, 0.78, 0.58),
        ],
        Icon::Gear => {
            let mut v = vec![Circle(0.5, 0.5, 0.18), Circle(0.5, 0.5, 0.34)];
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0;
                v.push(Seg(
                    0.5 + 0.28 * a.cos(),
                    0.5 - 0.28 * a.sin(),
                    0.5 + 0.44 * a.cos(),
                    0.5 - 0.44 * a.sin(),
                ));
            }
            v
        }
        Icon::Settings => vec![
            // three sliding controls: a bar with a knob on it, at three heights
            Seg(0.14, 0.28, 0.86, 0.28),
            Circle(0.36, 0.28, 0.09),
            Seg(0.14, 0.5, 0.86, 0.5),
            Circle(0.64, 0.5, 0.09),
            Seg(0.14, 0.72, 0.86, 0.72),
            Circle(0.46, 0.72, 0.09),
        ],
        Icon::Undo => vec![
            // an arrow turning back to the left
            Path(
                &[
                    (0.80, 0.66),
                    (0.74, 0.44),
                    (0.60, 0.32),
                    (0.42, 0.28),
                    (0.26, 0.34),
                ],
                false,
            ),
            Seg(0.26, 0.34, 0.30, 0.20),
            Seg(0.26, 0.34, 0.42, 0.36),
        ],
        Icon::Redo => vec![
            // an arrow turning on to the right
            Path(
                &[
                    (0.20, 0.66),
                    (0.26, 0.44),
                    (0.40, 0.32),
                    (0.58, 0.28),
                    (0.74, 0.34),
                ],
                false,
            ),
            Seg(0.74, 0.34, 0.70, 0.20),
            Seg(0.74, 0.34, 0.58, 0.36),
        ],
        Icon::SelectAll => vec![
            // a dashed box with four arrows inside
            Seg(0.14, 0.14, 0.34, 0.14),
            Seg(0.66, 0.14, 0.86, 0.14),
            Seg(0.86, 0.14, 0.86, 0.34),
            Seg(0.86, 0.66, 0.86, 0.86),
            Seg(0.86, 0.86, 0.66, 0.86),
            Seg(0.34, 0.86, 0.14, 0.86),
            Seg(0.14, 0.86, 0.14, 0.66),
            Seg(0.14, 0.34, 0.14, 0.14),
            Seg(0.36, 0.50, 0.64, 0.50),
            Seg(0.36, 0.50, 0.46, 0.40),
            Seg(0.36, 0.50, 0.46, 0.60),
            Seg(0.64, 0.50, 0.54, 0.40),
            Seg(0.64, 0.50, 0.54, 0.60),
        ],
        Icon::About => vec![
            // a circle with an "i" inside
            Path(
                &[
                    (0.50, 0.08), (0.72, 0.14), (0.86, 0.28), (0.92, 0.50),
                    (0.86, 0.72), (0.72, 0.86), (0.50, 0.92), (0.28, 0.86),
                    (0.14, 0.72), (0.08, 0.50), (0.14, 0.28), (0.28, 0.14),
                ],
                true,
            ),
            Seg(0.50, 0.38, 0.50, 0.42),
            Seg(0.50, 0.50, 0.50, 0.74),
        ],
    };
    v
}

/// Paint one icon into the window inside `r`.
pub fn paint(p: &egui::Painter, r: egui::Rect, col: egui::Color32, kind: Icon) {
    let w = (r.width().min(r.height())) * 0.075;
    let s = egui::Stroke::new(w.max(1.0), col);
    let pt = |fx: f32, fy: f32| egui::pos2(r.min.x + fx * r.width(), r.min.y + fy * r.height());
    for piece in shapes(kind) {
        match piece {
            Piece::Seg(a, b, c, d) => {
                p.line_segment([pt(a, b), pt(c, d)], s);
            }
            Piece::Box(a, b, c, d) => {
                p.rect_stroke(
                    egui::Rect::from_min_max(pt(a, b), pt(c, d)),
                    1.0,
                    s,
                );
            }
            Piece::Circle(cx, cy, rad) => {
                p.circle_stroke(pt(cx, cy), rad * r.width(), s);
            }
            Piece::Path(pts, closed) => {
                let v: Vec<egui::Pos2> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
                if closed {
                    p.add(egui::Shape::closed_line(v, s));
                } else {
                    p.add(egui::Shape::line(v, s));
                }
            }
        }
    }
}

/// Paint one icon into a plain pixel picture, inside the box x0..x1, y0..y1.
pub fn paint_pixels(
    img: &mut [u8],
    w: usize,
    h: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    col: (u8, u8, u8),
    kind: Icon,
) {
    let px = |fx: f32, fy: f32| (x0 + fx * (x1 - x0), y0 + fy * (y1 - y0));
    for piece in shapes(kind) {
        match piece {
            Piece::Seg(a, b, c, d) => {
                let (ax, ay) = px(a, b);
                let (cx, cy) = px(c, d);
                crate::line(img, w, h, ax, ay, cx, cy, col);
            }
            Piece::Box(a, b, c, d) => {
                let (ax, ay) = px(a, b);
                let (cx, cy) = px(c, d);
                crate::line(img, w, h, ax, ay, cx, ay, col);
                crate::line(img, w, h, cx, ay, cx, cy, col);
                crate::line(img, w, h, cx, cy, ax, cy, col);
                crate::line(img, w, h, ax, cy, ax, ay, col);
            }
            Piece::Circle(cx, cy, rad) => {
                let (ccx, ccy) = px(cx, cy);
                let rr = rad * (x1 - x0);
                let mut pts: Vec<(f32, f32)> = Vec::new();
                let mut a = 0.0f32;
                while a <= std::f32::consts::TAU + 0.01 {
                    pts.push((ccx + rr * a.cos(), ccy - rr * a.sin()));
                    a += 0.25;
                }
                for p in pts.windows(2) {
                    crate::line(img, w, h, p[0].0, p[0].1, p[1].0, p[1].1, col);
                }
            }
            Piece::Path(pts, _) => {
                for p in pts.windows(2) {
                    let (ax, ay) = px(p[0].0, p[0].1);
                    let (bx, by) = px(p[1].0, p[1].1);
                    crate::line(img, w, h, ax, ay, bx, by, col);
                }
            }
        }
    }
}

/// A square button that shows an icon and explains itself when you hover over it.
pub struct IconButton {
    pub kind: Icon,
    pub size: f32,
    pub tip: String,
    pub selected: bool,
}

impl IconButton {
    pub fn new(kind: Icon, tip: impl Into<String>) -> Self {
        IconButton {
            kind,
            size: 30.0,
            tip: tip.into(),
            selected: false,
        }
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
}

impl egui::Widget for IconButton {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let pad = 4.0;
        let (rect, resp) =
            ui.allocate_exact_size(egui::Vec2::splat(self.size + pad), egui::Sense::click());
        let v = &ui.style().visuals.widgets;
        let st = if self.selected || resp.highlighted() {
            &v.open
        } else if resp.hovered() {
            &v.hovered
        } else {
            &v.inactive
        };
        let inner = rect.shrink(pad * 0.5);
        ui.painter().rect(inner, 5.0, st.weak_bg_fill, st.bg_stroke);
        if self.selected {
            ui.painter().rect(
                inner.shrink(2.0),
                4.0,
                egui::Color32::from_rgb(38, 74, 110),
                egui::Stroke::new(1.0_f32, st.fg_stroke.color),
            );
        }
        let box_size = inner.width().min(inner.height()) * 0.82;
        let centre = inner.center();
        let icon_rect = egui::Rect::from_min_max(
            centre - egui::Vec2::splat(box_size * 0.5),
            centre + egui::Vec2::splat(box_size * 0.5),
        );
        paint(ui.painter(), icon_rect, st.fg_stroke.color, self.kind);
        resp.on_hover_text(self.tip)
    }
}
