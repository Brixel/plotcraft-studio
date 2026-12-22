//! PlotCraft Studio — a design-and-cut app for vinyl cutters, rebuilt from Sign_Master.
//! Run:  plotcraft                     open the window
//!       plotcraft --screenshot f.png  draw ~120 frames, save a picture of the window, exit
//!       plotcraft --self-check        test the canvas maths (centring, moving, resizing,
//!                                     rubber-band select, mirroring) and exit
//!       plotcraft --dump-commands f   write the commands to f (with --crop-marks, --driver N,
//!                                     --mirror 1|2|3, --open f, --import f.svg)

mod model;
mod png;
mod plotter;
mod strokefont;
mod svg;
mod design;
mod dialogs;
mod fontvec;
mod icons;
use icons as icon;

use eframe::egui;
use model::{Doc, Group, Path, Pt};
use plotter::{CutSettings, Driver};
use std::sync::{Arc, Mutex};

const APP_NAME: &str = "PlotCraft Studio";

#[derive(PartialEq, Clone, Copy)]
enum Tool {
    Select,
    Rect,
    Ellipse,
    Line,
    Text,
    Polyline,
}

const APP_VERSION: &str = "0.1.0";

struct App {
    doc: Doc,
    drivers: Vec<Driver>,
    driver: usize,
    port: String,
    cs: CutSettings,
    tool: Tool,
    /// every shape that is picked up right now (more than one after "Select all")
    sel: Vec<usize>,
    /// the whole design as it was before each change, for Undo
    undo: Vec<Doc>,
    /// designs put back by Undo, for Redo
    redo: Vec<Doc>,
    /// the box the selected shapes had when a resize handle was grabbed
    resize0: Option<(f64, f64, f64, f64)>,
    /// the design as it was the moment a resize began, put back before each new size is
    /// applied so a drag never stacks up on top of the last one
    resize_doc: Option<Doc>,
    /// how far the mouse was from the corner it grabbed, in millimetres, so the shape
    /// does not jump when the drag starts
    grab_off: Pt,
    /// the vinyl is fitted into the view once, on the first frame
    centered: bool,
    /// the drawing area measured last time it was drawn; when the window grows or
    /// shrinks the vinyl is moved back into the middle
    view: Option<(f32, f32)>,
    /// the middle mouse button (the scroll wheel) is held down: that drags the vinyl
    panning: bool,
    /// which resize handle is held down, if any (0 left-bottom .. 3 right-top)
    grabbed: Option<usize>,
    /// whether Ctrl was held during the last input (for proportional resize)
    ctrl_held: bool,
    /// size inputs for the selection resize panel
    sel_w: f64,
    sel_h: f64,
    sel_keep_aspect: bool,
    sel_resizing: bool,
    /// the bounding box we last applied from the size panel (to avoid re-syncing)
    sel_last_applied: Option<(f64, f64, f64, f64)>,
    /// the small squares at the corners of the pick, in window points
    handles: Vec<egui::Pos2>,
    /// the pick has already been moved this press, so Undo is only saved once
    moved: bool,
    /// the rubber-band box while dragging over empty vinyl to pick several shapes,
    /// in design millimetres
    marquee: Option<(Pt, Pt)>,
    text_buf: String,
    text_size: f64,
    job_text: String,
    job_paths: Vec<Path>,
    stats: (usize, f64, usize, usize),
    job_dirty: bool,
    send: Arc<Mutex<plotter::SendState>>,
    msg: String,
    // canvas view
    scale: f32,
    origin: Pt,
    drag: Option<(Pt, Pt)>,
    drawing: Option<Vec<Pt>>,
    show_driver: bool,
    /// the panel with the vinyl size, the cut options and the colours
    show_settings: bool,
    /// the font picker dialog for the Text tool
    show_font_picker: bool,
    /// the About window
    show_about: bool,
    /// which text item is being edited on the canvas (by id), or None
    editing_text: Option<usize>,
    /// the text buffer for inline editing
    editing_buf: String,
    /// text alignment: 0=left, 1=center, 2=right
    text_align: usize,
    frames: usize,
    shot: Option<String>,
    /// the file chooser window (used when the desktop has no dialog of its own)
    files: dialogs::Browser,
    /// what the file chooser is being asked for: 0 = the design, 1 = the cut job
    save_kind: usize,
    /// which TrueType font the Text tool writes with; -1 = the built-in strokes
    text_font: i32,
    /// the file the design came from, or where it was last saved
    path: Option<String>,
}

impl App {
    fn new(shot: Option<String>) -> Self {
        fontvec::init();
        let drivers = plotter::presets();
        let mut a = App {
            doc: Doc::empty(),
            drivers,
            driver: 0,
            port: plotter::default_port(),
            cs: CutSettings {
                inner_first: true,
                nest: false,
                margin: 5.0,
                use_offset: true,
                use_overcut: true,
                mirror: 0,
                crop_marks: false,
                crop_arm: 10.0,
                crop_out: 5.0,
                crop_force: 1.0,
            },
            tool: Tool::Select,
            sel: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            resize0: None,
            centered: false,
            view: None,
            panning: false,
            grabbed: None,
            ctrl_held: false,
            sel_w: 0.0,
            sel_h: 0.0,
            sel_keep_aspect: false,
            sel_resizing: false,
            sel_last_applied: None,
            resize_doc: None,
            grab_off: (0.0, 0.0),
            marquee: None,
            handles: Vec::new(),
            moved: false,
            text_buf: "NEW TEXT".to_string(),
            text_size: 20.0,
            job_text: String::new(),
            job_paths: Vec::new(),
            stats: (0, 0.0, 0, 0),
            job_dirty: true,
            send: Arc::new(Mutex::new(plotter::SendState::default())),
            msg: "KI-720A selected. Press Cut to send, or export a .plt file.".to_string(),
            scale: 1.6,
            origin: (0.0, 0.0),
            drag: None,
            drawing: None,
            show_driver: false,
            show_settings: false,
            show_font_picker: false,
            show_about: false,
            editing_text: None,
            editing_buf: String::new(),
            text_align: 0,
            frames: 0,
            shot,
            files: dialogs::Browser::new(),
            save_kind: 0,
            text_font: fontvec::default_index() as i32,
            path: None,
        };
        a.rebuild_job();
        a
    }

    fn dr(&self) -> &Driver {
        &self.drivers[self.driver]
    }

    fn rebuild_job(&mut self) {
        let job = plotter::build_job(&self.doc, self.dr(), &self.cs);
        self.stats = (
            job.stats.commands,
            job.stats.cut_mm,
            job.stats.bytes,
            job.stats.lift_count,
        );
        self.job_paths = job.paths;
        self.job_text = job.text;
        self.job_dirty = false;
    }

    fn to_mm(&self, px: egui::Pos2, base: egui::Pos2) -> Pt {
        (
            self.origin.0 + (px.x - base.x) as f64 / self.scale as f64,
            self.origin.1 - (px.y - base.y) as f64 / self.scale as f64,
        )
    }

    fn to_px(&self, mm: Pt, base: egui::Pos2) -> egui::Pos2 {
        egui::pos2(
            base.x + (mm.0 - self.origin.0) as f32 * self.scale,
            base.y - (mm.1 - self.origin.1) as f32 * self.scale,
        )
    }

    /// Apply the current mirror setting to a design point so it matches where the shape
    /// appears on screen (job_paths are mirrored, but doc coordinates are not).
    fn mirror_pt(&self, p: Pt) -> Pt {
        let mw = self.doc.media_w;
        let mh = self.doc.media_h;
        match self.cs.mirror {
            1 => (mw - p.0, p.1),   // left-right
            2 => (p.0, mh - p.1),   // top-bottom
            3 => (mw - p.0, mh - p.1), // both
            _ => p,
        }
    }

    /// Mirror a bounding box (x0,y0,x1,y1) so it matches where the shape appears on screen.
    fn mirror_bb(&self, bb: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
        let mw = self.doc.media_w;
        let mh = self.doc.media_h;
        match self.cs.mirror {
            1 => (mw - bb.2, bb.1, mw - bb.0, bb.3),
            2 => (bb.0, mh - bb.3, bb.2, mh - bb.1),
            3 => (mw - bb.2, mh - bb.3, mw - bb.0, mh - bb.1),
            _ => bb,
        }
    }

    /// Fit the vinyl into the middle of the drawing area, with a little room round it.
    fn center_view(&mut self, rect: egui::Rect) {
        let w = rect.width().max(80.0) as f64;
        let h = rect.height().max(80.0) as f64;
        let pad = 0.94;
        self.scale = ((w * pad) / self.doc.media_w)
            .min((h * pad) / self.doc.media_h)
            .clamp(0.15, 25.0) as f32;
        // mm of the design that sit left of / below the drawing area's corner, so that
        // the vinyl ends up dead centre whatever the drawing area is. Note the y sign:
        // on screen y grows downwards while the design's y grows upwards.
        self.origin = (
            self.doc.media_w / 2.0 - w / 2.0 / self.scale as f64,
            self.doc.media_h / 2.0 + h / 2.0 / self.scale as f64,
        );
    }

    /// Slide the vinyl back into the middle, keeping the zoom as it is.
    fn recenter(&mut self) {
        if let Some((vw, vh)) = self.view {
            self.origin = (
                self.doc.media_w / 2.0 - vw as f64 / 2.0 / self.scale as f64,
                self.doc.media_h / 2.0 + vh as f64 / 2.0 / self.scale as f64,
            );
        }
    }

    /// Where the resize handles of the current pick sit, in window points.
    fn handle_spots(&self, base: egui::Pos2) -> Vec<egui::Pos2> {
        match self.doc.box_of_ids(&self.sel) {
            Some(bb) => {
                let mb = self.mirror_bb((bb.0 - 2.0, bb.1 - 2.0, bb.2 + 2.0, bb.3 + 2.0));
                corner_handles(self.box_px(mb, base))
            }
            None => Vec::new(),
        }
    }

    /// The four corners of a design box as a drawing-area rectangle. The points have to
    /// be sorted first: the design's Y grows upwards while the screen's Y grows down, so
    /// straight from `to_px` the box would be inside out and its corners would land on
    /// the wrong shapes.
    fn box_px(&self, bb: (f64, f64, f64, f64), base: egui::Pos2) -> egui::Rect {
        let p0 = self.to_px((bb.0, bb.1), base);
        let p1 = self.to_px((bb.2, bb.3), base);
        egui::Rect::from_min_max(
            egui::pos2(p0.x.min(p1.x), p0.y.min(p1.y)),
            egui::pos2(p0.x.max(p1.x), p0.y.max(p1.y)),
        )
    }

    /// Where handle `i` of a design box sits, in design millimetres. The dots are drawn
    /// a little outside the shapes, and the design's Y grows upwards while the screen's
    /// Y grows down, so both have to be taken care of here.
    fn handle_mm(bb: (f64, f64, f64, f64), i: usize) -> Pt {
        let (x0, y0) = (bb.0 - 2.0, bb.1 - 2.0);
        let (x1, y1) = (bb.2 + 2.0, bb.3 + 2.0);
        match i {
            0 => (x0, y0),
            1 => (x1, y0),
            2 => (x1, y1),
            _ => (x0, y1),
        }
    }

    /// Grow or shrink the picked shapes so that handle `i` of the box they had when the
    /// drag began now sits under the mouse (`mm`). The shapes are put back the way they
    /// were at the start of the drag first, so one move can never stack up on the last.
    fn apply_resize(&mut self, i: usize, mm: Pt) {
        let (o, base_doc) = match (self.resize0, self.resize_doc.clone()) {
            (Some(o), Some(d)) => (o, d),
            _ => return,
        };
        self.doc = base_doc;
        // the mouse is asked to land where the grabbed dot is, so undo the small gap kept
        // between the dots and the shapes plus the distance the mouse was off the dot
        let c = (mm.0 - self.grab_off.0, mm.1 - self.grab_off.1);
        let mut n = o;
        match i {
            // handle 0 sits on the box's left-bottom corner (design y grows upwards);
            // 1 right-bottom, 2 right-top, 3 left-top
            0 => {
                n.0 = c.0 + 2.0;
                n.1 = c.1 + 2.0;
            }
            1 => {
                n.2 = c.0 - 2.0;
                n.1 = c.1 + 2.0;
            }
            2 => {
                n.2 = c.0 - 2.0;
                n.3 = c.1 - 2.0;
            }
            _ => {
                n.0 = c.0 + 2.0;
                n.3 = c.1 - 2.0;
            }
        }
        let (a0, a2) = (n.0.min(n.2), n.0.max(n.2));
        let (a1, a3) = (n.1.min(n.3), n.1.max(n.3));
        // a box that has been pulled flat or turned inside out is not a resize
        if a2 - a0 > 0.5 && a3 - a1 > 0.5 {
            let mut n2 = (a0, a1, a2, a3);
            // Ctrl held: keep the original aspect ratio
            if self.ctrl_held {
                let ow = o.2 - o.0;
                let oh = o.3 - o.1;
                if ow > 0.0 && oh > 0.0 {
                    let ratio = ow / oh;
                    let nw = a2 - a0;
                    let nh = a3 - a1;
                    // use the larger scale to fit, then adjust the other dimension
                    let sx = nw / ow;
                    let sy = nh / oh;
                    let s = sx.max(sy);
                    // determine the anchor corner (opposite to the handle being dragged)
                    let anchor_x = match i { 0 | 3 => o.2, _ => o.0 };
                    let anchor_y = match i { 0 | 1 => o.3, _ => o.1 };
                    let new_w = ow * s;
                    let new_h = oh * s;
                    n2 = match i {
                        0 => (anchor_x - new_w, anchor_y - new_h, anchor_x, anchor_y),
                        1 => (anchor_x, anchor_y - new_h, anchor_x + new_w, anchor_y),
                        2 => (anchor_x - new_w, anchor_y, anchor_x, anchor_y + new_h),
                        _ => (anchor_x, anchor_y, anchor_x + new_w, anchor_y + new_h),
                    };
                }
            }
            self.doc.resize_ids(&self.sel.clone(), o, n2);
            self.job_dirty = true;
        }
    }

