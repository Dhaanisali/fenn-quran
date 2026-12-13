use crate::http::wide;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::VecDeque, mem, ptr};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

pub const SIZES: [&str; 4] = ["body", "title", "big", "huge"];
const FONTS: [(&str, &str, f64); 8] = [
    ("Amiri Quran", "Amiri Quran", 1.30),
    ("Al Qalam", "Al Qalam Quran Majeed 2", 1.25),
    ("Amiri", "Amiri", 1.30),
    ("Majalla", "Sakkal Majalla", 1.35),
    ("Typesetting", "Arabic Typesetting", 1.55),
    ("Noto Naskh", "Noto Naskh Arabic", 1.10),
    ("Lateef", "Lateef", 1.45),
    ("Traditional", "Traditional Arabic", 1.25),
];

struct Dc(HDC);
impl Drop for Dc {
    fn drop(&mut self) {
        unsafe { DeleteDC(self.0) };
    }
}
struct Object(HGDIOBJ);
impl Drop for Object {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.0) };
    }
}
struct Select<'a> {
    dc: &'a Dc,
    old: HGDIOBJ,
}
impl Drop for Select<'_> {
    fn drop(&mut self) {
        unsafe { SelectObject(self.dc.0, self.old) };
    }
}
impl Dc {
    fn new() -> Option<Self> {
        let dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        (!dc.is_null()).then_some(Self(dc))
    }
    fn select(&self, object: &Object) -> Option<Select<'_>> {
        let old = unsafe { SelectObject(self.0, object.0) };
        if old.is_null() || old as isize == -1 {
            None
        } else {
            Some(Select { dc: self, old })
        }
    }
}
fn font(face: &str, size: i32) -> Option<Object> {
    let face = wide(face);
    let object =
        unsafe { CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, 178, 0, 0, 4, 0, face.as_ptr()) };
    (!object.is_null()).then_some(Object(object))
}
fn installed(face: &str) -> Option<bool> {
    let dc = Dc::new()?;
    let font = font(face, 20)?;
    let _select = dc.select(&font)?;
    let mut buffer = [0u16; 64];
    let written = unsafe { GetTextFaceW(dc.0, 64, buffer.as_mut_ptr()) };
    if written <= 0 {
        return None;
    }
    let len = buffer.iter().position(|x| *x == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]).eq_ignore_ascii_case(face))
}

pub struct Arabic {
    pub installed: Vec<(&'static str, &'static str, f64)>,
    cache: VecDeque<(Key, Value)>,
}
#[derive(PartialEq)]
struct Key {
    text: String,
    face: &'static str,
    px: i32,
    color: [u8; 3],
    width: u32,
    center: bool,
}

impl Arabic {
    pub fn new() -> Self {
        Self {
            installed: FONTS
                .into_iter()
                .filter(|(_, face, _)| installed(face) == Some(true))
                .collect(),
            cache: VecDeque::new(),
        }
    }
    pub fn clear(&mut self) {
        self.cache.clear();
    }
    pub fn node(&mut self, text: &str, style: Style<'_>) -> Value {
        let font = if style.face == "system" {
            None
        } else {
            self.installed
                .iter()
                .find(|(_, name, _)| *name == style.face)
                .or_else(|| self.installed.first())
                .copied()
        };
        if let Some((_, face, scale)) = font {
            let px = match style.size {
                "small" => 15,
                "body" => 18,
                "title" => 22,
                "big" => 28,
                _ => 36,
            };
            let key = Key {
                text: text.into(),
                face,
                px: (px as f64 * scale * 2.) as i32,
                color: style.color,
                width: style.width,
                center: style.center,
            };
            if let Some(index) = self.cache.iter().position(|(other, _)| *other == key)
                && let Some(entry) = self.cache.remove(index)
            {
                let value = entry.1.clone();
                self.cache.push_back(entry);
                return value;
            }
            if let Some(image) = draw(&key) {
                self.cache.push_back((key, image.clone()));
                if self.cache.len() > 32 {
                    self.cache.pop_front();
                }
                return image;
            }
        }
        fallback(text, style)
    }
}
#[derive(Clone, Copy)]
pub struct Style<'a> {
    pub face: &'a str,
    pub size: &'a str,
    pub role: &'a str,
    pub color: [u8; 3],
    pub width: u32,
    pub center: bool,
}

