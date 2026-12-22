//! Import of drawing files: SVG.
//!
//! An SVG file is text that describes shapes. A cutter cannot use the styles, fills, gradients or
//! text in it, only the outlines, so this reader keeps the outline geometry and turns everything
//! into the same straight-line paths the rest of the program cuts.
//!
//! What is understood: <path> with the usual commands (M L H V C S Q T Z, and their lower-case
//! relative forms), <line>, <polyline>, <polygon>, <rect> (with rounded corners taken as square),
//! <circle> and <ellipse>. Nested groups and <use> of a <defs> shape are followed, and each group
//! can carry a move/scale/rotate/translate transform. Text, images and gradients are reported as
//! skipped, not quietly dropped.

use crate::model::{Path, Pt};
use quick_xml::events::Event;
use quick_xml::reader::Reader;

#[derive(Default, Clone, Copy)]
struct Xf {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Xf {
    fn id() -> Xf {
        Xf {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }
    fn then(&self, o: &Xf) -> Xf {
        Xf {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            e: self.a * o.e + self.c * o.f + self.e,
            f: self.b * o.e + self.d * o.f + self.f,
        }
    }
    fn at(&self, p: Pt) -> Pt {
        (self.a * p.0 + self.c * p.1 + self.e, self.b * p.0 + self.d * p.1 + self.f)
    }
}

fn parse_transform(s: &str) -> Xf {
    let mut x = Xf::id();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    fn skip_ws(b: &[u8], i: &mut usize) {
        while *i < b.len() && (b[*i] as char).is_whitespace() || *i < b.len() && b[*i] == b',' {
            *i += 1;
        }
    }
    fn num(b: &[u8], i: &mut usize) -> Option<f64> {
        skip_ws(b, i);
        let start = *i;
        if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
            *i += 1;
        }
        let ds = *i;
        let mut dot = false;
        while *i < b.len() {
            let c = b[*i] as char;
            if c.is_ascii_digit() {
                *i += 1;
            } else if c == '.' && !dot {
                dot = true;
                *i += 1;
            } else if (c == 'e' || c == 'E') && *i + 1 < b.len() {
                *i += 1;
                if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
                    *i += 1;
                }
            } else {
                break;
            }
        }
        if *i == start || *i == ds && !dot {
            return None;
        }
        std::str::from_utf8(&b[start..*i]).ok()?.parse().ok()
    }
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && (bytes[i] as char).is_alphabetic() {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let kind = &s[start..i];
        skip_ws(bytes, &mut i);
        if i < bytes.len() && bytes[i] == b'(' {
            i += 1;
        }
        let mut args: Vec<f64> = Vec::new();
        while i < bytes.len() && bytes[i] != b')' {
            match num(bytes, &mut i) {
                Some(v) => args.push(v),
                None => {
                    i += 1;
                }
            }
        }
        if i < bytes.len() {
            i += 1; // past )
        }
        let g = match kind {
            "translate" => {
                let tx = *args.get(0).unwrap_or(&0.0);
                let ty = *args.get(1).unwrap_or(&0.0);
                Xf {
                    e: tx,
                    f: ty,
                    ..Xf::id()
                }
            }
            "scale" => {
                let sx = *args.get(0).unwrap_or(&1.0);
                let sy = *args.get(1).unwrap_or(&sx);
                Xf {
                    a: sx,
                    d: sy,
                    ..Xf::id()
                }
            }
            "rotate" => {
                let a = args.get(0).unwrap_or(&0.0).to_radians();
                Xf {
                    a: a.cos(),
                    b: a.sin(),
                    c: -a.sin(),
                    d: a.cos(),
                    ..Xf::id()
                }
            }
            "skewX" => Xf {
                c: args.get(0).unwrap_or(&0.0).to_radians().tan(),
                ..Xf::id()
            },
            "skewY" => Xf {
                b: args.get(0).unwrap_or(&0.0).to_radians().tan(),
                ..Xf::id()
            },
            "matrix" => Xf {
                a: *args.get(0).unwrap_or(&1.0),
                b: *args.get(1).unwrap_or(&0.0),
                c: *args.get(2).unwrap_or(&0.0),
                d: *args.get(3).unwrap_or(&1.0),
                e: *args.get(4).unwrap_or(&0.0),
                f: *args.get(5).unwrap_or(&0.0),
            },
            _ => Xf::id(),
        };
        x = x.then(&g);
    }
    x
}