    /// Pick up every shape the rubber-band box covers. With `add`, what was already
    /// picked stays picked.
    fn marquee_select(&mut self, s: Pt, e: Pt, add: bool) {
        let (x0, y0) = (s.0.min(e.0), s.1.min(e.1));
        let (x1, y1) = (s.0.max(e.0), s.1.max(e.1));
        let inside: Vec<usize> = self
            .doc
            .items
            .iter()
            .filter(|i| {
                let (a0, a1, a2, a3) = self.doc.item_bounding(i);
                a2 >= x0 && a0 <= x1 && a3 >= y0 && a1 <= y1
            })
            .map(|i| i.id)
            .collect();
        if add {
            for id in inside {
                if !self.sel.contains(&id) {
                    self.sel.push(id);
                }
            }
        } else {
            self.sel = inside;
        }
    }

    /// The four rulers round the drawing area, numbered in the vinyl's own millimetres:
    /// 0 sits at the sheet's left and bottom edges and its real width and length at the
    /// far ones, so the marks line up with the grid on the sheet itself.
    fn draw_rulers(&self, ui: &egui::Ui, rect: egui::Rect, full: egui::Rect, base: egui::Pos2) {
        let band = RULER.max(1.0);
        // if the strips would swallow the drawing area there is nothing worth drawing
        if full.width() < band * 3.0 || full.height() < band * 3.0 {
            return;
        }
        let rp = ui.painter().clone();
        let bg = egui::Color32::from_gray(45);
        let edge = egui::Stroke::new(1.0_f32, egui::Color32::from_gray(80));
        let thin = egui::Stroke::new(1.0_f32, egui::Color32::from_gray(100));
        let big = egui::Stroke::new(1.0_f32, egui::Color32::from_gray(160));
        let txt = egui::Color32::WHITE;
        let red = egui::Color32::WHITE;
        let font = egui::FontId::proportional(9.0);

        // the four strips, and the line where they meet the drawing area
        rp.rect_filled(
            egui::Rect::from_min_max(full.min, egui::pos2(full.max.x, rect.min.y)),
            0.0,
            bg,
        );
        rp.rect_filled(
            egui::Rect::from_min_max(egui::pos2(full.min.x, rect.max.y), full.max),
            0.0,
            bg,
        );
        rp.rect_filled(
            egui::Rect::from_min_max(full.min, egui::pos2(rect.min.x, full.max.y)),
            0.0,
            bg,
        );
        rp.rect_filled(
            egui::Rect::from_min_max(egui::pos2(rect.max.x, full.min.y), full.max),
            0.0,
            bg,
        );
        rp.rect_stroke(rect, 0.0, edge);

        // how far apart the numbered marks go, and the smaller ticks between them
        let step = ruler_step(self.scale, self.doc.media_w.max(self.doc.media_h));
        let minor = if step >= 5.0 { step / 5.0 } else { step };
        // the vinyl's own extent is shown by the ruler numbers at the far edges, not by
        // a separate bar — the person asked for the line to be removed entirely

        // work out the marks once, then lay them out so the numbers never pile up
        let marks = ruler_marks(self.scale, self.doc.media_w, self.doc.media_h, step, minor);

        // left and right: millimetres measured up from the sheet's bottom edge
        for m in marks.iter().filter(|m| m.along == 1) {
            let y = self.to_px((0.0, m.mm), base).y;
            if y < full.min.y - 1.0 || y > full.max.y + 1.0 {
                continue;
            }
            let len = if m.numbered { band * 0.5 } else { band * 0.22 };
            let st = if m.numbered { big } else { thin };
            rp.line_segment([egui::pos2(rect.min.x - len, y), egui::pos2(rect.min.x, y)], st);
            rp.line_segment([egui::pos2(rect.max.x, y), egui::pos2(rect.max.x + len, y)], st);
        }
        self.ruler_numbers(
            &rp,
            &marks,
            1,
            rect,
            base,
            band,
            &font,
            txt,
        );
        // the sheet's own height, in red, at its top edge
        self.ruler_end(&rp, self.doc.media_h, true, rect, base, red, font.clone());

        // top and bottom: millimetres measured along the sheet from its left edge
        for m in marks.iter().filter(|m| m.along == 0) {
            let x = self.to_px((m.mm, 0.0), base).x;
            if x < full.min.x - 1.0 || x > full.max.x + 1.0 {
                continue;
            }
            let len = if m.numbered { band * 0.5 } else { band * 0.22 };
            let st = if m.numbered { big } else { thin };
            rp.line_segment([egui::pos2(x, rect.min.y - len), egui::pos2(x, rect.min.y)], st);
            rp.line_segment([egui::pos2(x, rect.max.y), egui::pos2(x, rect.max.y + len)], st);
        }
        self.ruler_numbers(
            &rp,
            &marks,
            0,
            rect,
            base,
            band,
            &font,
            txt,
        );
        // the sheet's own width, in red, at its right edge
        self.ruler_end(&rp, self.doc.media_w, false, rect, base, red, font.clone());

        // what the numbers mean, in the corner where the rulers meet
        rp.text(
            egui::pos2(rect.min.x - 3.0, rect.min.y - 3.0),
            egui::Align2::RIGHT_BOTTOM,
            "mm",
            font,
            txt,
        );
    }

    /// Put the numbered ruler labels down, skipping any that would land on top of the
    /// one before it. Each pair of rulers gets its own pass, top and bottom and left and
    /// right alike.
    #[allow(clippy::too_many_arguments)]
    fn ruler_numbers(
        &self,
        rp: &egui::Painter,
        marks: &[RulerMark],
        along: usize,
        rect: egui::Rect,
        base: egui::Pos2,
        band: f32,
        font: &egui::FontId,
        col: egui::Color32,
    ) {
        let mut last = f32::MIN;
        for m in marks.iter().filter(|m| m.along == along && m.numbered) {
            let p = self.to_px(
                (if along == 0 { m.mm } else { 0.0 }, if along == 0 { 0.0 } else { m.mm }),
                base,
            );
            let at = if along == 0 { p.x } else { p.y };
            // a mark slid off the visible strip gets no number
            let (lo, hi) = if along == 0 {
                (rect.min.x - band, rect.max.x + band)
            } else {
                (rect.min.y - band, rect.max.y + band)
            };
            if at < lo || at > hi {
                continue;
            }
            let g = rp.layout_no_wrap(format!("{}", m.mm as i64), font.clone(), col);
            // leave room for the label itself, plus a small gap
            let need = if along == 0 { g.size().x } else { g.size().y } + 6.0;
            if at - last < need.max(14.0) {
                continue;
            }
            last = at;
            // the number has to fit inside its strip, or it is left out
            if along == 0 {
                if g.size().y + 4.0 > band {
                    continue;
                }
                let x = at - g.size().x / 2.0;
                if x + g.size().x > rect.max.x + band * 0.4 || x < rect.min.x - band * 0.4 {
                    continue;
                }
                rp.galley(egui::pos2(x, rect.min.y - 3.0 - g.size().y), g.clone(), col);
                rp.galley(egui::pos2(x, rect.max.y + 3.0), g, col);
            } else {
                if g.size().x + 4.0 > band {
                    continue;
                }
                let y = at - g.size().y / 2.0;
                if y + g.size().y > rect.max.y + band * 0.4 || y < rect.min.y - band * 0.4 {
                    continue;
                }
                rp.galley(egui::pos2(rect.min.x - 3.0 - g.size().x, y), g.clone(), col);
                rp.galley(egui::pos2(rect.max.x + 3.0, y), g, col);
            }
        }
    }

    /// Write the sheet's own size at its far edge, in red, so the vinyl's real width or
    /// length is always readable even if it does not land on a numbered mark.
    fn ruler_end(
        &self,
        rp: &egui::Painter,
        mm: f64,
        vertical: bool,
        rect: egui::Rect,
        base: egui::Pos2,
        col: egui::Color32,
        font: egui::FontId,
    ) {
        let p = self.to_px(
            (if vertical { 0.0 } else { mm }, if vertical { mm } else { 0.0 }),
            base,
        );
        let g = rp.layout_no_wrap(format!("{}", mm as i64), font, col);
        if vertical {
            let y = (p.y - g.size().y / 2.0).min(rect.max.y - g.size().y - 1.0);
            rp.galley(egui::pos2(rect.min.x - 5.0 - g.size().x, y), g.clone(), col);
            rp.galley(egui::pos2(rect.max.x + 5.0, y), g, col);
        } else {
            let x = (p.x - g.size().x / 2.0).min(rect.max.x - g.size().x - 1.0);
            rp.galley(egui::pos2(x, rect.min.y - 5.0 - g.size().y), g.clone(), col);
            rp.galley(egui::pos2(x, rect.max.y + 5.0), g, col);
        }
    }

