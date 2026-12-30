use crate::input::wide;
use std::{cell::Cell, mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::Registry::*,
    UI::Controls::MARGINS,
};
pub type Looks = [u8; 5]; // material, color mode, accent, density, number of suggestions minus one
pub const DEFAULT: Looks = [2, 2, 0, 0, 2];
pub const COLORS: [u32; 5] = [0xd67900, 0xe46875, 0x829320, 0x498ad7, 0x9264ce];
#[derive(Copy, Clone, Default)]
pub struct Skin {
    pub opt: Looks,
    pub dark: bool,
    pub base: u32,
    pub rail: u32,
    pub card: u32,
    pub ink: u32,
    pub sub: u32,
    pub accent: u32,
    pub on: u32,
    pub win: u32,
    pub fx: bool,
}
thread_local! {static STYLE:Cell<Skin>=Cell::new(Skin::default());}
pub fn skin() -> Skin {
    STYLE.get()
}
pub fn mix(a: u32, b: u32, p: u32) -> u32 {
    let mut v = 0;
    for i in [0, 8, 16] {
        v |= ((((a >> i) & 255) * (100 - p) + ((b >> i) & 255) * p + 50) / 100) << i
    }
    v
}
pub fn contrast(c: u32) -> u32 {
    if lum(c) > 144 {
        0x161310
    } else {
        0xffffff
    }
}
fn lum(c: u32) -> u32 {
    ((c & 255) * 3 + ((c >> 8) & 255) * 6 + ((c >> 16) & 255)) / 10
}
unsafe fn reg(key: &str, name: &str) -> Option<u32> {
    let mut v = 0u32;
    let mut len = 4;
    (RegGetValueW(
        HKEY_CURRENT_USER,
        wide(key).as_ptr(),
        wide(name).as_ptr(),
        RRF_RT_REG_DWORD,
        null_mut(),
        (&mut v as *mut u32).cast(),
        &mut len,
    ) == 0)
        .then_some(v)
}
pub unsafe fn attr(h: HWND, n: u32, v: u32) -> bool {
    DwmSetWindowAttribute(h, n, (&v as *const u32).cast(), 4) >= 0
}
pub unsafe fn backdrop(h: HWND, s: Skin, popup: bool) -> bool {
    attr(h, 20, s.dark as u32);
    attr(h, 33, if popup { 3 } else { 2 });
    attr(h, 34, 0xfffffffe); // DWMWA_COLOR_NONE
    attr(h, 35, if s.fx { 0xffffffff } else { s.rail });
    let kind = if !s.fx {
        1
    } else if s.opt[0] == 1 {
        3
    } else {
        2
    };
    let ok = attr(h, 38, kind);
    let n = if ok && s.fx { -1 } else { 0 };
    let margin = MARGINS {
        cxLeftWidth: n,
        cxRightWidth: n,
        cyTopHeight: n,
        cyBottomHeight: n,
    };
    DwmExtendFrameIntoClientArea(h, &margin) >= 0 && n != 0
}
pub unsafe fn configure(h: HWND, opt: Looks) {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let dark = opt[1] == 2 || opt[1] == 0 && reg(key, "AppsUseLightTheme").unwrap_or(0) == 0;
    let mut c = 0;
    let mut opaque = 0;
    let fallback = if DwmGetColorizationColor(&mut c, &mut opaque) >= 0 {
        ((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255)
    } else {
        COLORS[0]
    };
    let win = reg(r"Software\Microsoft\Windows\DWM", "AccentColor").unwrap_or(fallback) & 0xffffff;
    let mut accent = if opt[2] == 0 {
        win
    } else {
        COLORS[opt[2] as usize]
    };
    if dark && lum(accent) < 161 {
        accent = mix(accent, 0xffffff, 37)
    }
    if !dark && lum(accent) > 108 {
        accent = mix(accent, 0, 100 - 10400 / lum(accent));
    }
    let glass = opt[0] == 1;
    let (base, rail, ink, sub) = if dark {
        (0x222222, 0x131313, 0xf9f9f9, 0xababab)
    } else {
        (0xf9f7f6, 0xf4eee9, 0x211d19, 0x635850)
    };
    let tint = match opt[0] {
        0 => 2,
        1 => 6,
        _ => 0,
    };
    let card = mix(
        if dark { 0x303030 } else { 0xffffff },
        accent,
        if glass { 6 } else { 0 },
    );
    let mut s = Skin {
        opt,
        dark,
        base: mix(base, accent, tint),
        rail: mix(rail, accent, if opt[0] == 2 { 0 } else { tint + 2 }),
        card,
        ink,
        sub,
        accent,
        win,
        on: contrast(accent),
        fx: opt[0] != 2 && reg(key, "EnableTransparency") != Some(0),
    };
    s.fx = backdrop(h, s, false);
    STYLE.set(s);
}
thread_local! {
    static DPI:Cell<i32>=const {Cell::new(96)};
    static LAYER:Cell<(i32,i32,u32)>=const{Cell::new((0,0,255))};
    static BUFFER:Cell<(*mut u32,i32,i32)>=const {Cell::new((null_mut(),0,0))};
}
pub fn dpi() -> i32 {
    DPI.get()
}
pub fn set_dpi(d: i32) -> i32 {
    DPI.replace(d.clamp(72, 768))
}
pub fn px(v: i32) -> i32 {
    (v * dpi() + v.signum() * 48) / 96
}
pub fn units(v: i32) -> i32 {
    (v * 96 + v.signum() * dpi() / 2) / dpi()
}
pub fn physical(r: RECT) -> RECT {
    RECT {
        left: px(r.left),
        top: px(r.top),
        right: px(r.right),
        bottom: px(r.bottom),
    }
}
fn rgb(c: u32) -> u32 {
    ((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255)
}
// Rasterize in the destination DIB. Only the corner pixels need coverage math.
pub unsafe fn smooth(dc: HDC, r: RECT, c: u32, diam: i32) {
    let (buf, w, h) = BUFFER.get();
    if buf.is_null() {
        let b = CreateSolidBrush(c);
        FillRect(dc, &r, b);
        DeleteObject(b);
        return;
    }
    GdiFlush();
    let color = rgb(c);
    let layer = LAYER.get();
    let s = skin();
    let dynamic = c == s.base || c == s.rail || c == s.card;
    let sample = |x, y| {
        if dynamic {
            material(s, color, x, y, h, layer)
        } else {
            color | 0xff000000
        }
    };
    let radius = diam.min(r.right - r.left).min(r.bottom - r.top) as f32 * 0.5;
    let left = r.left.max(0);
    let right = r.right.min(w);
    if right <= left {
        return;
    }
    for y in r.top.max(0)..r.bottom.min(h) {
        let dy = radius - ((y - r.top).min(r.bottom - y - 1) as f32 + 0.5);
        let line = std::slice::from_raw_parts_mut(buf.add((w * y) as usize), w as usize);
        let paint = |line: &mut [u32], a: i32, b: i32| {
            let span = &mut line[a as usize..b as usize];
            if dynamic && s.opt[0] == 1 {
                for (i, p) in span.iter_mut().enumerate() {
                    *p = sample(a + i as i32, y);
                }
            } else {
                span.fill(sample(a, y));
            }
        };
        if dy <= 0.0 {
            paint(line, left, right);
            continue;
        }
        let edge = radius.ceil() as i32;
        let a = (r.left + edge).clamp(left, right);
        let b = (r.right - edge).clamp(a, right);
        paint(line, a, b);
        for x in (left..a).chain(b..right) {
            let dx = (radius - ((x - r.left).min(r.right - x - 1) as f32 + 0.5)).max(0.);
            let coverage = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.);
            let v = &mut line[x as usize];
            if coverage > 0. {
                *v = blend(*v, sample(x, y), (coverage * 256. + 0.5) as u32);
            }
        }
    }
}
// Premultiplied BGRA for Windows composition. Blend coverage in this space
// so partially covered curves and glyphs keep the same translucency as their fill.
fn blend(a: u32, b: u32, t: u32) -> u32 {
    let pair = |x: u32, y: u32| {
        (((x & 0xff00ff) * (256 - t) + (y & 0xff00ff) * t + 0x800080) >> 8) & 0xff00ff
    };
    pair(a, b) | (pair(a >> 8, b >> 8) << 8)
}
fn material(s: Skin, mut c: u32, x: i32, y: i32, h: i32, (ox, oy, alpha): (i32, i32, u32)) -> u32 {
    let in_app = alpha == self::alpha();
    let row = y;
    let x = units(ox + x);
    let y = units(oy + y);
    let base = rgb(s.base);
    let rail = rgb(s.rail);
    let card = rgb(s.card);
    let glass = s.opt[0] == 1;
    let accent = rgb(s.accent);
    let gleam = if s.dark { 0xb2baff } else { 0xffffff };
    let back = c == base || c == rail;
    let face = c == card;
    let mut a = if !s.fx {
        255
    } else if back {
        alpha
    } else if face && glass {
        177
    } else {
        255
    };
    if !s.dark && glass && s.fx {
        a = a.max(if face { 221 } else { 168 })
    }
    if glass && (back || face) {
        let glow = |cx: i32, cy: i32, r: i32| {
            let d = ((x - cx).clamp(-r, r).pow(2) + (y - cy).clamp(-r, r).pow(2)).min(r * r);
            let k = 100 - (100 * d / (r * r)) as u32;
            k * k / 100
        };
        let l = glow(12, 24, 395);
        let b = glow(880, 580, 470);
        let light = if in_app { (l * 49 + b * 38) / 100 } else { 7 };
        let top = if in_app {
            glow(780, 0, 310) * 13 / 100
        } else {
            (h - row) as u32 * 11 / h as u32
        };
        c = mix(c, accent, if face { light / 2 } else { light });
        c = mix(c, gleam, top);
        if in_app {
            // Broad reflected light over the acrylic, continuous across child windows.
            let band = (120 - (x + y / 2 - 395).abs()).max(0) as u32;
            let rim = band * band / 1400;
            c = mix(c, 0xffffff, if face { rim / 2 } else { rim });
            c = mix(c, 0x89dcec, glow(50, 520, 399) * 15 / 100);
        }
        if s.fx {
            a += (light + top).min(255 - a);
        }
    } else if s.opt[0] == 0 && face && s.fx {
        a = 210;
    } else if s.opt[0] == 0 && c == rail && in_app {
        let t = (244 - y).clamp(0, 244) as u32;
        c = mix(c, accent, t * 13 / 244);
    }
    if a == 255 {
        c | 0xff000000
    } else {
        (a << 24) | ((((c & 0xff00ff) * a) >> 8) & 0xff00ff) | ((((c & 0xff00) * a) >> 8) & 0xff00)
    }
}

pub unsafe fn surface(dc: HDC, w: i32, h: i32, alpha: u32, draw: impl FnOnce(HDC)) {
    if w <= 0 || h <= 0 {
        return;
    }
    let mut info: BITMAPINFO = std::mem::zeroed();
    let hdr = &mut info.bmiHeader;
    hdr.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    hdr.biWidth = w;
    hdr.biHeight = -h;
    hdr.biPlanes = 1;
    hdr.biBitCount = 32;
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() {
        draw(dc);
        return;
    }
    let buf = CreateCompatibleDC(dc);
    let old = SelectObject(buf, bitmap);
    let hwnd = WindowFromDC(dc);
    let mut offset = POINT { x: 0, y: 0 };
    if !hwnd.is_null() && alpha == self::alpha() {
        MapWindowPoints(
            hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::GetAncestor(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GA_ROOT,
            ),
            &mut offset,
            1,
        );
    }
    let before = LAYER.replace((offset.x, offset.y, alpha));
    let prev = BUFFER.replace((bits.cast(), w, h));
    draw(buf);
    BUFFER.set(prev);
    LAYER.set(before);
    GdiFlush();
    BitBlt(dc, 0, 0, w, h, buf, 0, 0, SRCCOPY);
    SelectObject(buf, old);
    DeleteObject(bitmap);
    DeleteDC(buf);
}
pub fn alpha() -> u32 {
    if skin().opt[0] == 1 {
        82
    } else {
        120
    }
}

// Use the Windows font rasterizer as a coverage mask. ClearType color fringes
// cannot be composited correctly over varying acrylic or mica backgrounds.
pub unsafe fn lettering(dc: HDC, txt: &str, mut r: RECT, flags: u32) {
    let (buf, w, h) = BUFFER.get();
    let (tw, th) = (r.right - r.left, r.bottom - r.top);
    if tw <= 0 || th <= 0 || txt.is_empty() {
        return;
    }
    let mut info: BITMAPINFO = std::mem::zeroed();
    let hdr = &mut info.bmiHeader;
    hdr.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    hdr.biWidth = tw;
    hdr.biHeight = -th;
    hdr.biPlanes = 1;
    hdr.biBitCount = 32;
    let mut bits = null_mut();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let mask = CreateCompatibleDC(dc);
    if buf.is_null() || bmp.is_null() || mask.is_null() {
        DeleteObject(bmp);
        DeleteDC(mask);
        DrawTextW(dc, wide(txt).as_ptr(), -1, &mut r, flags);
        return;
    }
    let orig = SelectObject(mask, bmp);
    let font = SelectObject(mask, GetCurrentObject(dc, OBJ_FONT as u32));
    SetBkMode(mask, TRANSPARENT as i32);
    SetTextColor(mask, 0xffffff);
    let mut local = RECT {
        left: 0,
        top: 0,
        right: tw,
        bottom: th,
    };
    std::ptr::write_bytes(bits as *mut u32, 0, (tw * th) as usize);
    DrawTextW(mask, wide(txt).as_ptr(), -1, &mut local, flags);
    GdiFlush();
    let fg = rgb(GetTextColor(dc)) | 0xff000000;
    for y in r.top.max(0)..r.bottom.min(h) {
        for x in r.left.max(0)..r.right.min(w) {
            let m = *(bits as *mut u32).add(((y - r.top) * tw + x - r.left) as usize);
            if m == 0 {
                continue;
            }
            let alpha = ((m & 255) + 2 * ((m >> 8) & 255) + ((m >> 16) & 255) + 2) / 4;
            let p = buf.add((y * w + x) as usize);
            *p = blend(*p, fg, alpha + (alpha >> 7));
        }
    }
    SelectObject(mask, font);
    SelectObject(mask, orig);
    DeleteDC(mask);
    DeleteObject(bmp);
}

// Each SVG has a monochrome coverage mask so the app needs no SVG runtime.
pub unsafe fn symbol(mask: &[u8; 72 * 72], bounds: RECT, size: i32, color: u32) {
    let (buf, w, h) = BUFFER.get();
    if buf.is_null() {
        return;
    }
    GdiFlush();
    let n = px(size);
    let left = (px(bounds.left + bounds.right) - n) / 2;
    let top = (px(bounds.top + bounds.bottom) - n) / 2;
    let fg = rgb(color) | 0xff000000;
    for y in top.max(0)..(top + n).min(h) {
        for x in left.max(0)..(left + n).min(w) {
            let mut sum = 0u32;
            for sy in 0..4 {
                let j = ((y - top) * 8 + 2 * sy + 1) * 72 / (8 * n);
                for sx in 0..4 {
                    let i = ((x - left) * 8 + 2 * sx + 1) * 72 / (8 * n);
                    sum += mask[(j * 72 + i) as usize] as u32;
                }
            }
            if sum > 0 {
                let p = buf.add((y * w + x) as usize);
                *p = blend(*p, fg, (sum * 256 + 2040) / 4080);
            }
        }
    }
}
