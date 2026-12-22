//! A single-stroke vector font: every glyph is made of pen strokes, which is exactly how a pen
//! plotter and a vinyl cutter draw letters. Coordinates are in an em box (y = 0 top, y = 1 bottom).

use super::model::Path;

const GLYPHS: &str = r#"A|.7|0,1 .35,0 .7,1/0,.65 .7,.65
B|.65|0,0 0,1/0,0 .5,0 .65,.2 .5,.5 0,.5/.5,.5 .65,.75 .5,1 0,1
C|.7| .2,.15 .5,0 .65,.15/.2,.15 .2,.85/.2,.85 .5,1 .65,.85
D|.65|0,0 0,1/.5,0 .65,.3 .65,.7 .5,1/0,0 .5,0
E|.6|0,0 0,1/0,0 .6,0/0,.5 .45,.5/0,1 .6,1
F|.6|0,0 0,1/0,0 .6,0/0,.5 .45,.5
G|.7| .2,.15 .5,0 .65,.15/.2,.15 .2,.85/.2,.85 .5,1 .65,.85/.65,.85 .65,.55 .4,.55
H|.65|0,0 0,1/.65,0 .65,1/0,.5 .65,.5
I|.3|.15,0 .15,1/0,0 .3,0/0,1 .3,1
J|.55|.1,0 .1,1 .35,1 .55,.8
K|.65|0,0 0,1/.65,0 0,.5/.15,.35 .65,1
L|.55|0,0 0,1/0,1 .55,1
M|.8|0,1 0,0 .4,1 .8,0 .8,1
N|.7|0,1 0,0 .7,1 .7,0
O|.7| .2,.15 .5,0 .65,.15 .65,.85 .5,1 .2,.85 .2,.15
P|.65|0,1 0,0 .55,0 .65,.2 .55,.45 0,.45
Q|.7| .2,.15 .5,0 .65,.15 .65,.85 .5,1 .2,.85 .2,.15/.45,.7 .7,1
R|.65|0,1 0,0 .55,0 .65,.2 .55,.45 0,.45/.2,.45 .65,1
S|.65| .6,.15 .35,0 .1,.15 .1,.45 .35,.55 .55,.65 .55,.85 .3,1 .05,.85
T|.65|.32,0 .32,1/0,0 .65,0
U|.7|0,0 0,.85 .2,1 .5,1 .7,.85 .7,0
V|.7|0,0 .35,1 .7,0
W|.9|0,0 .2,1 .45,0 .7,1 .9,0
X|.65|0,0 .65,1/.65,0 0,1
Y|.65|0,0 .32,.5 .65,0/.32,.5 .32,1
Z|.65|0,0 .65,0 0,1 .65,1
0|.65| .2,.15 .45,0 .6,.15 .6,.85 .4,1 .15,.85 .15,.15 .2,.15/.15,.85 .6,.15
1|.45|.1,.2 .3,0 .3,1/0,1 .6,1
2|.6|.05,.2 .3,0 .55,.2 .55,.45 0,1 .6,1
3|.6|.05,.15 .3,0 .55,.2 .55,.4 .3,.55 .55,.65 .55,.85 .3,1 .05,.85
4|.6|.4,0 0,.7 .6,.7/.45,.2 .45,1
5|.6|.55,0 .1,0 .1,.4 .4,.4 .6,.6 .6,.8 .35,1 .08,.85
6|.6| .5,.1 .25,0 .08,.25 .08,.8 .3,1 .5,.8/.08,.55 .5,.55
7|.6|0,0 .6,0 .3,1
8|.6| .2,.15 .4,0 .58,.15 .58,.4 .35,.5 .2,.6 .05,.75 .2,1 .4,1 .58,.75 .58,.6 .35,.5 .2,.4 .2,.15
9|.6| .1,.9 .35,1 .55,.75 .55,.2 .35,0 .12,.2/.55,.45 .1,.45
 |.4|
.|.3| .1,.95 .2,.95/.05,.9 .25,.9
,|.3|.15,.85 .1,1.15
-|.5|.05,.55 .45,.55
/|.5|.5,0 0,1
\|.5|0,0 .5,1
(|.4|.35,0 .1,.5 .35,1
)|.4|.1,0 .35,.5 .1,1
:|.3|.15,.35 .15,.45/.15,.75 .15,.85
;|.3|.15,.3 .15,.4/.2,.7 .1,1
'|.25|.1,0 .1,.3
"|.4|.1,0 .1,.25/.3,0 .3,.25
!|.3|.15,0 .15,.7/.15,.9 .15,1
?|.55|.05,.2 .3,0 .5,.2 .5,.4 .3,.6 .3,.72/.3,.92 .3,1
+|.5|.25,.3 .25,.8/0,.55 .5,.55
=|.5|.05,.45 .45,.45/.05,.65 .45,.65
%|.8|.05,.95 .15,.95/.65,.05 .75,.05/.75,.9 .05,.1
_|.6|0,1 .6,1
&|.7|.6,.1 .35,0 .1,.3 .1,.5 .5,.5 .5,.75 .25,1 .05,.85 .6,.15 .6,.6
<|.5|.45,0 .05,.5 .45,1
>|.5|.05,0 .45,.5 .05,1
#|.6|.15,.2 .15,1/.4,.05 .4,.95/.02,.42 .58,.42/.02,.7 .58,.7
$|.6|.3,.0 .3,1/.5,.2 .3,.1 .1,.25 .1,.5 .3,.6 .5,.75 .5,.95 .3,1.05 .1,.9
"@|.7|.2,.0 .2,.9/.5,.0 .5,.9/.05,.3 .65,.3/.05,.6 .65,.6
[A|.45|.35,0 .15,0 .15,1 .35,1
]|.45|.1,0 .3,0 .3,1 .1,1
*x|.5|.25,.35 .25,.75/.05,.45 .45,.65/.45,.45 .05,.65
~|.6|.05,.5 .2,.35 .4,.65 .55,.5
"#;