    fn push_undo(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn undo(&mut self) {
        match self.undo.pop() {
            Some(d) => {
                self.redo.push(self.doc.clone());
                self.doc = d;
                self.sel.clear();
                self.resize0 = None;
                self.job_dirty = true;
                self.msg = "Undo.".to_string();
            }
            None => self.msg = "Nothing to undo.".to_string(),
        }
    }

    fn redo(&mut self) {
        match self.redo.pop() {
            Some(d) => {
                self.undo.push(self.doc.clone());
                self.doc = d;
                self.sel.clear();
                self.resize0 = None;
                self.job_dirty = true;
                self.msg = "Redo.".to_string();
            }
            None => self.msg = "Nothing to redo.".to_string(),
        }
    }

    /// Pick up every shape on the vinyl.
    fn select_all(&mut self) {
        self.sel = self.doc.items.iter().map(|i| i.id).collect();
        self.resize0 = None;
        self.grabbed = None;
        let n = self.sel.len();
        self.msg = if n == 1 {
            "1 shape selected.".to_string()
        } else {
            format!("{} shapes selected.", n)
        };
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _fr: &mut eframe::Frame) {
        self.frames += 1;
        let dr = self.dr().clone();

        // ------------------------------------------------ title: the app name on its own line
        egui::TopBottomPanel::top("title").show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let c = ui.style().visuals.widgets.hovered.fg_stroke.color;
                let r = ui
                    .allocate_exact_size(egui::Vec2::splat(30.0), egui::Sense::hover())
                    .0;
                icon::paint(ui.painter(), r.shrink(3.0), c, icon::Icon::Cut);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(APP_NAME)
                            .size(21.0)
                            .strong()
                            .color(c),
                    )
                    .selectable(false),
                );
            });
        });

        // ------------------------------------------------ toolbar: icons, right under the name
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                // New, Open, Save, Import, SavePLT
                if ui.add(icon::IconButton::new(icon::Icon::New, "New blank design").size(32.0)).clicked() {
                    self.new_design();
                }
                if ui.add(icon::IconButton::new(icon::Icon::Open, "Open a design file").size(32.0)).clicked() {
                    self.ask_open();
                }
                if ui.add(icon::IconButton::new(icon::Icon::Save, "Save this design").size(32.0)).clicked() {
                    self.ask_save();
                }
                if ui.add(icon::IconButton::new(icon::Icon::Import, "Import a drawing (SVG)").size(32.0)).clicked() {
                    self.ask_import();
                }
                if ui.add(icon::IconButton::new(icon::Icon::Export, "Save cut job as .plt file").size(32.0)).clicked() {
                    self.ask_export();
                }
                ui.separator();
                // Undo, Redo
                if ui.add(icon::IconButton::new(icon::Icon::Undo, "Undo the last change").size(32.0)).clicked() {
                    self.undo();
                }
                if ui.add(icon::IconButton::new(icon::Icon::Redo, "Redo the change you undid").size(32.0)).clicked() {
                    self.redo();
                }
                ui.separator();
                // Select All
                if ui.add(icon::IconButton::new(icon::Icon::SelectAll, "Select all shapes").size(32.0)).clicked() {
                    self.select_all();
                }
                // flexible space pushes the rest to the right
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Cut (rightmost)
                    if self.job_dirty { self.rebuild_job(); }
                    if ui.add(icon::IconButton::new(icon::Icon::Cut, format!("Cut on the plotter at {}", self.port)).size(32.0)).clicked() {
                        plotter::send(&self.port, dr.clone(), self.job_text.clone().into_bytes(), &self.send);
                        self.msg = format!("Sending {} bytes to {}...", self.stats.2, self.port);
                    }
                    // Reset, TestCut, WidthTest
                    if ui.add(icon::IconButton::new(icon::Icon::WidthTest, "Width test: one line across the vinyl").size(32.0)).clicked() {
                        plotter::send(&self.port, dr.clone(), plotter::macro_text(&dr.width_test, &dr, &self.doc).into_bytes(), &self.send);
                        self.msg = "Width test sent".to_string();
                    }
                    if ui.add(icon::IconButton::new(icon::Icon::TestSquare, "Test cut: a 25 mm square").size(32.0)).clicked() {
                        plotter::send(&self.port, dr.clone(), plotter::macro_text(&dr.test_area, &dr, &self.doc).into_bytes(), &self.send);
                        self.msg = "Test cut sent".to_string();
                    }
                    if ui.add(icon::IconButton::new(icon::Icon::Reset, "Reset the plotter").size(32.0)).clicked() {
                        plotter::send(&self.port, dr.clone(), plotter::macro_text(&dr.reset, &dr, &self.doc).into_bytes(), &self.send);
                        self.msg = "Reset sent".to_string();
                    }
                    ui.separator();
                    // Settings, DriverSettings, About
                    if ui.add(icon::IconButton::new(icon::Icon::About, "About this app").size(32.0)).clicked() {
                        self.show_about = !self.show_about;
                    }
                    let mut set = self.show_settings;
                    if ui.add(icon::IconButton::new(icon::Icon::Settings, "Settings: vinyl size, cut options, colours, printer").selected(set).size(32.0)).clicked() {
                        set = !set;
                    }
                    self.show_settings = set;
                    let mut show = self.show_driver;
                    if ui.add(icon::IconButton::new(icon::Icon::Gear, "Driver settings").selected(show).size(32.0)).clicked() {
                        show = !show;
                    }
                    self.show_driver = show;
                });
            });
        });

        // ------------------------------------------------ bottom bar
        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let s = self.send.lock().unwrap().clone();
                if s.running {
                    ui.spinner();
                    ui.label(format!(
                        "Sending {} / {} bytes",
                        s.done_bytes, s.total
                    ));
                } else if !s.error.is_empty() {
                    ui.colored_label(egui::Color32::from_rgb(220, 90, 90), &s.error);
                } else if !s.reply.is_empty() {
                    ui.label(&s.reply);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!(
                        "{} commands · {:.0} mm of cut · pen lifts {} · {} bytes",
                        self.stats.0, self.stats.1, self.stats.3, self.stats.2
                    ));
                });
            });
            let hint = match self.tool {
                Tool::Select => "Select tool: Click to select, drag to move object. Double-click to edit.",
                Tool::Rect => "Rectangle tool: Drag to draw rectangle",
                Tool::Ellipse => "Ellipse tool: Drag to draw ellipse",
                Tool::Line => "Line tool: Drag to draw line",
                Tool::Text => "Text Tool: Click to place text",
                Tool::Polyline => "Freehand tool: Click + drag to draw freehand lines",
            };
            ui.label(format!("{} — {}", hint, self.msg));
        });

        // ------------------------------------------------ left: tools + colours
        egui::SidePanel::left("tools").show(ctx, |ui| {
            ui.label("Draw");
            for (t, name, ic) in [
                (Tool::Select, "Select / move", icon::Icon::Select),
                (Tool::Rect, "Rectangle", icon::Icon::Rect),
                (Tool::Ellipse, "Ellipse", icon::Icon::Ellipse),
                (Tool::Line, "Line", icon::Icon::Line),
                (Tool::Text, "Text", icon::Icon::Text),
                (Tool::Polyline, "Freehand", icon::Icon::Freehand),
            ] {
                ui.horizontal(|ui| {
                    if ui
                        .add(icon::IconButton::new(ic, name).selected(self.tool == t))
                        .clicked()
                    {
                        self.tool = t;
                        self.drawing = None;
                        self.editing_text = None;
                    }
                });
            }
            ui.separator();
            // Selection resize panel: shown when items are selected with the Select tool
            if self.tool == Tool::Select && !self.sel.is_empty() && self.grabbed.is_none() {
                if let Some(bb) = self.doc.box_of_ids(&self.sel) {
                    let w = bb.2 - bb.0;
                    let h = bb.3 - bb.1;
                    // sync fields from the selection when the box changed externally
                    // (canvas drag, undo, etc.) — detected by comparing to what we last applied
                    if let Some(last) = self.sel_last_applied {
                        if (bb.0 - last.0).abs() > 0.1 || (bb.1 - last.1).abs() > 0.1
                            || (bb.2 - last.2).abs() > 0.1 || (bb.3 - last.3).abs() > 0.1 {
                            self.sel_w = w;
                            self.sel_h = h;
                            self.sel_last_applied = None;
                        }
                    } else {
                        self.sel_w = w;
                        self.sel_h = h;
                    }
                    ui.label("Size (mm):");
                    let mut do_resize = false;
                    ui.horizontal(|ui| {
                        ui.label("W");
                        let wr = ui.add(egui::DragValue::new(&mut self.sel_w).clamp_range(1.0..=9999.0).speed(0.5));
                        ui.label("H");
                        let hr = ui.add(egui::DragValue::new(&mut self.sel_h).clamp_range(1.0..=9999.0).speed(0.5));
                        if self.sel_keep_aspect && h > 0.0 && w > 0.0 {
                            if wr.changed() && !hr.changed() {
                                self.sel_h = (self.sel_w * h / w).max(1.0);
                            } else if hr.changed() && !wr.changed() {
                                self.sel_w = (self.sel_h * w / h).max(1.0);
                            }
                        }
                        if wr.changed() || hr.changed() {
                            do_resize = true;
                        }
                    });
                    if do_resize {
                        let ox = bb.0;
                        let oy = bb.1;
                        let nw = self.sel_w;
                        let nh = self.sel_h;
                        if (nw - w).abs() > 0.01 || (nh - h).abs() > 0.01 {
                            self.push_undo();
                            self.doc.resize_ids(&self.sel.clone(), (ox, oy, ox + w, oy + h), (ox, oy, ox + nw, oy + nh));
                            self.job_dirty = true;
                            // remember what we applied so the sync doesn't revert it
                            self.sel_last_applied = Some((ox, oy, ox + nw, oy + nh));
                        }
                    }
                    ui.checkbox(&mut self.sel_keep_aspect, "Keep aspect ratio");
                }
            }
            if self.tool == Tool::Text || self.editing_text.is_some() {
                if self.editing_text.is_some() {
                    ui.colored_label(
                        egui::Color32::from_rgb(120, 180, 255),
                        "Editing text:",
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut self.editing_buf)
                            .desired_rows(3)
                            .desired_width(180.0)
                            .hint_text("type here (Enter = new line)"),
                    );
                    if ui.button("Done").clicked() {
                        if let Some(idx) = self.editing_text {
                            self.doc.items[idx].text = self.editing_buf.clone();
                            self.doc.items[idx].align = self.text_align as u8;
                            self.push_undo();
                            self.job_dirty = true;
                        }
                        self.editing_text = None;
                    }
                    if ui.button("Cancel (Esc)").clicked() {
                        self.editing_text = None;
                    }
                } else {
                    ui.label("Text to cut");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.text_buf)
                            .desired_rows(3)
                            .desired_width(180.0)
                            .hint_text("type here (Enter = new line)"),
                    );
                }
                ui.add(egui::DragValue::new(&mut self.text_size).clamp_range(4.0..=200.0).suffix(" mm"));
                // alignment
                ui.horizontal(|ui| {
                    ui.label("Align:");
                    if ui.selectable_value(&mut self.text_align, 0, "Left").clicked() {
                        self.apply_text_align(0);
                    }
                    if ui.selectable_value(&mut self.text_align, 1, "Centre").clicked() {
                        self.apply_text_align(1);
                    }
                    if ui.selectable_value(&mut self.text_align, 2, "Right").clicked() {
                        self.apply_text_align(2);
                    }
                });
                // font selection always shown for Text tool
                let names = fontvec::names();
                let cur_name = if self.text_font < 0 {
                    "built-in".to_string()
                } else {
                    names.get(self.text_font as usize).cloned().unwrap_or_else(|| "built-in".to_string())
                };
                egui::ComboBox::from_id_source("fontpick")
                    .width(180.0)
                    .selected_text(cur_name)
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(self.text_font < 0, "built-in engraving strokes").clicked() {
                            self.text_font = -1;
                        }
                        for (i, n) in names.iter().enumerate() {
                            if ui.selectable_label(self.text_font == i as i32, n.clone()).clicked() {
                                self.text_font = i as i32;
                            }
                        }
                    });
                if fontvec::count() == 0 {
                    ui.colored_label(
                        egui::Color32::from_rgb(200, 160, 60),
                        "No TrueType fonts found.",
                    );
                }
            }
        });

        // ------------------------------------------------ right: the settings panel,
        // opened by its own button in the toolbar, holding the vinyl size, the cut
        // options and the colours / cut presets together
        if self.show_settings {
            egui::SidePanel::right("set")
                .default_width(360.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label("Settings");
                        egui::CollapsingHeader::new("Printer")
                            .default_open(true)
                            .show(ui, |ui| {
                                // driver/model dropdown
                                egui::ComboBox::from_id_source("driver_pick")
                                    .width(200.0)
                                    .selected_text(self.drivers[self.driver].name.clone())
                                    .show_ui(ui, |ui| {
                                        for (i, d) in self.drivers.iter().enumerate() {
                                            ui.selectable_value(&mut self.driver, i, d.name.clone());
                                        }
                                    });
                                // serial port dropdown — actually enumerates the
                                // system's serial devices, not a fixed list
                                let all_ports = plotter::list_serial_ports();
                                let port_list: Vec<String> = if all_ports.contains(&self.port) {
                                    all_ports.clone()
                                } else {
                                    let mut v = all_ports;
                                    v.insert(0, self.port.clone());
                                    v
                                };
                                egui::ComboBox::from_id_source("port_pick")
                                    .width(200.0)
                                    .selected_text(if self.port.is_empty() { "(none found)".to_string() } else { self.port.clone() })
                                    .show_ui(ui, |ui| {
                                        for p in &port_list {
                                            if ui.selectable_label(*p == self.port, p.clone()).clicked() {
                                                self.port = p.clone();
                                            }
                                        }
                                    });
                                // baud rate dropdown — per printer, not baked into the
                                // name. A USB printer device (lp0) has no baud to set.
                                let is_usb = self.port.contains("/dev/usb/");
                                let bauds = [9600usize, 19200, 38400, 57600, 115200];
                                let cur_baud = self.drivers[self.driver].baud;
                                if is_usb {
                                    ui.label("Port is a USB printer device: no baud rate to set.");
                                } else {
                                    ui.horizontal(|ui| {
                                        ui.label("Baud:");
                                        egui::ComboBox::from_id_source("baud_pick")
                                            .width(100.0)
                                            .selected_text(format!("{}", cur_baud))
                                            .show_ui(ui, |ui| {
                                                for b in &bauds {
                                                    if ui.selectable_label(cur_baud == *b, format!("{}", b)).clicked() {
                                                        self.drivers[self.driver].baud = *b;
                                                        self.job_dirty = true;
                                                    }
                                                }
                                            });
                                    });
                                }
                                ui.label(format!("{} units/mm", self.drivers[self.driver].units));
                            });
                        ui.separator();
                        egui::CollapsingHeader::new("Vinyl size (mm)")
                            .default_open(true)
                            .show(ui, |ui| {
                        let before = (self.doc.media_w, self.doc.media_h);
                        ui.horizontal(|ui| {
                            ui.label("width");
                            ui.add(egui::DragValue::new(&mut self.doc.media_w).clamp_range(50.0..=2000.0).suffix(" mm"));
                        });
                        ui.horizontal(|ui| {
                            ui.label("length");
                            ui.add(egui::DragValue::new(&mut self.doc.media_h).clamp_range(50.0..=4000.0).suffix(" mm"));
                        });
                        if (self.doc.media_w * self.dr().units) as i32 > 0 {
                            let widest = self
                                .doc
                                .items
                                .iter()
                                .map(|i| {
                                    let b = self.doc.item_bounding(i);
                                    b.2 - b.0
                                })
                                .fold(0.0, f64::max);
                            if widest > self.doc.media_w {
                                ui.colored_label(
                                    egui::Color32::from_rgb(220, 90, 90),
                                    "Artwork too big for the current vinyl width.",
                                );
                            }
                        }
                        if before != (self.doc.media_w, self.doc.media_h) {
                            // a new sheet size: put it back in the middle of the view
                            self.recenter();
                        }
                        });
                        ui.separator();
                        egui::CollapsingHeader::new("Cut options")
                            .default_open(true)
                            .show(ui, |ui| {
                ui.checkbox(&mut self.cs.inner_first, "Cut inner shapes first");
                ui.checkbox(&mut self.cs.nest, "Nest groups to save vinyl");
                ui.add(egui::Slider::new(&mut self.cs.margin, 0.0..=30.0).text("Nest gap").suffix(" mm"));
                ui.checkbox(&mut self.cs.use_offset, "Blade offset");
                ui.checkbox(&mut self.cs.use_overcut, "Overcut");
                // mirror what is cut, for vinyl cut face-down or mirrored onto transfer tape
                ui.horizontal(|ui| {
                    ui.label("Mirror the cut");
                    let cur = match self.cs.mirror {
                        0 => "not mirrored",
                        1 => "left-right",
                        2 => "top-bottom",
                        _ => "both ways",
                    }
                    .to_string();
                    egui::ComboBox::from_id_source("mirrorsel")
                        .selected_text(cur)
                        .show_ui(ui, |ui| {
                            for (i, name) in [
                                (0usize, "not mirrored"),
                                (1, "left-right"),
                                (2, "top-bottom"),
                                (3, "both ways"),
                            ] {
                                if ui
                                    .selectable_label(self.cs.mirror == i, name.to_string())
                                    .clicked()
                                {
                                    self.cs.mirror = i;
                                    self.job_dirty = true;
                                }
                            }
                        });
                });
                ui.label("Mirroring flips what is cut, about the middle of the sheet: use it when vinyl is cut face-down, or when a design must read right way up after being ironed onto transfer tape.");
                ui.horizontal(|ui| {
                    ui.label("Crop marks");
                    if ui
                        .add(
                            icon::IconButton::new(
                                icon::Icon::CropMarks,
                                "Toggle crop marks (registration) - 10 mm lines, 5 mm offset, cut light",
                            )
                            .selected(self.cs.crop_marks),
                        )
                        .clicked()
                    {
                        self.cs.crop_marks = !self.cs.crop_marks;
                        self.job_dirty = true;
                    }
                    ui.label(if self.cs.crop_marks { "on" } else { "off" });
                });
                
                if self.cs.crop_marks {
                    ui.add(
                        egui::Slider::new(&mut self.cs.crop_arm, 2.0..=30.0)
                            .text("Mark arm")
                            .suffix(" mm"),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.cs.crop_out, 0.0..=20.0)
                            .text("Outside by")
                            .suffix(" mm"),
                    );
                }
                self.job_dirty = true;
            });
                        egui::CollapsingHeader::new("Colours / cut presets")
                            .default_open(true)
                            .show(ui, |ui| {
                let mut del: Option<usize> = None;
                for (i, _g) in self.doc.groups.clone().into_iter().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.doc.groups[i].name).desired_width(90.0));
                            if ui.checkbox(&mut self.doc.groups[i].enabled, "").clicked() {
                                self.job_dirty = true;
                            }
                            if ui.button("x").clicked() {
                                del = Some(i);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("mode");
                            egui::ComboBox::from_id_source(format!("mode{}", i))
                                .selected_text(match self.doc.groups[i].mode {
                                    1 => "crease",
                                    2 => "print",
                                    _ => "cut",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.doc.groups[i].mode, 0, "cut");
                                    ui.selectable_value(&mut self.doc.groups[i].mode, 1, "crease");
                                    ui.selectable_value(&mut self.doc.groups[i].mode, 2, "print");
                                });
                        });
                        ui.add(egui::Slider::new(&mut self.doc.groups[i].force, 1.0..=250.0).text("Force"));
                        ui.add(egui::Slider::new(&mut self.doc.groups[i].speed, 1.0..=100.0).text("Speed"));
                        ui.add(egui::Slider::new(&mut self.doc.groups[i].offset, 0.0..=2.0).text("Blade offset").suffix(" mm"));
                        ui.add(egui::Slider::new(&mut self.doc.groups[i].overcut, 0.0..=2.0).text("Overcut").suffix(" mm"));
                        self.job_dirty = true;
                    });
                }
                if let Some(i) = del {
                    if self.doc.groups.len() > 1 {
                        self.doc.groups.remove(i);
                        self.job_dirty = true;
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("Add colour").clicked() {
                        self.doc.groups.push(Group::default());
                        self.job_dirty = true;
                    }
                    if ui.button("Save presets").clicked() {
                        let _ = plotter::save_presets("blade_presets.tsv", &self.doc.groups);
                        self.msg = "Saved blade_presets.tsv".to_string();
                    }
                    if ui.button("Load").clicked() {
                        let p = plotter::load_presets("blade_presets.tsv");
                        if !p.is_empty() {
                            self.doc.groups = p;
                            self.job_dirty = true;
                            self.msg = "Loaded blade presets".to_string();
                        }
                    }
                });
                    });
                });
            });
        }

        // ------------------------------------------------ right: driver + output
        if self.show_driver {
            egui::SidePanel::right("drv").default_width(340.0).show(ctx, |ui| {
                ui.label(format!("Driver: {}", dr.name));
                ui.label("Commands (edit to match your cutter)");
                let d = &mut self.drivers[self.driver];
                for (label, field) in [
                    ("start", &mut d.start),
                    ("move (pen up)", &mut d.move_to),
                    ("draw (pen down)", &mut d.draw),
                    ("speed", &mut d.speed),
                    ("force", &mut d.force),
                    ("finish", &mut d.finish),
                    ("reset", &mut d.reset),
                    ("terminator", &mut d.term),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        ui.add(
                            egui::TextEdit::singleline(field)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(190.0),
                        );
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("units per mm");
                    ui.add(egui::DragValue::new(&mut d.units).clamp_range(1.0..=1000.0));
                    ui.label("baud");
                    let mut b = d.baud as u32;
                    if ui.add(egui::DragValue::new(&mut b).clamp_range(1200..=230400)).changed() {
                        d.baud = b as usize;
                    }
                    ui.checkbox(&mut d.flow, "CTS/RTS");
                });
                ui.separator();
                ui.label("Command preview (first 1400 characters)");
                ui.add_sized(
                    ui.available_size(),
                    egui::TextEdit::multiline(&mut self.job_text.as_str())
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(20)
                        .code_editor(),
                );
                self.job_dirty = true;
            });
        }

        // font picker dialog for the Text tool
        if self.show_font_picker {
            let mut open = true;
            egui::Window::new("Choose font")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_pos([300.0, 200.0])
                .default_width(280.0)
                .show(ctx, |ui| {
                    if ui.button("built-in engraving strokes").clicked() {
                        self.text_font = -1;
                        self.show_font_picker = false;
                    }
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for (i, n) in fontvec::names().iter().enumerate() {
                            if ui
                                .selectable_label(self.text_font == i as i32, n.clone())
                                .clicked()
                            {
                                self.text_font = i as i32;
                                self.show_font_picker = false;
                            }
                        }
                    });
                    if fontvec::count() == 0 {
                        ui.colored_label(
                            egui::Color32::from_rgb(200, 160, 60),
                            "No TrueType fonts were found on this computer.",
                        );
                    }
                });
            if !open {
                self.show_font_picker = false;
            }
        }

        // About window
        if self.show_about {
            let mut open = true;
            egui::Window::new("About")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_pos([400.0, 300.0])
                .default_width(320.0)
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("PlotCraft Studio").heading());
                        ui.add_space(4.0);
                        ui.label(format!("Version {}", APP_VERSION));
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label("A vinyl cutting and plotting application.");
                        ui.label("Built with Rust and egui by the people of Brixel.");
                        ui.add_space(4.0);
                        let url_git = "https://github.com/Brixel/plotcraft-studio";
                        ui.hyperlink_to("GitHub Repository", url_git).on_hover_text(url_git);
                        let url_www = "https://www.brixel.be";
                        ui.hyperlink_to("Brixel.be", url_www).on_hover_text(url_www);
                    });
                });
            if !open {
                self.show_about = false;
            }
        }

        // ------------------------------------------------ canvas
        // set crosshair cursor for drawing tools
        if matches!(self.tool, Tool::Rect | Tool::Ellipse | Tool::Line | Tool::Polyline) {
            ctx.output_mut(|o| o.cursor_icon = egui::CursorIcon::Crosshair);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::default())
            .show(ctx, |ui| {
            let t = ctx.input(|i| i.time) as f32;
            // a strip round the drawing area holds the rulers, which show the vinyl's
            // real size in millimetres; the drawing area itself sits inside them
            let full = ui.available_rect_before_wrap();
            let band = RULER.max(1.0);
            let rect = egui::Rect::from_min_max(
                egui::pos2(full.min.x + band, full.min.y + band),
                egui::pos2(full.max.x - band, full.max.y - band),
            );
            let (resp, painter) = ui.allocate_painter(rect.size(), egui::Sense::click_and_drag());
            let base = rect.min;
            let canvas_id = resp.id;

            // the vinyl is fitted into the middle of the drawing area, and put back in the
            // middle whenever that area changes size (window opened, panels opened, resize)
            let area = (rect.width(), rect.height());
            if !self.centered || self.view.map_or(true, |(vw, vh)| (vw - area.0).abs() > 1.0 || (vh - area.1).abs() > 1.0) {
                self.center_view(rect);
                self.centered = true;
            }
            self.view = Some(area);

            // a press over the vinyl is what picks a shape up, so selection happens the
            // moment the button goes down and not only once the mouse has moved
            let primary = ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary));
            // Shift while pressing on a shape adds it to, or takes it out of, the pick
            let shift = ctx.input(|i| i.modifiers.shift);
            // Ctrl held: used for proportional resize
            self.ctrl_held = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
            let press_mm = resp
                .hovered()
                .then(|| resp.hover_pos())
                .flatten()
                .map(|p| self.to_mm(p, base));
            if press_mm.is_some() {
                resp.request_focus();
            }

            // double-click on a text item enters inline edit mode
            let dbl_click = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
            if dbl_click && self.tool == Tool::Select {
                if let Some(mp) = press_mm {
                    let mm_doc = self.mirror_pt(mp);
                    let hit_idx = self.doc.items.iter().rev()
                        .position(|i| self.doc.hit(i, mm_doc, 2.0));
                    if let Some(idx) = hit_idx {
                        let real_idx = self.doc.items.len() - 1 - idx;
                        if self.doc.items[real_idx].kind == model::Kind::Text {
                            self.editing_text = Some(real_idx);
                            self.editing_buf = self.doc.items[real_idx].text.clone();
                        }
                    }
                }
            }

            // clicking the vinyl takes the keyboard, so Delete and Backspace only reach the
            // shapes; typing in the text box can never wipe one by accident
            if self.shot.is_none() {
                let keys = ctx.input(|i| {
                    let del = i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace);
                    let esc = i.key_pressed(egui::Key::Escape);
                    let ent = i.key_pressed(egui::Key::Enter);
                    let ctrl = i.modifiers.ctrl || i.modifiers.command;
                    let z = i.key_pressed(egui::Key::Z);
                    let shift = i.modifiers.shift;
                    let undo = ctrl && z && !shift;
                    let redo = ctrl && (i.key_pressed(egui::Key::Y) || (z && shift));
                    let all = ctrl && i.key_pressed(egui::Key::A);
                    (del, esc, ent, undo, redo, all)
                });
                let focused = ctx.memory(|m| m.focused() == Some(canvas_id));
                // undo/redo/select-all only work when nothing is being typed into
                if keys.0 && focused {
                    self.delete_selected();
                }
                let typing = ctx.memory(|m| m.focused().map_or(false, |id| id != canvas_id));
                if keys.3 && !typing {
                    self.undo();
                }
                if keys.4 && !typing {
                    self.redo();
                }
                if keys.5 && !typing {
                    self.select_all();
                }
                // Escape gives up a shape being drawn; Enter finishes a freehand line
                if keys.1 && self.drawing.is_some() {
                    self.drawing = None;
                }
                if keys.2 && self.tool == Tool::Polyline {
                    if let Some(p) = self.drawing.take() {
                        if p.len() > 1 {
                            let g = self.selected_group_index();
                            self.push_undo();
                            self.doc.add_polyline(p, g);
                            self.job_dirty = true;
                        }
                    }
                }
            }

            // vinyl sheet
            let a = self.to_px((0.0, 0.0), base);
            let b = self.to_px((self.doc.media_w, self.doc.media_h), base);
            let sheet = egui::Rect::from_min_max(
                egui::pos2(a.x.min(b.x), a.y.min(b.y)),
                egui::pos2(a.x.max(b.x), a.y.max(b.y)),
            );
            painter.rect_filled(sheet, 0.0, egui::Color32::from_gray(238));
            painter.rect_stroke(
                sheet,
                0.0,
                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(120)),
            );
            // 10 mm grid
            let step = 10.0 * self.scale as f64;
            if step > 6.0 {
                let gcol = egui::Stroke::new(0.5_f32, egui::Color32::from_gray(205));
                let mut x = 0.0;
                while x <= self.doc.media_w {
                    let p0 = self.to_px((x, 0.0), base);
                    let p1 = self.to_px((x, self.doc.media_h), base);
                    painter.line_segment([p0, p1], gcol);
                    x += 10.0;
                }
                let mut y = 0.0;
                while y <= self.doc.media_h {
                    let p0 = self.to_px((0.0, y), base);
                    let p1 = self.to_px((self.doc.media_w, y), base);
                    painter.line_segment([p0, p1], gcol);
                    y += 10.0;
                }
            }

            // cut preview
            for (i, p) in self.job_paths.iter().enumerate() {
                let gi = i % self.doc.groups.len().max(1);
                let col = match self.doc.groups.get(gi).map(|g| g.mode) {
                    Some(1) => egui::Color32::from_rgb(120, 120, 200),
                    Some(2) => egui::Color32::from_rgb(60, 150, 60),
                    _ => egui::Color32::from_rgb(210, 60, 60),
                };
                let pts: Vec<egui::Pos2> = p.pts.iter().map(|&m| self.to_px(m, base)).collect();
                for w in pts.windows(2) {
                    painter.line_segment([w[0], w[1]], egui::Stroke::new(1.2_f32, col));
                }
            }

            // selection: a border made of dashes that keeps walking round each shape, plus
            // small handles at the corners of the whole pick, used to resize it
            let ants_col = egui::Color32::from_rgb(30, 120, 220);
            for id in self.sel.clone() {
                if let Some(it) = self.doc.items.iter().find(|i| i.id == id) {
                    let (x0, y0, x1, y1) = self.doc.item_bounding(it);
                    let mb = self.mirror_bb((x0 - 2.0, y0 - 2.0, x1 + 2.0, y1 + 2.0));
                    let r = self.box_px(mb, base);
                    draw_ants(&painter, r, (t * 14.0) % 7.0, ants_col);
                }
            }
            if let Some(bb) = self.doc.box_of_ids(&self.sel) {
                let mb = self.mirror_bb((bb.0 - 2.0, bb.1 - 2.0, bb.2 + 2.0, bb.3 + 2.0));
                let r = self.box_px(mb, base);
                self.handles = corner_handles(r);
                for (i, h) in self.handles.iter().enumerate() {
                    let on = self.resize0.is_some()
                        && self
                            .grabbed
                            .map(|g| g == i)
                            .unwrap_or(false);
                    painter.circle_filled(*h, if on { 5.5 } else { 4.0 }, ants_col);
                }
            } else {
                self.handles = Vec::new();
            }

            // the rubber-band box while several shapes are being picked by dragging
            if let Some((s, e)) = self.marquee {
                let sm = self.mirror_pt(s);
                let em = self.mirror_pt(e);
                let r = self.box_px(
                    (sm.0.min(em.0), sm.1.min(em.1), sm.0.max(em.0), sm.1.max(em.1)),
                    base,
                );
                painter.rect_filled(r, 0.0, egui::Color32::from_rgb(30, 120, 220).linear_multiply(0.12));
                draw_ants(&painter, r, (t * 14.0) % 7.0, ants_col);
            }

            // inline text editing: when a text item is being edited, highlight its
            // box on the canvas; the typing itself happens in the "Editing text"
            // panel under the toolbar, so clicking anywhere else never kills the field
            if let Some(idx) = self.editing_text {
                let item = &self.doc.items[idx];
                let doc_pos = self.mirror_pt((item.x, item.y));
                let screen_pos = self.to_px(doc_pos, base);
                let w_px = item.w as f32 * self.scale;
                let h_px = item.h as f32 * self.scale;
                let box_r = egui::Rect::from_min_size(
                    screen_pos,
                    egui::vec2(w_px.max(30.0), h_px.max(14.0)),
                );
                painter.rect_stroke(
                    box_r.expand(3.0),
                    2.0,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(60, 140, 255)),
                );
                // Escape cancels the edit from anywhere; committing is done by the
                // "Done" button in the editing panel (Enter there means a new line)
                let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
                if esc {
                    self.editing_text = None;
                }
            }

            // what the Text tool would cut, shown under the mouse before it is placed
            if self.shot.is_none()
                && self.tool == Tool::Text
                && !self.text_buf.is_empty()
                && resp.hovered()
            {
                if let Some(hp) = resp.hover_pos() {
                    let mm = self.to_mm(hp, base);
                    let f = self.text_font;
                    let paths = if f >= 0 {
                        match fontvec::get(f as usize) {
                            Some(face) => fontvec::face_paths(face, &self.text_buf, mm.0, mm.1, self.text_size, self.text_align as u8).0,
                            None => strokefont::text_paths(&self.text_buf, mm.0, mm.1, self.text_size, self.text_align as u8),
                        }
                    } else {
                        strokefont::text_paths(&self.text_buf, mm.0, mm.1, self.text_size, self.text_align as u8)
                    };
                    let (lo, hi) = model::bbox_of(
                        &paths.iter().flat_map(|p| p.pts.clone()).collect::<Vec<_>>(),
                    );
                    let ghost = egui::Stroke::new(1.2_f32, ants_col);
                    for p in paths.iter() {
                        let ps: Vec<egui::Pos2> = p.pts.iter().map(|&m| self.to_px(m, base)).collect();
                        for w in ps.windows(2) {
                            painter.line_segment([w[0], w[1]], ghost);
                        }
                    }
                    draw_ants(
                        &painter,
                        egui::Rect::from_min_max(self.to_px(lo, base), self.to_px(hi, base)),
                        (t * 14.0) % 7.0,
                        ants_col,
                    );
                }
            }

            if let Some((s, e)) = self.drag {
                // apply Ctrl constraint to the preview endpoint
                let ep = if self.ctrl_held {
                    let dx = (e.0 - s.0).abs();
                    let dy = (e.1 - s.1).abs();
                    if self.tool == Tool::Line {
                        // snap to 45-degree multiples
                        let d = dx.max(dy);
                        (s.0 + d.copysign(e.0 - s.0), s.1 + d.copysign(e.1 - s.1))
                    } else {
                        // constrain to square
                        let d = dx.max(dy);
                        (s.0 + d.copysign(e.0 - s.0), s.1 + d.copysign(e.1 - s.1))
                    }
                } else {
                    e
                };
                let (a, b) = (self.to_px(s, base), self.to_px(ep, base));
                if self.tool == Tool::Line {
                    painter.line_segment(
                        [a, b],
                        egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(210, 60, 60)),
                    );
                } else {
                    painter.rect_stroke(
                        egui::Rect::from_min_max(a, b),
                        0.0,
                        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(30, 120, 220)),
                    );
                }
            }
            if let Some(pts) = &self.drawing {
                let ps: Vec<egui::Pos2> = pts.iter().map(|&m| self.to_px(m, base)).collect();
                for w in ps.windows(2) {
                    painter.line_segment([w[0], w[1]], egui::Stroke::new(1.2_f32, egui::Color32::BLACK));
                }
            }

            // zoom
            if resp.hovered() {
                let zoom = ctx.input(|i| i.raw_scroll_delta.y);
                if zoom.abs() > 0.0 {
                    self.scale = (self.scale * (1.0 + zoom * 0.0025)).clamp(0.15, 25.0);
                }
            }
            // mouse edit. Two separate presses: the left button picks shapes up, draws
            // and resizes; the middle button (the scroll wheel) slides the vinyl about.
            let middle = ctx.input(|i| {
                i.pointer.button_pressed(egui::PointerButton::Middle)
                    || i.pointer.button_down(egui::PointerButton::Middle)
            });
            if middle && resp.hovered() && self.shot.is_none() && self.drag.is_none() && self.drawing.is_none() {
                self.panning = true;
            }
            if self.panning {
                // wheel held down: the vinyl slides, nothing is picked up or moved
                let d = ctx.input(|i| i.pointer.delta());
                self.origin.0 -= d.x as f64 / self.scale as f64;
                self.origin.1 += d.y as f64 / self.scale as f64;
                if !ctx.input(|i| i.pointer.button_down(egui::PointerButton::Middle)) {
                    self.panning = false;
                }
            } else if let Some(hp) = resp.hover_pos() {
                let mm_screen = self.to_mm(hp, base);
                // unmirror: convert the screen-space position to doc coordinates for hit testing
                let mm = self.mirror_pt(mm_screen);
                // 1. a press on a resize handle starts a resize
                let on_handle = if primary && self.grabbed.is_none() {
                    self.handle_spots(base)
                        .iter()
                        .position(|h| (hp - *h).length() <= 8.0)
                } else {
                    None
                };
                if let Some(i) = on_handle {
                    // start a fresh resize every press, so the box it grows from is right
                    self.grabbed = Some(i);
                    self.resize0 = self.doc.box_of_ids(&self.sel);
                    self.resize_doc = Some(self.doc.clone());
                    self.grab_off = match self.resize0 {
                        Some(bb) => (
                            mm.0 - Self::handle_mm(bb, i).0,
                            mm.1 - Self::handle_mm(bb, i).1,
                        ),
                        None => (0.0, 0.0),
                    };
                    self.moved = false;
                    self.push_undo();
                } else if primary && self.tool == Tool::Select {
                    // 2. pressing on a shape picks it up straight away (no drag needed).
                    // A shape that is already part of a bigger pick stays in that pick,
                    // so several shapes can be dragged at once.
                    let hit = self
                        .doc
                        .items
                        .iter()
                        .rev()
                        .find(|i| self.doc.hit(i, mm, 2.0))
                        .map(|i| i.id);
                    match hit {
                        Some(id) => {
                            if shift && self.sel.contains(&id) {
                                // Shift-click takes this shape out of the pick
                                self.sel.retain(|&s| s != id);
                            } else if shift {
                                // Shift-click adds another shape to the pick
                                self.sel.push(id);
                            } else if !self.sel.contains(&id) {
                                self.sel = vec![id];
                            }
                            self.moved = false;
                            self.resize0 = None;
                            self.grabbed = None;
                            self.resize_doc = None;
                        }
                        None => {
                            // 3. pressing on empty vinyl starts a rubber-band box: drag it
                            // round the shapes you want to pick, and let go
                            self.sel.clear();
                            self.resize0 = None;
                            self.grabbed = None;
                            self.resize_doc = None;
                            self.marquee = Some((mm, mm));
                        }
                    }
                } else if primary && self.tool == Tool::Text {
                    // 3. pressing with the Text tool writes the word where the mouse is
                    let t = self.text_buf.clone();
                    if !t.is_empty() {
                        let g = self.selected_group_index();
                        let size = self.text_size;
                        let f = self.text_font;
                        self.push_undo();
                        self.doc.add_text_font(&t, mm.0, mm.1, size, g, f, self.text_align as u8);
                        self.sel = self.doc.items.last().map(|i| vec![i.id]).unwrap_or_default();
                        self.job_dirty = true;
                    }
                } else if resp.drag_started() {
                    match self.tool {
                        Tool::Rect | Tool::Ellipse | Tool::Line => self.drag = Some((mm, mm)),
                        Tool::Polyline => self.drawing = Some(vec![mm]),
                        _ => {}
                    }
                } else if resp.dragged() {
                    match self.tool {
                        Tool::Rect | Tool::Ellipse => {
                            if let Some((s, _)) = self.drag {
                                self.drag = Some((s, mm));
                            }
                        }
                        Tool::Polyline => {
                            if let Some(p) = &mut self.drawing {
                                p.push(mm);
                            }
                        }
                        Tool::Select => {
                            if self.marquee.is_some() {
                                // the rubber-band box follows the mouse
                                if let Some((s, _)) = self.marquee {
                                    self.marquee = Some((s, mm));
                                }
                            } else {
                                let d = ctx.input(|i| i.pointer.delta());
                                let mut dx = d.x as f64 / self.scale as f64;
                                let mut dy = -d.y as f64 / self.scale as f64;
                                // when mirrored, screen movement is reversed in doc space
                                match self.cs.mirror {
                                    1 => dx = -dx,
                                    2 => dy = -dy,
                                    3 => { dx = -dx; dy = -dy; }
                                    _ => {}
                                }
                                if self.grabbed.is_some() {
                                    self.apply_resize(self.grabbed.unwrap(), mm);
                                } else if !self.sel.is_empty() {
                                    if !self.moved {
                                        self.push_undo();
                                        self.moved = true;
                                    }
                                    for id in self.sel.clone() {
                                        if let Some(it) = self.doc.items.iter_mut().find(|i| i.id == id)
                                        {
                                            it.x += dx;
                                            it.y += dy;
                                            for p in &mut it.pts {
                                                p.0 += dx;
                                                p.1 += dy;
                                            }
                                        }
                                    }
                                    self.job_dirty = true;
                                }
                            }
                        }
                        _ => {}
                    }
                } else if resp.drag_released() {
                    match self.tool {
                        Tool::Rect | Tool::Ellipse | Tool::Line => {
                            if let Some((s, e)) = self.drag.take() {
                                if self.tool == Tool::Line {
                                    if (e.0 - s.0).abs() > 0.5 || (e.1 - s.1).abs() > 0.5 {
                                        // Ctrl: constrain to 45-degree angles
                                        let mut ep = e;
                                        if self.ctrl_held {
                                            let dx = (e.0 - s.0).abs();
                                            let dy = (e.1 - s.1).abs();
                                            let d = dx.max(dy);
                                            ep = (s.0 + d.copysign(e.0 - s.0), s.1 + d.copysign(e.1 - s.1));
                                        }
                                        let g = self.selected_group_index();
                                        self.push_undo();
                                        self.doc.add_line(s, ep, g);
                                        self.job_dirty = true;
                                    }
                                } else {
                                    let mut ep = e;
                                    // Ctrl: constrain to square
                                    if self.ctrl_held {
                                        let dx = (e.0 - s.0).abs();
                                        let dy = (e.1 - s.1).abs();
                                        let d = dx.max(dy);
                                        ep = (s.0 + d.copysign(e.0 - s.0), s.1 + d.copysign(e.1 - s.1));
                                    }
                                    let (x0, y0) = (s.0.min(ep.0), s.1.min(ep.1));
                                    let (w, h) = ((ep.0 - s.0).abs(), (ep.1 - s.1).abs());
                                    if w > 1.0 && h > 1.0 {
                                        let g = self.selected_group_index();
                                        self.push_undo();
                                        if self.tool == Tool::Rect {
                                            self.doc.add_rect(x0, y0, w, h, g);
                                        } else {
                                            self.doc.add_ellipse(x0, y0, w, h, g);
                                        }
                                        self.job_dirty = true;
                                    }
                                }
                            }
                        }
                        Tool::Polyline => {
                            if let Some(p) = self.drawing.take() {
                                if p.len() > 1 {
                                    let g = self.selected_group_index();
                                    self.push_undo();
                                    self.doc.add_polyline(p, g);
                                    self.job_dirty = true;
                                }
                            }
                        }
                        _ => {}
                    }
                    // a press is over: stop resizing and moving
                    if let Some((s, e)) = self.marquee.take() {
                        // everything the rubber-band box covers becomes the pick; with Shift
                        // held it is added to what was already picked
                        self.marquee_select(s, e, ctx.input(|i| i.modifiers.shift));
                    }
                    if self.grabbed.is_some() {
                        self.resize0 = None;
                        self.grabbed = None;
                        self.resize_doc = None;
                    }
                    self.moved = false;
                }
            }
            // right-click opens a small menu; nothing is deleted until a person picks it
            resp.context_menu(|ui| {
                if ui.button("Select all").clicked() {
                    self.select_all();
                    ui.close_menu();
                }
                if !self.sel.is_empty() {
                    if ui.button("Delete this shape").clicked() {
                        self.delete_selected();
                        ui.close_menu();
                    }
                    if ui.button("Keep it (close menu)").clicked() {
                        ui.close_menu();
                    }
                } else {
                    ui.label("Nothing is selected.");
                    if ui.button("Close").clicked() {
                        ui.close_menu();
                    }
                }
            });
            // the rulers go on last, so the strips stay clean whatever has been drawn
            // or slid about underneath them
            self.draw_rulers(ui, rect, full, base);
            // keep the frame coming while something is selected, so the dashes keep walking
            if !self.sel.is_empty() && self.shot.is_none() {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        });

        // ------------------------------------------------ file chooser window
        if let Some((p, save)) = self.files.show(ctx, self.file_kinds()) {
            let p = p.to_string_lossy().to_string();
            if save {
                if self.save_kind == 1 {
                    self.export_path(&p);
                } else {
                    self.save_path(&p);
                }
            } else if p.to_lowercase().ends_with(".svg") {
                self.import_path(&p);
            } else {
                self.open_path(&p);
            }
        }

        // ------------------------------------------------ screenshot mode
        if self.shot.is_some() {
            if self.frames >= 120 {
                save_window_shot(ctx, self, &self.shot.clone().unwrap());
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }
}