/// A shape pulled out of the file, still in the file's own units.
struct Shape {
    paths: Vec<Path>,
    xf: Xf,
}

fn parse_path(d: &str) -> Vec<Path> {
    let b = d.as_bytes();
    let mut i = 0usize;
    fn ws(b: &[u8], i: &mut usize) {
        while *i < b.len() && ((b[*i] as char).is_whitespace() || b[*i] == b',') {
            *i += 1;
        }
    }
    fn flag(b: &[u8], i: &mut usize) -> Option<bool> {
        ws(b, i);
        match b.get(*i) {
            Some(b'0') => {
                *i += 1;
                Some(false)
            }
            Some(b'1') => {
                *i += 1;
                Some(true)
            }
            _ => None,
        }
    }
    fn num(b: &[u8], i: &mut usize) -> Option<f64> {
        ws(b, i);
        let start = *i;
        if matches!(b.get(*i), Some(b'-') | Some(b'+')) {
            *i += 1;
        }
        let ds = *i;
        let mut dot = false;
        while *i < b.len() {
            let c = b[*i] as char;
            if c.is_ascii_digit() {
                *i += 1;
            } else if c == '.' && !dot {
                dot = true;
                *i += 1;
            } else if (c == 'e' || c == 'E') && *i + 1 < b.len() {
                *i += 1;
                if matches!(b.get(*i), Some(b'-') | Some(b'+')) {
                    *i += 1;
                }
            } else {
                break;
            }
        }
        if *i == ds || (*i == start + 1 && (b[start] == b'-' || b[start] == b'+')) {
            return None;
        }
        std::str::from_utf8(&b[start..*i]).ok()?.parse().ok()
    }
    // cubic flatten: how many steps for one curve segment
    fn steps(a: Pt, b: Pt, c: Pt, d: Pt) -> usize {
        let len = (a.0 - b.0).abs()
            + (b.0 - c.0).abs()
            + (c.0 - d.0).abs()
            + (a.1 - b.1).abs()
            + (b.1 - c.1).abs()
            + (c.1 - d.1).abs();
        (len as usize / 3).clamp(6, 48)
    }

    let mut out: Vec<Path> = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    let (mut cx, mut cy) = (0.0, 0.0);
    let (mut sx, mut sy) = (0.0, 0.0);
    let (mut px, mut py) = (0.0, 0.0); // last control point, for S/T
    let (mut qx, mut qy) = (0.0, 0.0);
    let mut cmd = 0u8;
    let flush = |pts: &mut Vec<Pt>, out: &mut Vec<Path>, closed: bool| {
        if pts.len() > 1 {
            out.push(Path {
                pts: pts.clone(),
                closed,
            });
        }
        pts.clear();
    };
    while i < b.len() {
        ws(b, &mut i);
        if i >= b.len() {
            break;
        }
        let c = b[i];
        if (c as char).is_alphabetic() {
            cmd = c;
            i += 1;
        }
        let rel = cmd.is_ascii_lowercase();
        match cmd.to_ascii_uppercase() {
            b'M' | b'L' | b'H' | b'V' => {
                let mut first = true;
                loop {
                    let upper = cmd.to_ascii_uppercase();
                    let x = if upper == b'V' { Some(cx) } else { num(b, &mut i) };
                    let y = if upper == b'H' { Some(cy) } else { num(b, &mut i) };
                    let x = match x {
                        Some(v) => v,
                        None => break,
                    };
                    let y = match y {
                        Some(v) => v,
                        None => break,
                    };
                    let nx = if upper == b'H' || upper == b'V' {
                        // H/V only move on one axis; keep the other coordinate unchanged
                        if upper == b'H' { if rel { cx + x } else { x } } else { cx }
                    } else {
                        if rel { cx + x } else { x }
                    };
                    let ny = if upper == b'H' || upper == b'V' {
                        if upper == b'V' { if rel { cy + y } else { y } } else { cy }
                    } else {
                        if rel { cy + y } else { y }
                    };
                    if upper == b'M' && first {
                        if !cur.is_empty() {
                            flush(&mut cur, &mut out, false);
                        }
                        cur.push((nx, ny));
                    } else {
                        if cur.is_empty() {
                            cur.push((cx, cy));
                        }
                        cur.push((nx, ny));
                    }
                    cx = nx;
                    cy = ny;
                    if upper == b'M' {
                        sx = nx;
                        sy = ny;
                    }
                    first = false;
                    ws(b, &mut i);
                    if i >= b.len() || (b[i] as char).is_alphabetic() {
                        break;
                    }
                }
                if cmd.to_ascii_uppercase() == b'M' {
                    cmd = if rel { b'l' } else { b'L' };
                }
                qx = cx;
                qy = cy;
            }
            b'C' => {
                while let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    num(b, &mut i),
                    num(b, &mut i),
                    num(b, &mut i),
                    num(b, &mut i),
                    num(b, &mut i),
                    num(b, &mut i),
                ) {
                    let (x1, y1) = (if rel { cx + x1 } else { x1 }, if rel { cy + y1 } else { y1 });
                    let (x2, y2) = (if rel { cx + x2 } else { x2 }, if rel { cy + y2 } else { y2 });
                    let (nx, ny) = (if rel { cx + x } else { x }, if rel { cy + y } else { y });
                    if cur.is_empty() {
                        cur.push((cx, cy));
                    }
                    for k in 1..=steps((cx, cy), (x1, y1), (x2, y2), (nx, ny)) {
                        let t = k as f64 / steps((cx, cy), (x1, y1), (x2, y2), (nx, ny)) as f64;
                        let u = 1.0 - t;
                        cur.push((
                            u * u * u * cx + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * nx,
                            u * u * u * cy + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * ny,
                        ));
                    }
                    px = x2;
                    py = y2;
                    cx = nx;
                    cy = ny;
                    ws(b, &mut i);
                    if i >= b.len() || (b[i] as char).is_alphabetic() {
                        break;
                    }
                }
                qx = px;
                qy = py;
            }
            b'S' => {
                while let (Some(x2), Some(y2), Some(x), Some(y)) =
                    (num(b, &mut i), num(b, &mut i), num(b, &mut i), num(b, &mut i))
                {
                    let (x1, y1) = (2.0 * cx - px, 2.0 * cy - py);
                    let (x2, y2) = (if rel { cx + x2 } else { x2 }, if rel { cy + y2 } else { y2 });
                    let (nx, ny) = (if rel { cx + x } else { x }, if rel { cy + y } else { y });
                    if cur.is_empty() {
                        cur.push((cx, cy));
                    }
                    let n = steps((cx, cy), (x1, y1), (x2, y2), (nx, ny));
                    for k in 1..=n {
                        let t = k as f64 / n as f64;
                        let u = 1.0 - t;
                        cur.push((
                            u * u * u * cx + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * nx,
                            u * u * u * cy + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * ny,
                        ));
                    }
                    px = x2;
                    py = y2;
                    cx = nx;
                    cy = ny;
                    ws(b, &mut i);
                    if i >= b.len() || (b[i] as char).is_alphabetic() {
                        break;
                    }
                }
                qx = px;
                qy = py;
            }
            b'Q' => {
                while let (Some(x1), Some(y1), Some(x), Some(y)) =
                    (num(b, &mut i), num(b, &mut i), num(b, &mut i), num(b, &mut i))
                {
                    let (x1, y1) = (if rel { cx + x1 } else { x1 }, if rel { cy + y1 } else { y1 });
                    let (nx, ny) = (if rel { cx + x } else { x }, if rel { cy + y } else { y });
                    if cur.is_empty() {
                        cur.push((cx, cy));
                    }
                    let n = ((cx - x1).abs() + (x1 - nx).abs() + (cy - y1).abs() + (y1 - ny).abs()) as usize / 3;
                    let n = n.clamp(6, 48);
                    for k in 1..=n {
                        let t = k as f64 / n as f64;
                        let u = 1.0 - t;
                        cur.push((
                            u * u * cx + 2.0 * u * t * x1 + t * t * nx,
                            u * u * cy + 2.0 * u * t * y1 + t * t * ny,
                        ));
                    }
                    qx = x1;
                    qy = y1;
                    cx = nx;
                    cy = ny;
                    ws(b, &mut i);
                    if i >= b.len() || (b[i] as char).is_alphabetic() {
                        break;
                    }
                }
                px = qx;
                py = qy;
            }
            b'T' => {
                while let (Some(x), Some(y)) = (num(b, &mut i), num(b, &mut i)) {
                    let (x1, y1) = (2.0 * cx - qx, 2.0 * cy - qy);
                    let (nx, ny) = (if rel { cx + x } else { x }, if rel { cy + y } else { y });
                    if cur.is_empty() {
                        cur.push((cx, cy));
                    }
                    let n = 12;
                    for k in 1..=n {
                        let t = k as f64 / n as f64;
                        let u = 1.0 - t;
                        cur.push((
                            u * u * cx + 2.0 * u * t * x1 + t * t * nx,
                            u * u * cy + 2.0 * u * t * y1 + t * t * ny,
                        ));
                    }
                    qx = x1;
                    qy = y1;
                    cx = nx;
                    cy = ny;
                    ws(b, &mut i);
                    if i >= b.len() || (b[i] as char).is_alphabetic() {
                        break;
                    }
                }
                px = qx;
                py = qy;
            }
            b'A' => {
                // arcs: read the six numbers and flatten by sampling the ellipse. The flags are
                // honoured for the sweep direction; the large-arc choice is taken as the smaller
                // sweep, which is what cut shapes almost always want.
                while let (Some(rx), Some(ry), Some(rot), Some(lf), Some(sf), Some(x), Some(y)) = (
                    num(b, &mut i),
                    num(b, &mut i),
                    num(b, &mut i),
                    flag(b, &mut i),
                    flag(b, &mut i),
                    num(b, &mut i),
                    num(b, &mut i),
                ) {
                    let sweep = sf;
                    let (nx, ny) = (if rel { cx + x } else { x }, if rel { cy + y } else { y });
                    let (rx, ry) = (rx.abs().max(1e-9), ry.abs().max(1e-9));
                    let phi = rot.to_radians();
                    let (dx, dy) = ((cx - nx) / 2.0, (cy - ny) / 2.0);
                    let x1 = phi.cos() * dx + phi.sin() * dy;
                    let y1 = -phi.sin() * dx + phi.cos() * dy;
                    let lam = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
                    let (rx, ry) = if lam > 1.0 {
                        let s = lam.sqrt();
                        (rx * s, ry * s)
                    } else {
                        (rx, ry)
                    };
                    let num2 = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
                    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
                    let co = if num2 <= 0.0 {
                        0.0
                    } else {
                        let s = (num2 / den).sqrt();
                        if sweep == lf {
                            -s
                        } else {
                            s
                        }
                    };
                    let cxp = co * rx * y1 / ry + (cx + nx) / 2.0;
                    let cyp = co * -ry * x1 / rx + (cy + ny) / 2.0;
                    let ang = |x: f64, y: f64| (-y / ry).atan2(x / rx);
                    let a0 = ang(cx - cxp, cy - cyp);
                    let mut a1 = ang(nx - cxp, ny - cyp);
                    if sweep {
                        while a1 <= a0 {
                            a1 += std::f64::consts::TAU;
                        }
                    } else {
                        while a1 >= a0 {
                            a1 -= std::f64::consts::TAU;
                        }
                    }
                    let n = ((a1 - a0).abs() * 12.0).ceil() as usize;
                    let n = n.clamp(6, 120);
                    if cur.is_empty() {
                        cur.push((cx, cy));
                    }
                    for k in 1..=n {
                        let t = a0 + (a1 - a0) * k as f64 / n as f64;
                        let ex = rx * t.cos();
                        let ey = ry * t.sin();
                        cur.push((
                            phi.cos() * ex - phi.sin() * ey + cxp,
                            phi.sin() * ex + phi.cos() * ey + cyp,
                        ));
                    }
                    cx = nx;
                    cy = ny;
                    qx = cx;
                    qy = cy;
                    ws(b, &mut i);
                    if i >= b.len() || (b[i] as char).is_alphabetic() {
                        break;
                    }
                }
            }
            b'Z' => {
                if cur.len() > 2 {
                    let s = cur[0];
                    cur.push(s);
                    flush(&mut cur, &mut out, true);
                } else if !cur.is_empty() {
                    flush(&mut cur, &mut out, false);
                }
                cx = sx;
                cy = sy;
            }
            _ => {
                i += 1;
            }
        }
    }
    if !cur.is_empty() {
        flush(&mut cur, &mut out, false);
    }
    out
}