pub fn fallback(text: &str, style: Style<'_>) -> Value {
    if style.width == 0 {
        return json!({"type":"text","text":text,"size":style.size,"color":style.role});
    }
    let per_char = match style.size {
        "small" => 5.,
        "body" => 6.2,
        "title" => 7.6,
        "big" => 13.5,
        _ => 20.,
    };
    let mut lines = Vec::new();
    let mut line = Vec::new();
    let mut width = 0.;
    for word in text.split(' ') {
        let n = word
            .chars()
            .filter(|&c| !unicode_normalization::char::is_combining_mark(c))
            .count();
        let length = (n + 1) as f64 * per_char;
        if !line.is_empty() && n != 0 && width + length > 455. {
            lines.push(json!({"type":"text","text":line.join(" "),"size":style.size,"color":style.role,"wrap":false}));
            line.clear();
            width = 0.;
        }
        line.push(word);
        width += length;
    }
    if !line.is_empty() {
        lines.push(json!({"type":"text","text":line.join(" "),"size":style.size,"color":style.role,"wrap":false}));
    }
    json!({"type":"column","align":if style.center {"center"} else {"end"},"gap":2,"children":lines})
}

fn draw(key: &Key) -> Option<Value> {
    if key.text.is_empty() {
        return None;
    }
    let wide = wide(&key.text);
    let dc = Dc::new()?;
    let typeface = font(key.face, key.px)?;
    let _font = dc.select(&typeface)?;
    let natural = key.width == 0;
    let flags = DT_NOPREFIX
        | DT_RTLREADING
        | if natural { DT_SINGLELINE } else { DT_WORDBREAK }
        | if key.center { DT_CENTER } else { DT_RIGHT };
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: if natural {
            8000
        } else {
            (key.width * 2) as i32
        },
        bottom: 0,
    };
    // DrawText measures and renders the same UTF-16 buffer through the selected Arabic font.
    unsafe { DrawTextW(dc.0, wide.as_ptr(), -1, &mut rect, flags | DT_CALCRECT) };
    let w = if natural {
        rect.right - rect.left + key.px / 4
    } else {
        (key.width * 2) as i32
    };
    let pad = key.px / 6;
    let h = rect.bottom - rect.top + 2 * pad;
    if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > 3_000_000 {
        return None;
    }
    let bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = ptr::null_mut();
    let bmp = unsafe { CreateDIBSection(dc.0, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0) };
    if bmp.is_null() {
        return None;
    }
    let object = Object(bmp);
    if bits.is_null() {
        return None;
    }
    let _selected = dc.select(&object)?;
    let raw_len = w as usize * h as usize * 4;
    let mut bounds = RECT {
        left: if natural { key.px / 8 } else { 0 },
        top: pad,
        right: if natural { w - key.px / 8 } else { w },
        bottom: h - pad,
    };
    // DIBSection returns a writable pixel buffer owned by the selected bitmap.
    // Finish queued GDI drawing before reading its green channel as opacity.
    let raw = unsafe {
        ptr::write_bytes(bits.cast::<u8>(), 0, raw_len);
        SetBkMode(dc.0, 1);
        SetTextColor(dc.0, 0x00ff_ffff);
        DrawTextW(dc.0, wide.as_ptr(), -1, &mut bounds, flags);
        GdiFlush();
        std::slice::from_raw_parts(bits.cast::<u8>(), raw_len)
    };
    let pitch = w as usize * 4;
    let ink = |row: &[u8]| row.iter().skip(1).step_by(4).any(|a| *a > 0);
    let top = raw.chunks_exact(pitch).position(ink)?;
    let bottom = raw.chunks_exact(pitch).rposition(ink)? + 1;
    let margin = (key.px / 12).max(2) as usize;
    let top = top.saturating_sub(margin);
    let mut bottom = (bottom + margin).min(h as usize);
    bottom -= (bottom - top) % 2;
    if bottom <= top {
        return None;
    }
    let height = bottom - top;
    let mut rgba = Vec::with_capacity(height * pitch);
    for a in raw[top * pitch..bottom * pitch].iter().skip(1).step_by(4) {
        rgba.extend_from_slice(&[key.color[0], key.color[1], key.color[2], *a]);
    }
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, w as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
    }
    Some(
        json!({"type":"image","base64":STANDARD.encode(output),"width":(f64::from(w)/2.).round_ties_even(),"height":height/2}),
    )
}