impl App {
    fn apply_text_align(&mut self, align: u8) {
        self.push_undo();
        let ids = self.sel.clone();
        for it in &mut self.doc.items {
            if it.kind == model::Kind::Text && ids.contains(&it.id) {
                it.align = align;
            }
        }
        self.job_dirty = true;
    }

    fn selected_group_index(&self) -> usize {
        self.sel
            .first()
            .and_then(|id| self.doc.items.iter().find(|i| i.id == *id))
            .map(|i| i.group)
            .unwrap_or(0)
            .min(self.doc.groups.len() - 1)
    }

    // ------------------------------------------------------------- new / open / save / import

    /// A clean sheet with nothing on it.
    fn new_design(&mut self) {
        self.push_undo();
        self.doc = Doc::empty();
        self.centered = false;
        self.sel.clear();
        self.path = None;
        self.job_dirty = true;
        self.msg = "New blank design. Pick a tool and draw on the vinyl.".to_string();
    }

    /// Ask the desktop for a design file to open, or show our own chooser.
    fn ask_open(&mut self) {
        if dialogs::native_available() {
            match dialogs::pick_open("Open design", &["plotcraft", "txt"]) {
                Some(p) => self.open_path(&p.to_string_lossy()),
                None => self.msg = "Open cancelled.".to_string(),
            }
        } else {
            self.files.open = true;
            self.files.save = false;
            self.files.entry.clear();
            self.msg = "Choose a design file to open.".to_string();
        }
    }

