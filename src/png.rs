//! PNG writer (RGBA8) with a "stored" (uncompressed) deflate stream: no external image crate needed.

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut c = Vec::with_capacity(kind.len() + data.len());
    c.extend_from_slice(kind);
    c.extend_from_slice(data);
    out.extend_from_slice(&crc32(&c).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// rows: height slices of width*4 bytes (RGBA, top row first)
pub fn write_png(path: &str, width: usize, height: usize, rgba: &[u8]) -> Result<usize, String> {
    if rgba.len() != width * height * 4 {
        return Err("bad pixel buffer".to_string());
    }
    // raw scanlines with a leading filter byte 0
    let mut raw = Vec::with_capacity(height * (width * 4 + 1));
    for y in 0..height {
        raw.push(0u8);
        let s = y * width * 4;
        raw.extend_from_slice(&rgba[s..s + width * 4]);
    }
    // zlib stream of stored deflate blocks
    let mut zlib = Vec::with_capacity(raw.len() + 5 * (raw.len() / 65535 + 1) + 6);
    zlib.push(0x78);
    zlib.push(0x01);
    let mut pos = 0usize;
    loop {
        let end = (pos + 65535).min(raw.len());
        let last = end >= raw.len();
        zlib.push(if last { 1 } else { 0 });
        let len = (end - pos) as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..end]);
        pos = end;
        if last {
            break;
        }
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", b"");
    std::fs::write(path, &out).map_err(|e| e.to_string())?;
    Ok(out.len())
}
