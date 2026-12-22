//! The plotter driver: command templates (exactly the shape the original used in its driver
//! files), command building, serial output and file output.
//! Templates and defaults come from MECHANICS.md §3–§5.

use crate::model::{blade_offset, innermost_first, nest, overcut, Doc, Group, Path};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Driver {
    pub name: String,
    pub lang: String,
    pub baud: usize,
    pub flow: bool,
    /// machine units per millimetre (the original: 40)
    pub units: f64,
    pub start: String,
    pub move_to: String,
    pub draw: String,
    pub speed: String,
    pub force: String,
    pub finish: String,
    pub reset: String,
    pub term: String,
    pub test_area: String,
    pub width_test: String,
    pub chunk: usize,
    pub chunk_delay_ms: u64,
}

fn dmpl(name: &str, baud: usize) -> Driver {
    Driver {
        name: name.to_string(),
        lang: "DMPL".to_string(),
        baud,
        flow: true,
        units: 40.0,
        start: ";:H A L0 ECN U SP1;".to_string(),
        move_to: "U U%.0f,%.0f/_".to_string(),
        draw: "D%.0f,%.0f/_".to_string(),
        speed: "V%.0f;".to_string(),
        force: "@ @ ".to_string(),
        finish: String::new(),
        reset: "!PG;".to_string(),
        term: ";".to_string(),
        test_area: ";:H A L0 ECN U SP1;/_U/_U(MAXFREE)/_D(MAXFREE1)/_U/_U0,0/_U/_U(MAXFIXED)/_D(MAXFIXED1)/_U/_U0,0/_@/_@/_"
            .to_string(),
        width_test: ";:H A L0 ECN U SP1;/_U/_U0,0/_U/_U(MAXFIXED)/_D(MAXFIXED1)/_U/_U0,0/_@/_@/_"
            .to_string(),
        chunk: 256,
        chunk_delay_ms: 0,
    }
}

fn hpgl(name: &str, baud: usize) -> Driver {
    Driver {
        name: name.to_string(),
        lang: "HPGL".to_string(),
        baud,
        flow: true,
        units: 40.0,
        start: "IN;".to_string(),
        move_to: "PU%.0f,%.0f;".to_string(),
        draw: "PD%.0f,%.0f;".to_string(),
        speed: "VS%.0f;".to_string(),
        force: "FS%.0f;".to_string(),
        finish: "PG;".to_string(),
        reset: "!PG;".to_string(),
        term: String::new(),
        test_area: "IN;PU(MAXFREE);PD(MAXFREE1);PU0,0;PU(MAXFIXED);PD(MAXFIXED1);PU0,0;".to_string(),
        width_test: "IN;PU(MAXFIXED);PD(MAXFIXED1);PU0,0;".to_string(),
        chunk: 31, // JK_COM_BUFFER_MAX = 31 in the original's HPGL driver
        chunk_delay_ms: 0,
    }
}

fn hpgl_usb(name: &str) -> Driver {
    let mut d = hpgl(name, 9600);
    d.baud = 38400; // USB printer devices don't use baud, but keep a valid default
    d.flow = false;
    d.chunk = 1024;
    // the exact shape of the command string that is known to drive these boards:
    // IN;  PU0,0; PD1000,0; PD1000,1000; ... PU0,0;
    d.move_to = "PU%.0f,%.0f;".to_string();
    d.draw = "PD%.0f,%.0f;".to_string();
    d.finish = "PU0,0;".to_string();
    d
}

pub fn presets() -> Vec<Driver> {
    vec![
        hpgl_usb("KI-720A (USB, STM3210 boards)"),
        dmpl("KI-720A", 38400),
        dmpl("KI-375A / KI-870A / KI-1350A / B-series", 38400),
        hpgl("KI-720", 9600),
        hpgl("Generic HPGL", 38400),
    ]
}