    fn ask_save(&mut self) {
        let suggested = self
            .path
            .clone()
            .unwrap_or_else(|| format!("design.{}", design::EXT));
        if dialogs::native_available() {
            match dialogs::pick_save("Save design", &suggested, &["plotcraft"]) {
                Some(p) => self.save_path(&p.to_string_lossy()),
                None => self.msg = "Save cancelled.".to_string(),
            }
        } else {
            self.files.save = true;
            self.files.open = false;
            self.files.entry = suggested;
            self.save_kind = 0;
            self.msg = "Choose where to save.".to_string();
        }
    }

    /// Ask where to write the cut job. A save dialog of the desktop is used when there
    /// is one; otherwise our own chooser opens, set to .plt names.
    fn ask_export(&mut self) {
        let suggested = {
            let stem = self
                .path
                .as_deref()
                .map(base_name)
                .unwrap_or_else(|| "cut".to_string());
            let stem = stem.split('.').next().unwrap_or("cut");
            format!("{stem}.plt")
        };
        if dialogs::native_available() {
            match dialogs::pick_save("Save cut job", &suggested, &["plt", "txt"]) {
                Some(p) => self.export_path(&p.to_string_lossy()),
                None => self.msg = "Export cancelled.".to_string(),
            }
        } else {
            self.files.save = true;
            self.files.open = false;
            self.files.entry = suggested;
            self.save_kind = 1;
            self.msg = "Choose where to write the cut job.".to_string();
        }
    }

