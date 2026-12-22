//! The design file: a plain text format that holds everything on the vinyl.
//!
//! One line per shape, tab separated, so a person can open it in a text editor and read it.
//! Lines starting with # are comments. Numbers are millimetres.

use crate::model::{Doc, Group, Kind, Path, Pt};

pub const EXT: &str = "plotcraft";

fn num(v: f64) -> String {
    let s = format!("{:.4}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn pts_text(pts: &[Pt]) -> String {
    pts.iter()
        .map(|p| format!("{},{}", num(p.0), num(p.1)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn read_pts(s: &str) -> Vec<Pt> {
    let mut out = Vec::new();
    for tok in s.split_whitespace() {
        let mut it = tok.split(',');
        if let (Some(a), Some(b)) = (it.next(), it.next()) {
            if let (Ok(x), Ok(y)) = (a.parse(), b.parse()) {
                out.push((x, y));
            }
        }
    }
    out
}

pub fn save(path: &str, d: &Doc) -> Result<(), String> {
    let mut t = String::new();
    t.push_str("# PlotCraft design - millimetres, one shape per line\n");
    t.push_str(&format!("media\t{}\t{}\n", num(d.media_w), num(d.media_h)));
    for (i, g) in d.groups.iter().enumerate() {
        t.push_str(&format!(
            "group\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            i,
            g.name,
            g.mode,
            num(g.force),
            num(g.speed),
            num(g.offset),
            num(g.overcut)
        ));
    }
    for it in &d.items {
        match it.kind {
            Kind::Rect => t.push_str(&format!(
                "rect\t{}\t{}\t{}\t{}\t{}\n",
                num(it.x),
                num(it.y),
                num(it.w),
                num(it.h),
                it.group
            )),
            Kind::Ellipse => t.push_str(&format!(
                "ellipse\t{}\t{}\t{}\t{}\t{}\n",
                num(it.x),
                num(it.y),
                num(it.w),
                num(it.h),
                it.group
            )),
            Kind::Line => t.push_str(&format!(
                "line\t{}\t{}\t{}\t{}\t{}\n",
                num(it.x),
                num(it.y),
                num(it.x + it.w),
                num(it.y + it.h),
                it.group
            )),
            Kind::Text => t.push_str(&format!(
                "text\t{}\t{}\t{}\t{}\t{}\t{}\n",
                num(it.x),
                num(it.y),
                num(it.h),
                it.font,
                it.group,
                it.text.replace('\t', " ").replace('\n', " ")
            )),
            Kind::Polyline => t.push_str(&format!(
                "free\t{}\t{}\n",
                it.group,
                pts_text(&it.pts)
            )),
            Kind::Shapes => {
                for p in &it.paths {
                    t.push_str(&format!(
                        "shapes\t{}\t{}\t{}\t{}\n",
                        num(it.x),
                        num(it.y),
                        it.group,
                        pts_text(&p.pts)
                    ));
                }
            }
        }
    }
    std::fs::write(path, t).map_err(|e| format!("could not write {}: {}", path, e))
}

/// Read a design file. Anything it cannot understand is skipped, not treated as an error.
pub fn load(path: &str) -> Result<Doc, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {}", path, e))?;
    let mut d = Doc::empty();
    for line in txt.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let p: Vec<&str> = line.split('\t').collect();
        match p.first().copied().unwrap_or("") {
            "media" if p.len() >= 3 => {
                if let (Ok(w), Ok(h)) = (p[1].parse(), p[2].parse()) {
                    d.media_w = w;
                    d.media_h = h;
                }
            }
            "group" if p.len() >= 8 => {
                let g = Group {
                    name: p[2].to_string(),
                    mode: p[3].parse().unwrap_or(0),
                    force: p[4].parse().unwrap_or(120.0),
                    speed: p[5].parse().unwrap_or(18.0),
                    offset: p[6].parse().unwrap_or(0.2),
                    overcut: p[7].parse().unwrap_or(0.2),
                    enabled: true,
                };
                if d.groups.len() == 1 && d.groups[0].name == "Cut" && p[1] == "0" {
                    d.groups[0] = g;
                } else {
                    d.groups.push(g);
                }
            }
            "rect" if p.len() >= 6 => {
                if let (Ok(x), Ok(y), Ok(w), Ok(h), Ok(g)) =
                    (p[1].parse(), p[2].parse(), p[3].parse(), p[4].parse(), p[5].parse())
                {
                    d.add_rect(x, y, w, h, g);
                }
            }
            "ellipse" if p.len() >= 6 => {
                if let (Ok(x), Ok(y), Ok(w), Ok(h), Ok(g)) =
                    (p[1].parse(), p[2].parse(), p[3].parse(), p[4].parse(), p[5].parse())
                {
                    d.add_ellipse(x, y, w, h, g);
                }
            }
            "line" if p.len() >= 6 => {
                let g: usize = p[5].parse().unwrap_or(0);
                let a = (p[1].parse().ok(), p[2].parse().ok());
                let b = (p[3].parse().ok(), p[4].parse().ok());
                if let (Some(ax), Some(ay)) = a {
                    if let (Some(bx), Some(by)) = b {
                        d.add_line((ax, ay), (bx, by), g);
                    }
                }
            }
            "text" if p.len() >= 6 => {
                if let (Ok(x), Ok(y), Ok(s), Ok(f), Ok(g)) = (
                    p[1].parse(),
                    p[2].parse(),
                    p[3].parse(),
                    p[4].parse(),
                    p[5].parse(),
                ) {
                    d.add_text_font(&p[6], x, y, s, g, f, 0);
                }
            }
            "free" if p.len() >= 3 => {
                let pts = read_pts(p[2]);
                if pts.len() > 1 {
                    d.add_polyline(pts, p[1].parse().unwrap_or(0));
                }
            }
            "shapes" if p.len() >= 5 => {
                let x: f64 = p[1].parse().unwrap_or(0.0);
                let y: f64 = p[2].parse().unwrap_or(0.0);
                let g: usize = p[3].parse().unwrap_or(0);
                let pts = read_pts(p[4]);
                if pts.len() > 1 {
                    // group consecutive shapes lines under one item: add, then keep appending
                    let closed = pts.first() == pts.last();
                    let path = Path { pts, closed };
                    // is the last item a shapes item at the same place?
                    let join = d
                        .items
                        .last()
                        .map(|i| {
                            i.kind == Kind::Shapes
                                && (i.x - x).abs() < 1e-9
                                && (i.y - y).abs() < 1e-9
                        })
                        .unwrap_or(false);
                    if join {
                        if let Some(i) = d.items.last_mut() {
                            i.paths.push(path);
                            let all: Vec<Pt> = i.paths.iter().flat_map(|q| q.pts.clone()).collect();
                            let (lo, hi) = crate::model::bbox_of(&all);
                            i.w = hi.0 - lo.0;
                            i.h = hi.1 - lo.1;
                        }
                    } else {
                        d.add_shapes(&[path], x, y, g);
                    }
                }
            }
            // the older design.txt shape lines, so files from earlier builds still open
            "M" if p.len() >= 3 => {
                if let (Ok(w), Ok(h)) = (p[1].parse(), p[2].parse()) {
                    d.media_w = w;
                    d.media_h = h;
                }
            }
            "R" if p.len() >= 6 => {
                if let (Ok(x), Ok(y), Ok(w), Ok(h), Ok(g)) =
                    (p[1].parse(), p[2].parse(), p[3].parse(), p[4].parse(), p[5].parse())
                {
                    d.add_rect(x, y, w, h, g);
                }
            }
            "E" if p.len() >= 6 => {
                if let (Ok(x), Ok(y), Ok(w), Ok(h), Ok(g)) =
                    (p[1].parse(), p[2].parse(), p[3].parse(), p[4].parse(), p[5].parse())
                {
                    d.add_ellipse(x, y, w, h, g);
                }
            }
            "T" if p.len() >= 5 => {
                if let (Ok(x), Ok(y), Ok(s)) = (p[1].parse(), p[2].parse(), p[3].parse()) {
                    d.add_text(p[4], x, y, s, 0);
                }
            }
            "L" if p.len() >= 6 => {
                let g: usize = p[5].parse().unwrap_or(0);
                let a = (p[1].parse().ok(), p[2].parse().ok());
                let b = (p[3].parse().ok(), p[4].parse().ok());
                if let (Some(ax), Some(ay)) = a {
                    if let (Some(bx), Some(by)) = b {
                        d.add_line((ax, ay), (bx, by), g);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(d)
}