/// Replace `%.0f` slots in order, then the terminator tokens.
/// In the original's driver files `/` separates template fragments and `_` is the terminator.
fn fill(tpl: &str, values: &[f64], term: &str) -> String {
    let mut out = String::with_capacity(tpl.len() + 16);
    let mut vi = 0usize;
    let bytes: Vec<char> = tpl.chars().collect();
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 3 < bytes.len()
            && bytes[i] == '%'
            && bytes[i + 1] == '.'
            && bytes[i + 2] == '0'
            && bytes[i + 3] == 'f'
        {
            let v = values.get(vi).copied().unwrap_or(0.0);
            out.push_str(&format!("{:.0}", v));
            vi += 1;
            i += 4;
            continue;
        }
        if bytes[i] == '/' {
            i += 1;
            continue;
        }
        if bytes[i] == '_' {
            out.push_str(term);
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

pub struct JobStats {
    pub commands: usize,
    pub cut_mm: f64,
    pub bytes: usize,
    pub lift_count: usize,
}

pub struct Job {
    pub text: String,
    /// cut paths in millimetres after all compensation, in cut order (for the preview)
    pub paths: Vec<Path>,
    pub stats: JobStats,
}

pub struct CutSettings {
    pub inner_first: bool,
    pub nest: bool,
    pub margin: f64,
    pub use_offset: bool,
    pub use_overcut: bool,
    /// flip what is cut, about the middle of the sheet: 0 = nothing, 1 = left-right,
    /// 2 = up-down, 3 = both. Needed when vinyl is cut face-down, or mirrored onto
    /// transfer tape. The original has this too: its own option text reads "Mirror x"
    /// and "Mirror y", and there is a control named stcMirror next to stSeparateByColor
    /// (UTF-8 and UTF-16 strings in the program) - MECHANICS.md §11. Which of its sheet
    /// axes each flip is about was not recovered, so the flip here is done in design
    /// space, about the middle of the sheet, which is unambiguous.
    pub mirror: usize,
    /// registration / crop marks: 10 mm arms placed 5 mm outside the design, cut thin
    /// (MECHANICS.md §10, from the original's CropMarks.ini)
    pub crop_marks: bool,
    pub crop_arm: f64,
    pub crop_out: f64,
    pub crop_force: f64,
}

/// Flip a point about the middle of the sheet, as `mirror` asks for.
fn mirror_pt(x: f64, y: f64, doc_media_w: f64, doc_media_h: f64, mirror: usize) -> (f64, f64) {
    let x = if mirror & 1 != 0 { doc_media_w - x } else { x };
    let y = if mirror & 2 != 0 { doc_media_h - y } else { y };
    (x, y)
}

/// Turn the document into the exact command text for this driver.
pub fn build_job(doc: &Doc, dr: &Driver, cs: &CutSettings) -> Job {
    let mut out = String::new();
    out.push_str(&fill(&dr.start, &[], &dr.term));

    let mut all_paths: Vec<Path> = Vec::new();
    let mut group_of: Vec<usize> = Vec::new();
    let mut owner_of: Vec<usize> = Vec::new();
    for (item_index, it) in doc.items.iter().enumerate() {
        let g = match doc.groups.get(it.group) {
            Some(g) => g,
            None => continue,
        };
        if !g.enabled || g.mode == 2 {
            continue; // print-only colour is not cut
        }
        for p in doc.paths_of(it) {
            let mut p = p;
            if p.closed {
                if cs.use_offset {
                    p = blade_offset(&p, g.offset);
                }
                if cs.use_overcut {
                    p = overcut(&p, g.overcut);
                }
            }
            all_paths.push(p);
            group_of.push(it.group);
            owner_of.push(item_index);
        }
    }

    // mirroring happens here, once, after the blade offset and overcut have been worked
    // out in the design's own orientation: the cutter then gets the flipped copy of a
    // cut that was already compensated correctly
    if cs.mirror != 0 {
        for p in &mut all_paths {
            for q in &mut p.pts {
                *q = mirror_pt(q.0, q.1, doc.media_w, doc.media_h, cs.mirror);
            }
        }
    }

    // group by colour, then innermost first inside each group
    let mut order: Vec<usize> = (0..all_paths.len()).collect();
    if cs.inner_first {
        let mut by_group: Vec<Vec<usize>> = vec![Vec::new(); doc.groups.len()];
        let ngroups = doc.groups.len();
        for &i in &order {
            by_group[group_of[i].min(ngroups - 1)].push(i);
        }
        let mut rebuilt = Vec::with_capacity(order.len());
        for idx in &by_group {
            let sub: Vec<Path> = idx.iter().map(|&i| all_paths[i].clone()).collect();
            let sorted = innermost_first(&sub);
            for k in sorted {
                rebuilt.push(idx[k]);
            }
        }
        order = rebuilt;
    }

    // optional shelf packing of the colour groups
    let shift: Vec<(f64, f64)> = if cs.nest && doc.groups.len() > 1 {
        let boxes: Vec<(f64, f64, f64, f64)> = doc
            .items
            .iter()
            .map(|it| doc.item_bounding(it))
            .collect();
        nest(&boxes, doc.media_w, cs.margin)
    } else {
        vec![(0.0, 0.0); doc.items.len()]
    };
    let mut commands = 0usize;
    let mut cut_mm = 0.0;
    let mut lifts = 0usize;
    let mut last_group = usize::MAX;

    for &pi in &order {
        let gidx = group_of[pi].min(doc.groups.len() - 1);
        if gidx != last_group {
            let g = &doc.groups[gidx];
            out.push_str(&fill(&dr.speed, &[g.speed], &dr.term));
            if dr.force.contains("%.0f") {
                out.push_str(&fill(&dr.force, &[g.force], &dr.term));
            } else if !dr.force.trim().is_empty() {
                out.push_str(&dr.force);
            }
            last_group = gidx;
            commands += 2;
        }
        let p = &all_paths[pi];
        let sh = shift.get(owner_of[pi]).copied().unwrap_or((0.0, 0.0));
        let mut first = true;
        for &(x, y) in &p.pts {
            let ux = (x + sh.0) * dr.units;
            let uy = (y + sh.1) * dr.units;
            if first {
                out.push_str(&fill(&dr.move_to, &[ux, uy], &dr.term));
                lifts += 1;
                commands += 1;
                first = false;
            } else {
                out.push_str(&fill(&dr.draw, &[ux, uy], &dr.term));
                commands += 1;
            }
        }
    }
    let crop_paths = crop_marks(doc, &order, &all_paths, cs);
    if !crop_paths.is_empty() {
        // the original puts its registration marks on the sheet with a thin, light cut
        let speed = doc.groups.first().map(|g| g.speed).unwrap_or(18.0);
        out.push_str(&fill(&dr.speed, &[speed], &dr.term));
        commands += 1;
        out.push_str(&fill(&dr.force, &[cs.crop_force], &dr.term));
        commands += 1;
        for p in &crop_paths {
            let mut first = true;
            for &(x, y) in &p.pts {
                let ux = x * dr.units;
                let uy = y * dr.units;
                if first {
                    out.push_str(&fill(&dr.move_to, &[ux, uy], &dr.term));
                    lifts += 1;
                    commands += 1;
                    first = false;
                } else {
                    out.push_str(&fill(&dr.draw, &[ux, uy], &dr.term));
                    commands += 1;
                }
            }
            for w in p.pts.windows(2) {
                cut_mm += ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
            }
        }
    }

    for p in &all_paths {
        for w in p.pts.windows(2) {
            cut_mm += ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
        }
    }
    if !dr.finish.trim().is_empty() {
        out.push_str(&fill(&dr.finish, &[], &dr.term));
    }
    let mut job_paths = all_paths.clone();
    job_paths.extend(crop_paths.iter().cloned());
    let bytes = out.len();
    Job {
        text: out,
        paths: job_paths,
        stats: JobStats {
            commands,
            cut_mm,
            bytes,
            lift_count: lifts,
        },
    }
}

/// Registration / crop marks, following the original's "Crop Marks" entry in CropMarks.ini
/// (MECHANICS.md §10): at each corner of the design a horizontal arm and a vertical arm,
/// each `arm` mm long, starting `out` mm outside the design, cut with a light force.
fn crop_marks(doc: &Doc, order: &[usize], paths: &[Path], cs: &CutSettings) -> Vec<Path> {
    if !cs.crop_marks || paths.is_empty() {
        return Vec::new();
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &pi in order {
        let p = match paths.get(pi) {
            Some(p) => p,
            None => continue,
        };
        for &(x, y) in &p.pts {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if !x0.is_finite() {
        return Vec::new();
    }
    // keep the marks on the sheet when the design fills it
    let arm = cs.crop_arm.max(0.5);
    let out = cs.crop_out.max(0.0);
    let lim = (doc.media_w - 0.5, doc.media_h - 0.5);
    let mut v = Vec::with_capacity(8);
    // (corner x, corner y, x direction of the horizontal arm, y direction of the vertical arm)
    for (cx, cy, dx, dy) in [
        (x0, y0, -1.0, 1.0),
        (x1, y0, 1.0, 1.0),
        (x0, y1, -1.0, -1.0),
        (x1, y1, 1.0, -1.0),
    ] {
        let hx0 = cx + dx * out;
        let hx1 = cx + dx * (out + arm);
        let vx0 = cy + dy * out;
        let vx1 = cy + dy * (out + arm);
        if hx0.min(hx1) < 0.0 || hx0.max(hx1) > lim.0 || vx0.min(vx1) < 0.0 || vx0.max(vx1) > lim.1 {
            continue;
        }
        v.push(Path {
            pts: vec![(hx0, cy), (hx1, cy)],
            closed: false,
        });
        v.push(Path {
            pts: vec![(cx, vx0), (cx, vx1)],
            closed: false,
        });
    }
    v
}

/// Test cut / width test macros with the substitutions the original used:
/// MAXFIXED / FREELENGTH etc. as coordinates in machine units (MECHANICS.md §5).
pub fn macro_text(tpl: &str, dr: &Driver, doc: &Doc) -> String {
    let w = doc.media_w * dr.units;
    let l = doc.media_h * dr.units;
    let mut s = tpl.replace("(MAXFIXED)", &format!("{:.0},{:.0}", w - 400.0, 400.0));
    s = s.replace("(MAXFIXED1)", &format!("{:.0},{:.0}", w - 400.0, l - 400.0));
    s = s.replace("(MAXFREE)", &format!("{:.0},{:.0}", 400.0, l - 400.0));
    s = s.replace("(MAXFREE1)", &format!("{:.0},{:.0}", 400.0, 400.0));
    s = s.replace("(FREELENGTH)", &format!("{:.0}", l));
    s = s.replace("(FIXEDWIDTH)", &format!("{:.0}", w));
    s = s.replace("(FORCE)", "120").replace("(SPEED)", "18");
    s = s.replace("(UPSPEED)", "30").replace("(TOOL)", "1").replace("(FEED)", "10");
    let filled = fill(&s, &[], &dr.term);
    // the original's macros already carry a terminator before some separators
    let mut clean = String::with_capacity(filled.len());
    for ch in filled.chars() {
        if ch == ';' && clean.ends_with(';') {
            continue;
        }
        clean.push(ch);
    }
    clean
}

// ---------------------------------------------------------------- sending

#[derive(Clone, Debug, Default)]
pub struct SendState {
    pub running: bool,
    pub done_bytes: usize,
    pub total: usize,
    pub error: String,
    pub reply: String,
}

pub struct SerialPort {
    fd: i32,
    /// false for devices that are not a serial port, such as /dev/usb/lp0, which is how the
    /// STM3210 boards (VeVor, Redsail, Refine, most Chinese plotters) show up: they take the
    /// same command bytes, but have no baud rate or handshaking to set.
    tty: bool,
}

/// Ports this plotter could be on, most likely first.
pub fn device_candidates() -> Vec<&'static str> {
    vec!["/dev/usb/lp0", "/dev/ttyACM0", "/dev/ttyUSB0", "/dev/ttyS0"]
}

/// Every serial port actually present on this computer, found by listing the device
/// directories: USB printer devices (/dev/usb/lp*), USB-to-serial adapters
/// (/dev/ttyUSB*), board ports (/dev/ttyACM*) and built-in serial ports (/dev/ttyS*).
/// Falls back to the static candidate list only when nothing at all is found.
pub fn list_serial_ports() -> Vec<String> {
    #[cfg(target_os = "linux")]
    {
        let mut found = Vec::new();
        let patterns: [(&str, &str); 4] = [
            ("/dev/usb/", "lp"),
            ("/dev/", "ttyUSB"),
            ("/dev/", "ttyACM"),
            ("/dev/", "ttyS"),
        ];
        for (dir, prefix) in patterns {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with(prefix) {
                        let path = e.path().to_string_lossy().to_string();
                        if !found.contains(&path) {
                            found.push(path);
                        }
                    }
                }
            }
        }
        if !found.is_empty() {
            return found;
        }
    }
    #[cfg(target_os = "windows")]
    {
        for i in 0..16 {
            let p = format!("COM{}", i + 1);
            found.push(p);
        }
        // Windows has no cheap way to list only the present ones without opening
        // each port, so the list stays complete and the user picks the right one.
        return found;
    }
    device_candidates().into_iter().map(|s| s.to_string()).collect()
}

/// The first candidate that exists on this computer, or the USB printer as a guess.
pub fn default_port() -> String {
    for p in device_candidates() {
        if std::path::Path::new(p).exists() {
            return p.to_string();
        }
    }
    "/dev/usb/lp0".to_string()
}

/// Which candidates are actually there right now, for a hint in the window.
pub fn found_devices() -> Vec<String> {
    device_candidates()
        .into_iter()
        .filter(|p| std::path::Path::new(p).exists())
        .map(|p| p.to_string())
        .collect()
}

impl SerialPort {
    pub fn open(path: &str, baud: usize, flow: bool) -> Result<SerialPort, String> {
        use std::ffi::CString;
        unsafe {
            let c = match CString::new(path) {
                Ok(c) => c,
                Err(_) => return Err("bad port name".to_string()),
            };
            let fd = libc::open(c.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_NONBLOCK);
            if fd < 0 {
                return Err(format!("cannot open {} ({})", path, std::io::Error::last_os_error()));
            }
            let mut tio: libc::termios = std::mem::zeroed();
            let tty = libc::tcgetattr(fd, &mut tio) == 0;
            if tty {
            libc::cfmakeraw(&mut tio);
            let sp = match baud {
                9600 => libc::B9600,
                19200 => libc::B19200,
                38400 => libc::B38400,
                57600 => libc::B57600,
                115200 => libc::B115200,
                _ => libc::B38400,
            };
            libc::cfsetispeed(&mut tio, sp);
            libc::cfsetospeed(&mut tio, sp);
            tio.c_cflag |= libc::CLOCAL | libc::CREAD;
            tio.c_cflag &= !libc::CSTOPB; // 1 stop bit
            tio.c_cflag &= !libc::PARENB; // no parity
            tio.c_cflag |= libc::CS8; // 8 data bits
            #[allow(unused_assignments)]
            {
                if flow {
                    tio.c_cflag |= libc::CRTSCTS;
                } else {
                    tio.c_cflag &= !libc::CRTSCTS;
                }
            }
            tio.c_cc[libc::VMIN] = 0;
            tio.c_cc[libc::VTIME] = 0;
            if libc::tcsetattr(fd, libc::TCSANOW, &tio) != 0 {
                libc::close(fd);
                return Err("cannot set port settings".to_string());
            }
            libc::tcflush(fd, libc::TCIOFLUSH);
            }
            // clear O_NONBLOCK for clean writes
            let flags = libc::fcntl(fd, libc::F_GETFL);
            libc::fcntl(fd, libc::F_SETFL, flags & !libc::O_NONBLOCK);
            Ok(SerialPort { fd, tty })
        }
    }

    /// true when the opened device is a real serial port (it has baud rate and handshaking)
    pub fn is_tty(&self) -> bool {
        self.tty
    }

    pub fn write_all(&mut self, data: &[u8], chunk: usize, delay_ms: u64) -> Result<usize, String> {
        // a USB printer device takes one transfer at a time and has a hard size limit,
        // so keep the pieces small there even if the driver asked for more
        let chunk = if self.tty { chunk.max(1) } else { chunk.min(1024).max(1) };
        let mut sent = 0usize;
        while sent < data.len() {
            let end = (sent + chunk.max(1)).min(data.len());
            let n = unsafe {
                libc::write(self.fd, data[sent..].as_ptr() as *const libc::c_void, end - sent)
            };
            if n <= 0 {
                return Err(format!(
                    "port stopped responding ({})",
                    std::io::Error::last_os_error()
                ));
            }
            sent += n as usize;
            if delay_ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
            }
        }
        Ok(sent)
    }

    /// Read whatever the cutter sends back (300 ms window).
    pub fn read_reply(&mut self) -> String {
        let mut buf = [0u8; 512];
        let mut got = Vec::new();
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_millis(300) {
            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n > 0 {
                got.extend_from_slice(&buf[..n as usize]);
            } else {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        if got.is_empty() {
            return "(the cutter sent nothing back)".to_string();
        }
        let ascii: String = got
            .iter()
            .map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' })
            .collect();
        let hex: String = got.iter().map(|b| format!("{:02X} ", b)).collect();
        format!("reply: \"{}\"  [{}]", ascii.trim(), hex.trim())
    }
}

impl Drop for SerialPort {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.fd);
        }
    }
}