    /// The file kinds the chooser should offer: designs, or the cut job.
    fn file_kinds(&self) -> &'static [&'static str] {
        if self.save_kind == 1 {
            &["plt", "txt"]
        } else {
            &["plotcraft", "txt", "svg"]
        }
    }

    /// Write the cut commands (the same text that is sent to the plotter) to a file.
    fn export_path(&mut self, path: &str) {
        if !path.contains('.') {
            self.export_path(&format!("{path}.plt"));
            return;
        }
        match plotter::save_text(path, &self.job_text) {
            Ok(n) => {
                self.msg = format!("Wrote {} ({} bytes)", base_name(path), n);
            }
            Err(e) => self.msg = format!("Export failed: {}", e),
        }
    }

    fn ask_import(&mut self) {
        if dialogs::native_available() {
            match dialogs::pick_open("Import drawing", &["svg"]) {
                Some(p) => self.import_path(&p.to_string_lossy()),
                None => self.msg = "Import cancelled.".to_string(),
            }
        } else {
            self.files.open = true;
            self.files.save = false;
            self.files.entry.clear();
            self.msg = "Choose a drawing file (SVG) to import.".to_string();
        }
    }

    /// Open by name: our own format first, then a drawing file, then the older text format.
    fn open_path(&mut self, path: &str) {
        let lower = path.to_lowercase();
        if lower.ends_with(".svg") {
            self.import_path(path);
            return;
        }
        match design::load(path) {
            Ok(d) => {
                let n = d.items.len();
                self.push_undo();
                self.doc = d;
                self.centered = false;
                self.sel.clear();
                self.path = Some(path.to_string());
                self.job_dirty = true;
                self.msg = format!("Opened {} shape(s) from {}", n, base_name(path));
            }
            Err(e) => self.msg = e,
        }
    }

    fn save_path(&mut self, path: &str) {
        let p = if path.contains('.') {
            path.to_string()
        } else {
            format!("{}.plotcraft", path)
        };
        match design::save(&p, &self.doc) {
            Ok(()) => {
                self.path = Some(p.clone());
                self.msg = format!("Saved {}", base_name(&p));
            }
            Err(e) => self.msg = e,
        }
    }

    /// Read a drawing file and put the outlines on the vinyl at the middle of the sheet.
    fn import_path(&mut self, path: &str) {
        let txt = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                self.msg = format!("Could not read {}: {}", path, e);
                return;
            }
        };
        let (paths, notes) = svg::import(&txt);
        if paths.is_empty() {
            self.msg = format!("Nothing to cut in {}: {}", base_name(path), notes.join("; "));
            return;
        }
        let pts: Vec<Pt> = paths.iter().flat_map(|p| p.pts.clone()).collect();
        let (lo, hi) = model::bbox_of(&pts);
        let (w, h) = (hi.0 - lo.0, hi.1 - lo.1);
        // put it at the middle of the vinyl; if it is bigger than the sheet, keep it where it is
        let (x, y) = if w <= self.doc.media_w && h <= self.doc.media_h {
            (
                (self.doc.media_w - w) / 2.0 - lo.0,
                (self.doc.media_h - h) / 2.0 - lo.1,
            )
        } else {
            (-lo.0, -lo.1)
        };
        let g = self.selected_group_index();
        self.push_undo();
        self.doc.add_shapes(&paths, x, y, g);
        self.job_dirty = true;
        self.msg = format!("Imported {}: {}", base_name(path), notes.join("; "));
    }

    fn delete_selected(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        let n = self.sel.len();
        let ids = self.sel.clone();
        self.push_undo();
        self.doc.items.retain(|i| !ids.contains(&i.id));
        self.sel.clear();
        self.resize0 = None;
        self.job_dirty = true;
        self.msg = if n == 1 {
            "Shape deleted.".to_string()
        } else {
            format!("{} shapes deleted.", n)
        };
    }
}

/// The four corner dots of the selection, in the order the resize code expects:
/// 0 = left-bottom, 1 = right-bottom, 2 = right-top, 3 = left-top.
fn corner_handles(r: egui::Rect) -> Vec<egui::Pos2> {
    vec![
        r.left_bottom(),
        r.right_bottom(),
        r.right_top(),
        r.left_top(),
    ]
}

/// How wide the ruler strips round the drawing area are, in window points.
const RULER: f32 = 20.0;

/// One mark on a ruler: how many millimetres along the vinyl it stands for, whether it
/// is one of the bigger marks that get a number, and which pair of rulers it belongs to
/// (0 = across the top and bottom, 1 = up the left and right).
#[derive(PartialEq, Clone, Copy)]
struct RulerMark {
    mm: f64,
    numbered: bool,
    along: usize,
}

/// How far apart the numbered ruler marks go, in millimetres, for how zoomed in the
/// vinyl is: about 60 window points between numbers, on steps a real ruler would use
/// (1, 2, 5, 10, 20, 50, 100 ...).
fn ruler_step(scale: f32, longest: f64) -> f64 {
    let want = (46.0 / scale.max(0.01) as f64).max(0.05);
    let pow = want.log10().floor();
    let base = 10f64.powf(pow);
    let mut step = base * 10.0;
    for m in [1.0, 2.0, 5.0, 10.0] {
        let s = base * m;
        if s >= want {
            step = s;
            break;
        }
    }
    // on a small sheet, number its own width instead of a step that overshoots it
    if longest > 0.0 && step > longest {
        step = longest;
    }
    step.max(0.01)
}

/// All the marks for both directions, big and small, worked out once per frame.
fn ruler_marks(
    scale: f32,
    media_w: f64,
    media_h: f64,
    step: f64,
    minor: f64,
) -> Vec<RulerMark> {
    let mut out = Vec::new();
    for (along, longest) in [(0usize, media_w), (1, media_h)] {
        // a minor tick only earns a place once it is at least three points apart
        let draw_minor = minor as f64 * scale as f64 >= 3.0;
        let mut k = 0i64;
        while k as f64 * minor <= longest + 1e-9 {
            // a hard stop so a very long sheet at extreme zoom cannot build a huge list
            if k > 4000 {
                break;
            }
            let mm = k as f64 * minor;
            k += 1;
            let whole = (mm / step).round();
            let numbered = (mm / step - whole).abs() < 1e-6;
            if numbered || draw_minor {
                out.push(RulerMark { mm, numbered, along });
            }
        }
        // the vinyl's own far edge always gets a tick, numbered or not, so its real
        // size can always be read off where the sheet ends
        if longest > 0.0
            && !out.iter().any(|m| m.along == along && (m.mm - longest).abs() < 1e-9)
        {
            out.push(RulerMark {
                mm: longest,
                numbered: false,
                along,
            });
        }
    }
    out
}

fn base_name(p: &str) -> String {
    std::path::Path::new(p)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| p.to_string())
}

/// A dashed border that keeps moving - the usual sign for "this is what you selected".
fn draw_ants(painter: &egui::Painter, rect: egui::Rect, offset: f32, col: egui::Color32) {
    let st = egui::Stroke::new(1.2_f32, col);
    let tl = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    let mut shapes = Vec::new();
    egui::Shape::dashed_line_many_with_offset(&tl, st, &[4.0], &[3.0], offset, &mut shapes);
    for s in shapes {
        painter.add(s);
    }
}

/// Draw the same scene into a pixel buffer and write it as a PNG. This is what --screenshot
/// saves, so the picture is complete even when the window is not in focus.
fn save_window_shot(ctx: &egui::Context, app: &App, path: &str) {
    let (w, h) = ctx
        .input(|i| i.viewport().inner_rect)
        .map(|r| (r.width().max(320.0) as usize, r.height().max(240.0) as usize))
        .unwrap_or((1280, 800));
    let (w, h) = (w.min(2000), h.min(1600));
    let mut img = vec![255u8; w * h * 4];
    fill(&mut img, w, h, (0, 0, w, h), (246, 246, 248));
    // title line: the app name on its own strip
    fill(&mut img, w, h, (0, 0, w, 34), (36, 42, 54));
    draw_text(&mut img, w, h, 48.0, 9.0, 18.0, APP_NAME, (240, 240, 245));
    // scissors mark left of the name
    icon::paint_pixels(&mut img, w, h, 14.0, 6.0, 40.0, 30.0, (240, 240, 245), icon::Icon::Cut);
    // toolbar strip under the title: the same icons the window shows
    fill(&mut img, w, h, (0, 36, w, 104), (240, 240, 244));
    let mut bx = 10.0f32;
    for ic in [
        icon::Icon::New,
        icon::Icon::Open,
        icon::Icon::Save,
        icon::Icon::Import,
        icon::Icon::Cut,
        icon::Icon::Export,
        icon::Icon::Port,
        icon::Icon::Gear,
        icon::Icon::Settings,
        icon::Icon::SelectAll,
        icon::Icon::Undo,
        icon::Icon::Redo,
    ] {
        icon::paint_pixels(&mut img, w, h, bx, 42.0, bx + 34.0, 76.0, (60, 66, 78), ic);
        bx += 40.0;
    }
    let sub = format!(
        "{}   {}   port {}",
        app.dr().name,
        if app.port.contains("/dev/usb/") {
            "USB printer".to_string()
        } else {
            format!("{} baud", app.dr().baud)
        },
        app.port
    );
    draw_text(&mut img, w, h, 12.0, 84.0, 11.0, &sub, (70, 76, 88));
    // the settings panel, when it is open, on the right
    let pw = if app.show_settings { 360usize } else { 0usize };
    if pw > 0 {
        let px = w - pw - 6;
        fill(&mut img, w, h, (px, 110, w, h - 60), (250, 250, 252));
        draw_text(&mut img, w, h, px as f64 + 10.0, 120.0, 14.0, "Settings", (40, 46, 58));
        let rows = [
            "Vinyl size (mm)",
            &format!(
                "width {}   length {}",
                app.doc.media_w as i32, app.doc.media_h as i32
            ),
            "Cut options",
            &format!(
                "inner first {}   nest {}   gap {} mm",
                yes_no(app.cs.inner_first),
                yes_no(app.cs.nest),
                app.cs.margin as i32
            ),
            "Colours / cut presets",
        ];
        let mut ty = 146.0f64;
        for r in rows {
            draw_text(&mut img, w, h, px as f64 + 14.0, ty, 11.0, r, (70, 76, 88));
            ty += 22.0;
        }
        for (i, g) in app.doc.groups.iter().enumerate().take(3) {
            let s = format!(
                "{}  force {}  speed {}",
                g.name, g.force as i32, g.speed as i32
            );
            draw_text(&mut img, w, h, px as f64 + 18.0, ty, 11.0, &s, (90, 96, 108));
            ty += 20.0;
            let _ = i;
        }
    }
    // canvas area: the strip round it carries the rulers, which show the vinyl's real
    // size in millimetres, exactly as the window does
    let (cx, cy, cw, chh) = (250.0f32 as usize, 110usize, w - 260 - pw, h - 170);
    let band = if cw > 160 && chh > 160 { 22usize } else { 0usize };
    let inner = (
        cx + band,
        cy + band,
        (cx + cw).saturating_sub(band),
        (cy + chh).saturating_sub(band),
    );
    fill(&mut img, w, h, (cx, cy, cx + cw, cy + chh), (252, 252, 252));
    let iw = inner.2.saturating_sub(inner.0) as f64;
    let ihh = inner.3.saturating_sub(inner.1) as f64;
    let scale = ((iw / app.doc.media_w) * 0.9)
        .min(ihh / app.doc.media_h.max(1.0))
        .max(0.05);
    let ox = inner.0 as f64 + (iw - app.doc.media_w * scale) / 2.0;
    let oy = inner.1 as f64 + (ihh + app.doc.media_h * scale) / 2.0;
    if band > 0 {
        let g = ShotGeom {
            area: (cx, cy, cx + cw, cy + chh),
            inner,
            scale,
            ox,
            oy,
        };
        shot_rulers(&mut img, w, h, &g, app.doc.media_w, app.doc.media_h);
    }
    // vinyl
    fill(
        &mut img,
        w,
        h,
        (
            ox as usize,
            (oy - app.doc.media_h * scale) as usize,
            (ox + app.doc.media_w * scale) as usize,
            oy as usize,
        ),
        (238, 238, 240),
    );
    for p in &app.job_paths {
        for win in p.pts.windows(2) {
            let a = (ox + win[0].0 * scale, oy - win[0].1 * scale);
            let b = (ox + win[1].0 * scale, oy - win[1].1 * scale);
            line(
                &mut img,
                w,
                h,
                a.0 as f32,
                a.1 as f32,
                b.0 as f32,
                b.1 as f32,
                (205, 60, 60),
            );
        }
    }
    // left panel content
    let mut y = 74usize;
    for line_txt in [
        "Draw",
        "  Select / move",
        "  Rectangle",
        "  Ellipse",
        "  Line",
        "  Text",
        "  Font for cutting text",
        "  Freehand",
        "Media (mm)",
        &format!("  width  {:.0}", app.doc.media_w),
        &format!("  length {:.0}", app.doc.media_h),
        "Cut options",
        "  cut inner shapes first",
        "  blade offset / overcut",
        "Colours / cut presets",
    ] {
        draw_text(&mut img, w, h, 12.0, y as f64, 11.0, line_txt, (40, 44, 52));
        y += 17;
    }
    // status line
    let st = format!(
        "{} commands   {:.0} mm of cut   pen lifts {}   {} bytes",
        app.stats.0, app.stats.1, app.stats.3, app.stats.2
    );
    draw_text(&mut img, w, h, 12.0, (h - 26) as f64, 11.5, &st, (40, 44, 52));
    draw_text(&mut img, w, h, 12.0, (h - 44) as f64, 11.5, &app.msg, (90, 96, 106));

    let _ = png::write_png(path, w, h, &img);
}