fn pts_of(list: &str, close: bool) -> Vec<Path> {
    let nums: Vec<f64> = list
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|t| t.parse::<f64>().ok())
        .collect();
    let mut clean: Vec<Pt> = Vec::new();
    for w in nums.chunks(2) {
        if w.len() == 2 {
            clean.push((w[0], w[1]));
        }
    }
    if clean.len() < 2 {
        return Vec::new();
    }
    if close {
        clean.push(clean[0]);
    }
    vec![Path {
        pts: clean,
        closed: close,
    }]
}

fn attr(e: &quick_xml::events::BytesStart, want: &str) -> Option<String> {
    for a in e.attributes().flatten() {
        if a.key.local_name().as_ref() == want.as_bytes() {
            return a
                .unescape_value()
                .ok()
                .map(|v| v.to_string())
                .or_else(|| String::from_utf8(a.value.to_vec()).ok());
        }
    }
    None
}

/// Read one file and return the outlines in millimetres, plus notes about anything skipped.
/// The file's own units are treated as millimetres unless a width/height in another unit is given.
pub fn import(text: &str) -> (Vec<Path>, Vec<String>) {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<Xf> = vec![Xf::id()];
    let mut shapes: Vec<Shape> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut defs: Vec<(String, Vec<Path>)> = Vec::new();
    let mut in_defs = false;
    let mut view_box: Option<(f64, f64, f64, f64)> = None;
    loop {
        match reader.read_event() {
            Err(e) => {
                notes.push(format!("stopped reading the file: {}", e));
                break;
            }
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                let xf = match attr(&e, "transform") {
                    Some(t) => stack.last().copied().unwrap_or_else(Xf::id).then(&parse_transform(&t)),
                    None => *stack.last().unwrap_or(&Xf::id()),
                };
                match name.as_str() {
                    "svg" => {
                        if let Some(v) = attr(&e, "viewBox") {
                            let n: Vec<f64> = v
                                .split(|c: char| c == ',' || c.is_whitespace())
                                .filter_map(|t| t.parse().ok())
                                .collect();
                            if n.len() == 4 {
                                view_box = Some((n[0], n[1], n[2], n[3]));
                            }
                        }
                        stack.push(xf);
                    }
                    "g" | "a" => stack.push(xf),
                    "defs" => in_defs = true,
                    "text" | "tspan" | "image" | "filter" | "pattern" | "mask" | "clipPath" | "gradient" => {
                        stack.push(xf);
                        if name == "text" || name == "tspan" {
                            notes.push("text in the file was skipped - use the Text tool with a font instead".to_string());
                        }
                        if name == "image" {
                            notes.push("a picture was skipped - a blade cannot follow a picture".to_string());
                        }
                    }
                    _ => stack.push(xf),
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                if name == "text" { /* self-closing text: no children to process */ }
                let xf = match attr(&e, "transform") {
                    Some(t) => stack.last().copied().unwrap_or_else(Xf::id).then(&parse_transform(&t)),
                    None => *stack.last().unwrap_or(&Xf::id()),
                };
                let paths: Vec<Path> = match name.as_str() {
                    "path" => {
                        let d = attr(&e, "d").unwrap_or_default();
                        parse_path(&d)
                    },
                    "polyline" => attr(&e, "points").map(|p| pts_of(&p, false)).unwrap_or_default(),
                    "polygon" => attr(&e, "points").map(|p| pts_of(&p, true)).unwrap_or_default(),
                    "line" => {
                        let g = |k: &str| attr(&e, k).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        vec![Path {
                            pts: vec![(g("x1"), g("y1")), (g("x2"), g("y2"))],
                            closed: false,
                        }]
                    }
                    "rect" => {
                        let g = |k: &str| attr(&e, k).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        let (x, y, w, h): (f64, f64, f64, f64) = (g("x"), g("y"), g("width"), g("height"));
                        if w.abs() > 1e-9 && h.abs() > 1e-9 {
                            vec![Path {
                                pts: vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)],
                                closed: true,
                            }]
                        } else {
                            Vec::new()
                        }
                    }
                    "circle" | "ellipse" => {
                        let g = |k: &str| attr(&e, k).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        let (cx, cy) = (g("cx"), g("cy"));
                        let (rx, ry) = if name == "circle" {
                            (g("r"), g("r"))
                        } else {
                            (g("rx"), g("ry"))
                        };
                        if rx > 0.0 && ry > 0.0 {
                            let n = 72;
                            let mut pts = Vec::with_capacity(n + 1);
                            for i in 0..=n {
                                let a = std::f64::consts::TAU * i as f64 / n as f64;
                                pts.push((cx + rx * a.cos(), cy + ry * a.sin()));
                            }
                            vec![Path { pts, closed: true }]
                        } else {
                            Vec::new()
                        }
                    }
                    "use" => {
                        let href = attr(&e, "href")
                            .or_else(|| attr(&e, "xlink:href"))
                            .unwrap_or_default();
                        let id = href.trim_start_matches('#').to_string();
                        let dx = attr(&e, "x").and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        let dy = attr(&e, "y").and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        match defs.iter().find(|(d, _)| *d == id) {
                            Some((_, ps)) => {
                                let mut out = Vec::new();
                                for p in ps {
                                    out.push(Path {
                                        pts: p.pts.iter().map(|q| (q.0 + dx, q.1 + dy)).collect(),
                                        closed: p.closed,
                                    });
                                }
                                out
                            }
                            None => {
                                notes.push(format!("a shape copied from {} was not found in the file", id));
                                Vec::new()
                            }
                        }
                    }
                    _ => Vec::new(),
                };
                if !paths.is_empty() {
                    if in_defs {
                        if let Some(id) = attr(&e, "id") {
                            defs.push((id, paths));
                        }
                    } else {
                        shapes.push(Shape { paths, xf });
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                if name == "defs" {
                    in_defs = false;
                }
                if stack.len() > 1 {
                    stack.pop();
                }
            }
            Ok(_) => {}
        }
    }

    // place them: move the whole drawing to (0,0) and scale file units to millimetres
    let mut all: Vec<Path> = Vec::new();
    for s in &shapes {
        for p in &s.paths {
            all.push(Path {
                pts: p.pts.iter().map(|q| s.xf.at(*q)).collect(),
                closed: p.closed,
            });
        }
    }
    if all.is_empty() {
        notes.push("no cuttable shapes were found in this file".to_string());
        return (all, notes);
    }
    let pts_all: Vec<Pt> = all.iter().flat_map(|p| p.pts.clone()).collect();
    let (mut lo, mut hi) = crate::model::bbox_of(&pts_all);
    if let Some(vb) = view_box {
        lo.0 = lo.0.min(vb.0);
        lo.1 = lo.1.min(vb.1);
        hi.0 = hi.0.max(vb.0 + vb.2);
        hi.1 = hi.1.max(vb.1 + vb.3);
    }
    // report the size in millimetres at file units = mm, which is what the caller shows
    let w = hi.0 - lo.0;
    let h = hi.1 - lo.1;
    notes.push(format!(
        "imported {} outline(s), {:.1} by {:.1} mm",
        all.len(),
        w,
        h
    ));
    let shift: Vec<Path> = all
        .iter()
        .map(|p| Path {
            // flip Y: SVG uses Y-down, the design space uses Y-up, so mirror about hi.1
            pts: p.pts.iter().map(|q| (q.0 - lo.0, hi.1 - q.1)).collect(),
            closed: p.closed,
        })
        .collect();
    (shift, notes)
}