/// Send with plain names (the same job the Cut button does).
pub fn send(
    port: &str,
    dr: Driver,
    data: Vec<u8>,
    state: &std::sync::Arc<std::sync::Mutex<SendState>>,
) {
    send_in_background(port.to_string(), dr, data, state.clone());
}

/// Send once, here, and report what happened. Used by the no-window send mode.
pub fn send_one(port: &str, dr: &Driver, data: &[u8]) -> Result<usize, String> {
    let mut p = SerialPort::open(port, dr.baud, dr.flow)?;
    p.write_all(data, dr.chunk, dr.chunk_delay_ms)
}

/// Save just the command text, for the export button.
pub fn save_text(path: &str, text: &str) -> Result<usize, String> {
    use std::io::Write;
    let mut f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(text.len())
}

pub fn send_in_background(
    port: String,
    dr: Driver,
    data: Vec<u8>,
    state: std::sync::Arc<std::sync::Mutex<SendState>>,
) {
    std::thread::spawn(move || {
        {
            let mut s = state.lock().unwrap();
            s.running = true;
            s.done_bytes = 0;
            s.total = data.len();
            s.error = String::new();
            s.reply = String::new();
        }
        match SerialPort::open(&port, dr.baud, dr.flow) {
            Ok(mut p) => {
                let res = p.write_all(&data, dr.chunk, dr.chunk_delay_ms);
                let reply = p.read_reply();
                let mut s = state.lock().unwrap();
                s.running = false;
                s.reply = reply;
                match res {
                    Ok(n) => s.done_bytes = n,
                    Err(e) => s.error = e,
                }
            }
            Err(e) => {
                let mut s = state.lock().unwrap();
                s.running = false;
                s.error = e;
            }
        }
    });
}

#[allow(dead_code)]
pub fn save_job(path: &str, job: &Job) -> Result<usize, String> {
    use std::io::Write;
    let mut f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    f.write_all(job.text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(job.text.len())
}

pub fn load_presets(path: &str) -> Vec<Group> {
    let Ok(txt) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in txt.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() >= 6 {
            out.push(Group {
                name: p[0].to_string(),
                mode: p[1].parse().unwrap_or(0),
                force: p[2].parse().unwrap_or(120.0),
                speed: p[3].parse().unwrap_or(18.0),
                offset: p[4].parse().unwrap_or(0.2),
                overcut: p[5].parse().unwrap_or(0.2),
                enabled: p.get(6).map(|v| *v == "1").unwrap_or(true),
            });
        }
    }
    out
}

pub fn save_presets(path: &str, groups: &[Group]) -> Result<usize, String> {
    let mut txt = String::new();
    for g in groups {
        txt.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            g.name,
            g.mode,
            g.force,
            g.speed,
            g.offset,
            g.overcut,
            if g.enabled { 1 } else { 0 }
        ));
    }
    std::fs::write(path, txt).map_err(|e| e.to_string())?;
    Ok(groups.len())
}