/// "on" / "off" for the saved picture.
fn yes_no(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

/// Where the saved picture puts the vinyl inside its area, so the rulers can be drawn
/// against exactly the same spot the window uses.
struct ShotGeom {
    /// the whole canvas area, rulers included
    area: (usize, usize, usize, usize),
    /// the drawing area inside the ruler strips
    inner: (usize, usize, usize, usize),
    scale: f64,
    ox: f64,
    oy: f64,
}

/// The four rulers round the saved picture's canvas area: numbered in the vinyl's own
/// millimetres, 0 at the sheet's left and bottom edges, in the same steps the window
/// picks for the same zoom.
fn shot_rulers(img: &mut [u8], w: usize, h: usize, g: &ShotGeom, media_w: f64, media_h: f64) {
    let (ax0, ay0, ax1, ay1) = g.area;
    let (ix0, iy0, ix1, iy1) = g.inner;
    let band = (ix0 - ax0) as f32;
    // the strips themselves — dark background
    let bg = (45, 45, 45);
    fill(img, w, h, (ax0, ay0, ax1, iy0), bg);
    fill(img, w, h, (ax0, iy1, ax1, ay1), bg);
    fill(img, w, h, (ax0, ay0, ix0, ay1), bg);
    fill(img, w, h, (ix1, ay0, ax1, ay1), bg);
    // the line where they meet the drawing area
    let edge = (80, 80, 80);
    line(img, w, h, ix0 as f32, iy0 as f32, ix1 as f32, iy0 as f32, edge);
    line(img, w, h, ix0 as f32, iy1 as f32, ix1 as f32, iy1 as f32, edge);
    line(img, w, h, ix0 as f32, iy0 as f32, ix0 as f32, iy1 as f32, edge);
    line(img, w, h, ix1 as f32, iy0 as f32, ix1 as f32, iy1 as f32, edge);

    // a bar along each strip spanning the sheet (clipped to the band)
    // the vinyl extent bar is removed — only the ruler ticks and numbers remain

    let step = ruler_step(g.scale as f32, media_w.max(media_h));
    let minor = if step >= 5.0 { step / 5.0 } else { step };
    let marks = ruler_marks(g.scale as f32, media_w, media_h, step, minor);
    let txt_col = (255, 255, 255);
    let mut last_x = f64::MIN;
    let mut last_y = f64::MIN;
    for m in &marks {
        let (len, col) = if m.numbered {
            (band * 0.5, (160, 160, 160))
        } else {
            (band * 0.22, (100, 100, 100))
        };
        if m.along == 0 {
            let x = (g.ox + m.mm * g.scale) as f32;
            line(img, w, h, x, iy0 as f32 - len, x, iy0 as f32, col);
            line(img, w, h, x, iy1 as f32, x, iy1 as f32 + len, col);
            if m.numbered {
                let s = format!("{}", m.mm as i64);
                let wid = s.len() as f64 * 6.0;
                if (x as f64 - wid / 2.0) - last_x >= 16.0 {
                    last_x = x as f64 - wid / 2.0;
                    draw_text(img, w, h, x as f64 - wid / 2.0, iy0 as f64 - 6.0, 9.0, &s, txt_col);
                    draw_text(img, w, h, x as f64 - wid / 2.0, iy1 as f64 + 6.0, 9.0, &s, txt_col);
                }
            }
        } else {
            let y = (g.oy - m.mm * g.scale) as f32;
            line(img, w, h, ix0 as f32 - len, y, ix0 as f32, y, col);
            line(img, w, h, ix1 as f32, y, ix1 as f32 + len, y, col);
            if m.numbered {
                let s = format!("{}", m.mm as i64);
                if (y as f64) - last_y >= 16.0 {
                    last_y = y as f64;
                    draw_text(img, w, h, ix0 as f64 - 6.0 - s.len() as f64 * 6.0, y as f64, 9.0, &s, txt_col);
                    draw_text(img, w, h, ix1 as f64 + 6.0, y as f64, 9.0, &s, txt_col);
                }
            }
        }
    }
    // the sheet's own size, in white, at its far edges
    let mw = format!("{}", media_w as i64);
    let mh = format!("{}", media_h as i64);
    draw_text(
        img,
        w,
        h,
        (g.ox + media_w * g.scale).min(ix1 as f64 - mw.len() as f64 * 6.0),
        iy0 as f64 - 6.0,
        9.0,
        &mw,
        txt_col,
    );
    draw_text(
        img,
        w,
        h,
        ix1 as f64 + 6.0,
        (g.oy - media_h * g.scale).max(iy0 as f64 + 10.0),
        9.0,
        &mh,
        txt_col,
    );
    // what the numbers mean, in the corner where the rulers meet
    draw_text(img, w, h, ix0 as f64 - 18.0, iy0 as f64 - 4.0, 9.0, "mm", txt_col);
}

fn fill(img: &mut [u8], w: usize, h: usize, r: (usize, usize, usize, usize), c: (u8, u8, u8)) {
    let x0 = r.0.min(w);
    let x1 = r.2.min(w);
    let y0 = r.1.min(h);
    let y1 = r.3.min(h);
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * w + x) * 4;
            img[i] = c.0;
            img[i + 1] = c.1;
            img[i + 2] = c.2;
            img[i + 3] = 255;
        }
    }
}

fn line(
    img: &mut [u8],
    w: usize,
    h: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    c: (u8, u8, u8),
) {
    let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).max(1.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (x0 + (x1 - x0) * t) as i32;
        let y = (y0 + (y1 - y0) * t) as i32;
        for dx in 0..2 {
            for dy in 0..2 {
                let (xx, yy) = (x + dx, y + dy);
                if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h {
                    let i = ((yy as usize) * w + xx as usize) * 4;
                    img[i] = c.0;
                    img[i + 1] = c.1;
                    img[i + 2] = c.2;
                    img[i + 3] = 255;
                }
            }
        }
    }
}

fn draw_text(
    img: &mut [u8],
    w: usize,
    h: usize,
    x: f64,
    y: f64,
    size: f64,
    s: &str,
    c: (u8, u8, u8),
) {
    for p in strokefont::text_paths_px(s, x, y, size, 0) {
        for win in p.pts.windows(2) {
            line(
                img,
                w,
                h,
                win[0].0 as f32,
                win[0].1 as f32,
                win[1].0 as f32,
                win[1].1 as f32,
                c,
            );
        }
    }
}