pub struct Glyph {
    pub strokes: Vec<Vec<(f32, f32)>>,
    pub advance: f32,
}

fn table() -> Vec<(char, Glyph)> {
    let mut out = Vec::new();
    for line in GLYPHS.lines() {
        let mut parts = line.split('|');
        let key = match parts.next() {
            Some(k) => k,
            None => continue,
        };
        let adv: f32 = parts.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.6);
        let body = parts.next().unwrap_or("");
        let mut strokes = Vec::new();
        for stroke in body.split('/') {
            let mut pts = Vec::new();
            for pt in stroke.split_whitespace() {
                let mut xy = pt.split(',');
                let x: f32 = match xy.next().and_then(|v| v.parse().ok()) {
                    Some(v) => v,
                    None => continue,
                };
                let y: f32 = match xy.next().and_then(|v| v.parse().ok()) {
                    Some(v) => v,
                    None => continue,
                };
                pts.push((x, y));
            }
            if pts.len() >= 2 {
                strokes.push(pts);
            }
        }
        let ch = if key == " " {
            ' '
        } else {
            key.chars().next().unwrap_or(' ')
        };
        out.push((ch, Glyph { strokes, advance: adv }));
    }
    out
}

fn lookup(ch: char) -> Option<Glyph> {
    let up = ch.to_uppercase().next().unwrap_or(ch);
    table().into_iter().find(|(c, _)| *c == up).map(|(_, g)| g)
}

pub fn text_width(text: &str, size_mm: f64) -> f64 {
    // width of the widest line (handles multiline)
    let mut max_w = 0.0f64;
    for line in text.split('\n') {
        let mut w = 0.0f32;
        for ch in line.chars() {
            let g = lookup(ch).unwrap_or(Glyph {
                strokes: vec![],
                advance: 0.6,
            });
            w += (g.advance + 0.18) * size_mm as f32;
        }
        let line_w = (w - 0.18 * size_mm as f32).max(0.0) as f64;
        if line_w > max_w {
            max_w = line_w;
        }
    }
    max_w
}

/// Cut paths for a line of text, in millimetres. y is the top of the text (Y up).
/// `align`: 0=left, 1=centre, 2=right. For multiline, each line is aligned
/// independently relative to the widest line.
pub fn text_paths(text: &str, x: f64, y: f64, size_mm: f64, align: u8) -> Vec<Path> {
    let mut paths = text_paths_px(text, x, -y, size_mm, align);
    for p in &mut paths {
        for pt in &mut p.pts {
            pt.1 = -pt.1;
        }
    }
    paths
}

/// Same glyphs in a y-down space (pixels): y is the top of the text.
/// Handles newlines: each line starts below the previous one.
/// `align`: 0=left, 1=centre, 2=right — each line aligned independently.
pub fn text_paths_px(text: &str, x: f64, top: f64, size: f64, align: u8) -> Vec<Path> {
    let line_h = size * 1.4;
    let lines: Vec<&str> = text.split('\n').collect();

    // compute each line's width for alignment
    let line_widths: Vec<f64> = lines.iter().map(|l| line_width(l, size)).collect();
    let max_w = line_widths.iter().cloned().fold(0.0f64, f64::max);

    let mut paths = Vec::new();
    let mut pen_y = top;
    for (li, line) in lines.iter().enumerate() {
        // per-line X offset for alignment
        let offset = match align {
            1 => (max_w - line_widths[li]) / 2.0,  // centre
            2 => max_w - line_widths[li],           // right
            _ => 0.0,                               // left
        };
        let mut pen_x = x + offset;
        for ch in line.chars() {
            let g = match lookup(ch) {
                Some(g) => g,
                None => {
                    pen_x += 0.78 * size;
                    continue;
                }
            };
            for stroke in &g.strokes {
                let pts: Vec<(f64, f64)> = stroke
                    .iter()
                    .map(|&(sx, sy)| (pen_x + sx as f64 * size, pen_y + sy as f64 * size))
                    .collect();
                paths.push(Path { pts, closed: false });
            }
            pen_x += (g.advance + 0.18) as f64 * size;
        }
        pen_y += line_h;
    }
    paths
}

/// Width of a single line of text in mm at the given size.
fn line_width(line: &str, size: f64) -> f64 {
    let mut w = 0.0f64;
    for ch in line.chars() {
        match lookup(ch) {
            Some(g) => w += (g.advance + 0.18) as f64 * size,
            None => w += 0.78 * size,
        }
    }
    // remove trailing spacing (matches text_width's - 0.18 * size)
    (w - 0.18 * size).max(0.0)
}