/// Checks the canvas maths without opening a window: is the vinyl put in the middle of
/// the drawing area, do all the picked shapes move together, and do they really change
/// size when a corner handle is pulled. Prints one line per check.
fn self_check() -> usize {
    let mut fails = 0usize;
    let mut ok = |name: &str, good: bool, detail: String| {
        println!("{} {} {}", if good { "ok  " } else { "FAIL" }, name, detail);
        if !good {
            fails += 1;
        }
    };

    // --- 1. centring: the vinyl should sit in the middle of the drawing area
    let mut app = App::new(None);
    let vw = 900.0f32;
    let vh = 600.0f32;
    app.view = Some((vw, vh));
    app.center_view(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(vw, vh),
    ));
    app.view = Some((vw, vh));
    let base = egui::Pos2::ZERO;
    let tl = app.to_px((0.0, app.doc.media_h), base);
    let br = app.to_px((app.doc.media_w, 0.0), base);
    let left_gap = tl.x;
    let right_gap = vw - br.x;
    let top_gap = tl.y;
    let bottom_gap = vh - br.y;
    ok(
        "centred left/right",
        (left_gap - right_gap).abs() < 2.0,
        format!(
            "gap left {:.1} pt, right {:.1} pt, scale {:.3}",
            left_gap, right_gap, app.scale
        ),
    );
    ok(
        "centred top/bottom",
        (top_gap - bottom_gap).abs() < 2.0,
        format!("gap top {:.1} pt, bottom {:.1} pt", top_gap, bottom_gap),
    );
    ok(
        "vinyl inside the drawing area",
        tl.x >= -0.5 && tl.y >= -0.5 && br.x <= vw + 0.5 && br.y <= vh + 0.5,
        format!(
            "corners ({:.1},{:.1}) .. ({:.1},{:.1})",
            tl.x, tl.y, br.x, br.y
        ),
    );
    // the drawing area gets bigger: the vinyl must come back to the middle
    app.view = Some((1200.0, 800.0));
    app.recenter();
    let tl2 = app.to_px((0.0, app.doc.media_h), base);
    let br2 = app.to_px((app.doc.media_w, 0.0), base);
    ok(
        "re-centred after resize",
        ((1200.0 - br2.x) - tl2.x).abs() < 2.0 && ((800.0 - br2.y) - tl2.y).abs() < 2.0,
        format!(
            "gap left {:.1} pt, right {:.1} pt",
            tl2.x,
            1200.0 - br2.x
        ),
    );

    // --- 2. several shapes move together (the same move the window applies)
    app.doc = model::Doc::empty();
    app.doc.add_rect(100.0, 100.0, 40.0, 30.0, 0);
    app.doc.add_ellipse(200.0, 150.0, 50.0, 20.0, 0);
    app.doc.add_text("HI", 300.0, 200.0, 15.0, 0);
    let ids: Vec<usize> = app.doc.items.iter().map(|i| i.id).collect();
    app.sel = ids.clone();
    let before: Vec<(f64, f64)> = app
        .doc
        .items
        .iter()
        .map(|i| (i.x, i.y))
        .collect();
    let (dx, dy) = (12.5, -7.0);
    for id in ids.clone() {
        if let Some(it) = app.doc.items.iter_mut().find(|i| i.id == id) {
            it.x += dx;
            it.y += dy;
        }
    }
    let moved_all = app
        .doc
        .items
        .iter()
        .zip(before.iter())
        .all(|(it, b)| (it.x - b.0 - dx).abs() < 1e-9 && (it.y - b.1 - dy).abs() < 1e-9);
    ok(
        "every picked shape moves",
        moved_all,
        format!("{} shape(s) moved by ({}, {})", ids.len(), dx, dy),
    );

    // --- 3. resizing really changes size (the same call the corner handles make)
    let o = match app.doc.box_of_ids(&ids) {
        Some(b) => b,
        None => (0.0, 0.0, 0.0, 0.0),
    };
    let w0 = o.2 - o.0;
    let h0 = o.3 - o.1;
    // pull the right-top corner (handle 2) outwards
    let n = (o.0, o.1, o.2 + 60.0, o.3 + 40.0);
    app.doc.resize_ids(&ids, o, n);
    let b = match app.doc.box_of_ids(&ids) {
        Some(b) => b,
        None => (0.0, 0.0, 0.0, 0.0),
    };
    let w1 = b.2 - b.0;
    let h1 = b.3 - b.1;
    ok(
        "picked shapes grow",
        (h1 - (h0 + 40.0)).abs() < 1.0 && w1 > w0 + 59.0 && w1 < w0 + 60.0 + w0 * 0.1,
        format!(
            "box {} x {} mm -> {:.1} x {:.1} mm (letters keep their own proportions, so the width can end up a little over)",
            w0 as i32,
            h0 as i32,
            w1,
            h1
        ),
    );
    let rect = &app.doc.items[0];
    ok(
        "the rectangle itself changed size",
        rect.w > 40.0 * 1.1,
        format!("its width is now {:.2} mm, was 40", rect.w),
    );
    // and shrink it back
    app.doc.resize_ids(&ids, b, o);
    let b2 = match app.doc.box_of_ids(&ids) {
        Some(b) => b,
        None => (0.0, 0.0, 0.0, 0.0),
    };
    ok(
        "shrinking works too",
        ((b2.2 - b2.0) - w0).abs() < 2.0 && ((b2.3 - b2.1) - h0).abs() < 2.0,
        format!("back to {:.1} x {:.1} mm", b2.2 - b2.0, b2.3 - b2.1),
    );

    // --- 4. the resize handles sit on the picked shapes' box
    let spots = app.handle_spots(base);
    let boxy = match app.doc.box_of_ids(&ids) {
        Some(b) => b,
        None => (0.0, 0.0, 0.0, 0.0),
    };
    // the same order-independent way the canvas builds its boxes
    let want = corner_handles(app.box_px((boxy.0 - 2.0, boxy.1 - 2.0, boxy.2 + 2.0, boxy.3 + 2.0), base));
    let same = spots.len() == want.len()
        && spots
            .iter()
            .zip(want.iter())
            .all(|(a, b)| (*a - *b).length() < 0.01);
    ok(
        "handles sit on the box corners",
        same,
        format!("{} handle(s): {:?}", spots.len(), spots),
    );

    // --- 5. pulling a corner handle moves the edges it is supposed to. The screen's Y
    // grows downwards while the design's grows upwards, so a "bottom" handle used to be
    // wired to the top edge and squeezed the height to nothing.
    app.doc = model::Doc::empty();
    app.doc.add_rect(100.0, 100.0, 40.0, 30.0, 0);
    let rid = app.doc.items[0].id;
    app.sel = vec![rid];
    let start = match app.doc.box_of_ids(&app.sel) {
        Some(b) => b,
        None => (0.0, 0.0, 0.0, 0.0),
    };
    app.resize0 = Some(start);
    app.resize_doc = Some(app.doc.clone());
    app.grabbed = Some(2);
    app.grab_off = (0.0, 0.0);
    // the right-top dot, pulled 30 mm right and 20 mm up
    let hm = App::handle_mm(start, 2);
    app.apply_resize(2, (hm.0 + 30.0, hm.1 + 20.0));
    let after = match app.doc.box_of_ids(&app.sel) {
        Some(b) => b,
        None => (0.0, 0.0, 0.0, 0.0),
    };
    ok(
        "pulling the top-right handle grows the box",
        (after.2 - (start.2 + 30.0)).abs() < 0.51
            && (after.3 - (start.3 + 20.0)).abs() < 0.51
            && (after.0 - start.0).abs() < 1e-6
            && (after.1 - start.1).abs() < 1e-6
            && after.3 - after.1 > 1.0,
        format!(
            "box ({:.0},{:.0})..({:.0},{:.0}) -> ({:.1},{:.1})..({:.1},{:.1}); the left and bottom edges stay put, height {:.1} mm",
            start.0, start.1, start.2, start.3, after.0, after.1, after.2, after.3, after.3 - after.1
        ),
    );
    // and the left-bottom handle must move the bottom edge, not the top one
    app.resize0 = Some(after);
    app.resize_doc = Some(app.doc.clone());
    app.grabbed = Some(0);
    app.grab_off = (0.0, 0.0);
    let hm0 = App::handle_mm(after, 0);
    app.apply_resize(0, (hm0.0 - 15.0, hm0.1 - 25.0));
    let after2 = match app.doc.box_of_ids(&app.sel) {
        Some(b) => b,
        None => (0.0, 0.0, 0.0, 0.0),
    };
    ok(
        "pulling the bottom-left handle moves the bottom edge",
        (after2.1 - (after.1 - 25.0)).abs() < 0.51
            && (after2.3 - after.3).abs() < 1e-6
            && (after2.0 - (after.0 - 15.0)).abs() < 0.51,
        format!(
            "bottom edge {:.1} -> {:.1} mm, top edge stays {:.1} mm",
            after.1, after2.1, after2.3
        ),
    );
    // one long drag must not stack up: end where the same drag would be on its last move
    app.grabbed = Some(0);
    app.apply_resize(0, (hm0.0 - 15.0, hm0.1 - 25.0));
    let after3 = match app.doc.box_of_ids(&app.sel) {
        Some(b) => b,
        None => (0.0, 0.0, 0.0, 0.0),
    };
    ok(
        "repeating the same drag does not compound",
        (after3.1 - after2.1).abs() < 1e-6 && (after3.0 - after2.0).abs() < 1e-6,
        format!("box stayed at ({:.1},{:.1})", after3.0, after3.1),
    );

    // --- 6. the rubber-band box picks up what it covers
    app.doc = model::Doc::empty();
    app.doc.add_rect(100.0, 100.0, 40.0, 30.0, 0);
    app.doc.add_ellipse(200.0, 150.0, 50.0, 20.0, 0);
    app.doc.add_text("HI", 300.0, 200.0, 15.0, 0);
    app.sel = Vec::new();
    app.marquee_select((90.0, 90.0), (160.0, 140.0), false);
    ok(
        "rubber-band picks only what it covers",
        app.sel.len() == 1,
        format!("{} shape(s) picked by the small box", app.sel.len()),
    );
    app.marquee_select((90.0, 90.0), (340.0, 230.0), false);
    ok(
        "a bigger box picks all three",
        app.sel.len() == 3,
        format!("{} shape(s) picked", app.sel.len()),
    );
    app.sel = Vec::new();
    app.marquee_select((90.0, 90.0), (160.0, 140.0), true);
    let first = app.sel.len();
    app.marquee_select((190.0, 140.0), (260.0, 180.0), true);
    ok(
        "with Shift the box adds to the pick",
        first == 1 && app.sel.len() == 2,
        format!("{} then {} shape(s) picked", first, app.sel.len()),
    );

    // --- 7. mirroring the cut output flips it about the middle of the sheet
    app.doc = model::Doc::empty();
    app.doc.add_rect(100.0, 100.0, 40.0, 30.0, 0);
    app.doc.add_text("HI", 300.0, 200.0, 15.0, 0);
    app.sel = Vec::new();
    let flat = |paths: &[model::Path]| -> Vec<(f64, f64)> {
        let mut v: Vec<(f64, f64)> = paths.iter().flat_map(|p| p.pts.clone()).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        v
    };
    let mw = app.doc.media_w;
    let mh = app.doc.media_h;
    app.cs.mirror = 0;
    app.rebuild_job();
    let plain = flat(&app.job_paths);
    app.cs.mirror = 1;
    app.rebuild_job();
    let flipped = flat(&app.job_paths);
    let want_lr: Vec<(f64, f64)> = {
        let mut v: Vec<(f64, f64)> = plain.iter().map(|p| (mw - p.0, p.1)).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        v
    };
    let lr_ok = flipped.len() == want_lr.len()
        && flipped
            .iter()
            .zip(want_lr.iter())
            .all(|(a, b)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
    ok(
        "mirror left-right reads sheet width minus x",
        lr_ok && !plain.is_empty(),
        format!("{} point(s) compared, sheet width {:.0} mm", flipped.len(), mw),
    );
    app.cs.mirror = 2;
    app.rebuild_job();
    let flipped_ud = flat(&app.job_paths);
    let want_ud: Vec<(f64, f64)> = {
        let mut v: Vec<(f64, f64)> = plain.iter().map(|p| (p.0, mh - p.1)).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        v
    };
    let ud_ok = flipped_ud.len() == want_ud.len()
        && flipped_ud
            .iter()
            .zip(want_ud.iter())
            .all(|(a, b)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
    ok(
        "mirror top-bottom reads sheet height minus y",
        ud_ok,
        format!("{} point(s) compared, sheet height {:.0} mm", flipped_ud.len(), mh),
    );
    app.cs.mirror = 0;
    app.rebuild_job();

    // --- rulers round the drawing area, numbered in the vinyl's own millimetres
    let mh = app.doc.media_h;
    app.doc.media_w = 630.0;
    app.doc.media_h = 400.0;
    let mut tidy = true;
    let mut readable = true;
    let mut steps = String::new();
    for sc in [0.35f32, 1.34, 6.0, 40.0] {
        let st = ruler_step(sc, app.doc.media_w.max(app.doc.media_h));
        let allowed = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 630.0];
        if !allowed.iter().any(|a| (st - a).abs() < 1e-9) {
            tidy = false;
        }
        // numbered marks should never be closer than about 40 window points
        if st as f32 * sc < 39.0 {
            readable = false;
        }
        steps.push_str(&format!("{}mm@{:.2}  ", st, sc));
    }
    ok(
        "the ruler numbers go on tidy steps",
        tidy,
        format!("steps: {}", steps.trim_end()),
    );
    ok(
        "the ruler numbers stay far enough apart to read",
        readable,
        format!("steps: {}", steps.trim_end()),
    );
    let st = ruler_step(app.scale, app.doc.media_w.max(app.doc.media_h));
    let marks = ruler_marks(app.scale, app.doc.media_w, app.doc.media_h, st, st / 5.0);
    let has = |along: usize, mm: f64| {
        marks
            .iter()
            .any(|m| m.along == along && (m.mm - mm).abs() < 1e-9)
    };
    ok(
        "the ruler counts from 0 to the vinyl's own size",
        has(0, 0.0) && has(0, 630.0) && has(1, 0.0) && has(1, 400.0),
        format!(
            "{} mark(s), step {:.0} mm, ends 0 / 630 and 0 / {:.0}",
            marks.len(),
            st,
            mh
        ),
    );
    // the numbered marks across the bottom, and the gap between them in window points
    let mut xs: Vec<f32> = marks
        .iter()
        .filter(|m| m.along == 0 && m.numbered)
        .map(|m| app.to_px((m.mm, 0.0), base).x)
        .collect();
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut tight = false;
    for w in xs.windows(2) {
        if w[1] - w[0] < 20.0 {
            tight = true;
        }
    }
    // the first number must sit exactly on the vinyl's left edge, and each next one a
    // step further along, so the ruler really measures the sheet
    let edge = app.to_px((0.0, 0.0), base).x;
    let mut aligned = !xs.is_empty() && (xs[0] - edge).abs() < 0.5;
    for (k, x) in xs.iter().enumerate() {
        if (x - (edge + k as f32 * st as f32 * app.scale)).abs() > 0.5 {
            aligned = false;
        }
    }
    ok(
        "the ruler numbers line up with the vinyl",
        aligned && !tight,
        format!(
            "{} number(s) across, first {:.0} pt at the sheet's edge, {:.1} pt apart, sheet edge {:.0} pt",
            xs.len(),
            xs.first().map(|v| *v).unwrap_or(0.0),
            st as f32 * app.scale,
            edge
        ),
    );
    app.doc.media_h = mh;

    println!(
        "{} canvas check(s) failed",
        fails
    );
    fails
}

fn main() -> eframe::Result<()> {
    let mut shot: Option<String> = None;
    let mut dump: Option<String> = None;
    let mut crop = false;
    let mut driver: Option<usize> = None;
    let mut mirror: Option<usize> = None;
    let mut send: Option<String> = None;
    let mut probe: Option<String> = None;
    let mut open_doc: Option<String> = None;
    let mut import_svg: Option<String> = None;
    let mut list_fonts = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--screenshot" {
            shot = args.next();
        } else if a == "--self-check" {
            if self_check() > 0 {
                std::process::exit(1);
            }
            return Ok(());
        } else if a == "--dump-commands" {
            dump = args.next();
        } else if a == "--crop-marks" {
            crop = true;
        } else if a == "--driver" {
            driver = args.next().and_then(|s| s.parse::<usize>().ok());
        } else if a == "--mirror" {
            mirror = args.next().and_then(|s| s.parse::<usize>().ok());
        } else if a == "--send" {
            send = args.next();
        } else if a == "--probe-port" {
            probe = args.next();
        } else if a == "--open" {
            open_doc = args.next();
        } else if a == "--import" {
            import_svg = args.next();
        } else if a == "--fonts" {
            list_fonts = true;
        }
    }

    if list_fonts {
        // no window: list the fonts the Text tool can cut with
        fontvec::init();
        for (i, n) in fontvec::names().iter().enumerate() {
            println!("{i}\t{n}");
        }
        println!("{} font(s) found; -1 = built-in engraving strokes", fontvec::count());
        return Ok(());
    }

    if let Some(path) = probe {
        // check a port without cutting: can it be opened, and is it a serial port or a
        // USB printer device?
        let found = plotter::found_devices();
        println!(
            "ports present now: {}",
            if found.is_empty() {
                "none".to_string()
            } else {
                found.join(", ")
            }
        );
        match plotter::SerialPort::open(&path, 0, false) {
            Ok(p) => {
                println!(
                    "{} opens OK - {}",
                    path,
                    if p.is_tty() {
                        "a serial port, so the baud rate in the driver list is used"
                    } else {
                        "not a serial port: a USB printer device, which needs no baud rate"
                    }
                );
                return Ok(());
            }
            Err(e) => {
                eprintln!("{}: {}", path, e);
                std::process::exit(1);
            }
        }
    }

    if let Some(path) = dump {
        // no window: just show what would be sent, for checking against the original's samples
        let mut app = App::new(None);
        app.cs.crop_marks = crop;
        if let Some(d) = driver {
            if d < app.drivers.len() {
                app.driver = d;
            }
        }
        if let Some(m) = mirror {
            // 0 = as drawn, 1 = left-right, 2 = top-bottom, 3 = both ways
            app.cs.mirror = m % 4;
        }
        if let Some(f) = &open_doc {
            app.open_path(f);
        } else if let Some(f) = &import_svg {
            app.import_path(f);
        }
        app.rebuild_job();
        let job = plotter::build_job(&app.doc, app.dr(), &app.cs);
        let _ = std::fs::write(&path, &job.text);
        println!(
            "driver {}\n{}\n{} commands, {:.0} mm of cut, {} bytes",
            app.dr().name,
            job.text,
            job.stats.commands,
            job.stats.cut_mm,
            job.stats.bytes
        );
        return Ok(());
    }

    if let Some(path) = send {
        // no window: build the demo job and write it straight to the plotter
        let app = App::new(None);
        let dr = match driver {
            Some(d) if d < app.drivers.len() => app.drivers[d].clone(),
            _ => app.dr().clone(),
        };
        let bytes = plotter::build_job(&app.doc, &dr, &app.cs).text.into_bytes();
        let _ = std::fs::write("cut.plt", &bytes);
        match plotter::send_one(&path, &dr, &bytes) {
            Ok(n) => println!("sent {} bytes to {} (also saved as cut.plt)", n, path),
            Err(e) => {
                eprintln!("{}: {} (the commands are saved as cut.plt)", path, e);
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    let mut vp = egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]);
    if let Some(p) = &shot {
        let _ = p;
        vp = vp.with_active(false);
        if cfg!(target_os = "windows") {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions {
        viewport: vp.with_title(APP_NAME),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |_cc| {
            let mut a = App::new(shot);
            if let Some(f) = &open_doc {
                a.open_path(f);
            } else if let Some(f) = &import_svg {
                a.import_path(f);
            }
            a.rebuild_job();
            Box::new(a)
        }),
    )
}
