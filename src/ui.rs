use crate::skin::*;
use crate::{input::*, typing::*, Engine};
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::*,
    UI::{Controls::*, HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!("../icons/", $name, ".mask"))
    };
}
const WINDOW_EX: u32 = WS_EX_CONTROLPARENT | WS_EX_COMPOSITED;
const CLASS: &str = "Swar.Local.Typing.1";
const TRAY: u32 = WM_APP + 10;
const EXIT: u32 = WM_APP + 11;
const SETTINGS: usize = 6;
const STARTUP: i32 = 25;
const CLOSE_TO_TRAY: i32 = 26;

const WIDTH: i32 = 908;
const HEIGHT: i32 = 610;
const TITLES: [&str; 7] = [
    "Typing",
    "Shortcuts",
    "App rules",
    "Try it out",
    "Appearance",
    "Personalization",
    "Settings",
];
thread_local! {static HOT:Cell<i32>=const{Cell::new(-1)};static STATE:Cell<usize>=const{Cell::new(0)};}
unsafe extern "system" fn hover(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    // Owner-drawn buttons paint their entire bounds, including the background.
    if msg == WM_ERASEBKGND {
        return 1;
    }
    let id = GetDlgCtrlID(h);
    if msg == WM_MOUSEMOVE && HOT.get() != id {
        HOT.set(id);
        let mut t = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: h,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut t);
        InvalidateRect(h, null_mut(), 0);
    } else if msg == 0x02a3 {
        if HOT.get() == id {
            HOT.set(-1)
        }
        InvalidateRect(h, null_mut(), 0);
    }
    DefSubclassProc(h, msg, w, l)
}
thread_local! {
 static APP:RefCell<Option<Ui>>=const{RefCell::new(None)};
 static FONTS:Cell<[HFONT;8]>=const{Cell::new([null_mut();8])};
 static TASKBAR_CREATED:Cell<u32>=const{Cell::new(0)};
 static PAGE:Cell<usize>=const{Cell::new(0)};
}
unsafe fn message(h: HWND, s: &str) {
    MessageBoxW(
        h,
        wide(s).as_ptr(),
        wide("Swar").as_ptr(),
        MB_OK | MB_ICONINFORMATION,
    );
}
unsafe fn text(h: HWND) -> String {
    let mut v = vec![0; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, v.as_mut_ptr(), v.len() as i32);
    String::from_utf16_lossy(&v[..n as usize])
}
unsafe fn set(h: HWND, id: i32, s: &str) {
    SetWindowTextW(GetDlgItem(h, id), wide(s).as_ptr());
}
unsafe fn child(
    h: HWND,
    id: i32,
    cls: &str,
    s: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    b: i32,
    font: usize,
) -> HWND {
    CHILDREN.with(|v| v.borrow_mut().push((id, rect(x, y, w, b), font)));
    let win = CreateWindowExW(
        0,
        wide(cls).as_ptr(),
        wide(s).as_ptr(),
        WS_CHILD | style,
        px(x),
        px(y),
        px(w),
        px(b),
        h,
        id as HMENU,
        GetModuleHandleW(null_mut()),
        null_mut(),
    );
    if cls == "COMBOBOX" {
        SetWindowSubclass(win, Some(combo), 2, 0);
        let mut info: COMBOBOXINFO = zeroed();
        info.cbSize = size_of::<COMBOBOXINFO>() as u32;
        if GetComboBoxInfo(win, &mut info) != 0 && !info.hwndList.is_null() {
            let list = info.hwndList;
            SetWindowLongW(
                list,
                GWL_STYLE,
                GetWindowLongW(list, GWL_STYLE) & !(WS_BORDER as i32),
            );
            SetWindowLongW(
                list,
                GWL_EXSTYLE,
                GetWindowLongW(list, GWL_EXSTYLE)
                    & !((WS_EX_CLIENTEDGE | WS_EX_STATICEDGE | WS_EX_WINDOWEDGE) as i32),
            );
            attr(list, 34, 0xfffffffe);
            SetWindowPos(
                list,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
    }
    if cls == "EDIT" {
        SetWindowSubclass(win, Some(edit_proc), 3, 0);
        SendMessageW(win, EM_SETMARGINS, 3, px(10) as isize * 65537);
    }
    if cls == "BUTTON" {
        SetWindowSubclass(win, Some(hover), 1, 0);
    }
    SendMessageW(win, WM_SETFONT, FONTS.get()[font] as usize, 0);
    win
}
unsafe fn btn(h: HWND, id: i32, s: &str, x: i32, y: i32, w: i32, b: i32) {
    child(
        h,
        id,
        "BUTTON",
        s,
        WS_TABSTOP | BS_OWNERDRAW as u32,
        x,
        y,
        w,
        b,
        1,
    );
}
unsafe fn tag(h: HWND, id: i32, s: &str, x: i32, y: i32, w: i32, b: i32, font: usize) {
    child(h, id, "STATIC", s, 13, x, y, w, b, font);
}
unsafe fn fill(dc: HDC, r: RECT, c: u32) {
    smooth(dc, physical(r), c, 0);
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
unsafe fn rounded(dc: HDC, r: RECT, c: u32, radius: i32) {
    smooth(dc, physical(r), c, px(radius));
}
unsafe fn label(dc: HDC, s: &str, mut r: RECT, font: usize, c: u32, center: bool) {
    r = physical(r);
    let old = SelectObject(dc, FONTS.get()[font]);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, c);
    lettering(
        dc,
        s,
        r,
        DT_NOPREFIX
            | DT_VCENTER
            | DT_SINGLELINE
            | DT_END_ELLIPSIS
            | if center { DT_CENTER } else { 0 },
    );
    SelectObject(dc, old);
}
unsafe fn edit_color(h: HWND) -> u32 {
    let s = skin();
    if GetFocus() == h {
        mix(s.card, s.accent, 12)
    } else {
        mix(s.card, s.ink, 2)
    }
}
// A native EDIT writes RGB only. Supply opaque alpha over DWM materials.
unsafe extern "system" fn edit_proc(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if matches!(msg, WM_PAINT | WM_PRINTCLIENT | WM_PRINT) {
        let mut ps = zeroed();
        let mut r = zeroed();
        GetClientRect(h, &mut r);
        let dc = if msg == WM_PAINT {
            BeginPaint(h, &mut ps)
        } else {
            w as HDC
        };
        let mut mem = null_mut();
        let buffer = BeginBufferedPaint(dc, &r, BPBF_TOPDOWNDIB, null_mut(), &mut mem);
        let paint = if buffer != 0 { mem } else { dc };
        DefSubclassProc(h, WM_PRINTCLIENT, paint as usize, PRF_CLIENT as isize);
        if buffer != 0 {
            BufferedPaintSetAlpha(buffer, &r, 255);
            EndBufferedPaint(buffer, 1);
        }
        if msg == WM_PAINT {
            EndPaint(h, &ps);
        }
        return 0;
    }
    let result = DefSubclassProc(h, msg, w, l);
    if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS) {
        InvalidateRect(GetParent(h), null_mut(), 0);
        InvalidateRect(h, null_mut(), 0);
    }
    result
}
unsafe extern "system" fn combo(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if msg == WM_PAINT || msg == WM_PRINTCLIENT || msg == WM_PRINT {
        let mut ps = zeroed();
        let mut r = zeroed();
        GetClientRect(h, &mut r);
        let dc = if msg == WM_PAINT {
            BeginPaint(h, &mut ps)
        } else {
            w as HDC
        };
        let s = skin();
        surface(dc, r.right, r.bottom, alpha(), |dc| {
            let r = rect(0, 0, units(r.right), units(r.bottom));
            fill(dc, r, s.base);
            rounded(
                dc,
                r,
                if GetFocus() == h {
                    mix(s.card, s.accent, 18)
                } else {
                    s.card
                },
                12,
            );
            label(
                dc,
                &text(h),
                rect(11, 0, r.right - 38, r.bottom),
                0,
                s.ink,
                false,
            );
            symbol(
                icon!("down"),
                rect(r.right - 33, 0, 27, r.bottom),
                16,
                s.sub,
            );
        });
        if msg == WM_PAINT {
            EndPaint(h, &ps);
        }
        return 0;
    }
    let ret = DefSubclassProc(h, msg, w, l);
    if matches!(
        msg,
        WM_SETFOCUS | WM_KILLFOCUS | WM_KEYDOWN | WM_LBUTTONUP | CB_SETCURSEL | WM_MOUSEWHEEL
    ) {
        InvalidateRect(h, null_mut(), 0);
    }
    ret
}
const LEFT: i32 = 254;
const BODY: i32 = 620;
const NAV: [i32; 2] = [13, 23];
const SECTIONS: [(i32, &str); 5] = [
    (10, "Autocorrect, suggestions and emoji"),
    (21, "Local learning and correction exceptions"),
    (14, "Window material, colors and suggestion size"),
    (12, "Excluded apps and input methods"),
    (11, "Keyboard shortcuts for Swar"),
];
thread_local! {
 static PROFILE:Cell<(usize,usize,bool)>=const{Cell::new((0,0,false))};
 static SLIDE:Cell<Option<(i32,std::time::Instant)>>=const{Cell::new(None)};
}
fn nav_page(id: i32) -> usize {
    match id {
        21 => 5,
        23 | 24 => SETTINGS,
        _ => (id - 10) as usize,
    }
}
fn section(page: usize) -> bool {
    page != 3 && page != SETTINGS
}
fn option(id: i32) -> (usize, u8) {
    let (group, first) = match id {
        90..=92 => (0, 90),
        93..=95 => (1, 93),
        96..=100 => (2, 96),
        101..=103 => (3, 101),
        _ => (4, 104),
    };
    (group, (id - first) as u8)
}
unsafe fn row(dc: HDC, r: RECT, c: u32, first: bool, last: bool) {
    rounded(dc, r, c, 22);
    if !first {
        fill(dc, rect(0, 0, r.right, 12), c)
    }
    if !last {
        fill(dc, rect(0, r.bottom - 12, r.right, 12), c)
    }
}
unsafe fn preference(dc: HDC, id: i32, name: &str, r: RECT, on: bool, hover: u32, disabled: bool) {
    let s = skin();
    let sub = match id {
        STARTUP if disabled => {
            "Windows couldn’t read the startup entry. Check your account permissions."
        }
        STARTUP => "Start typing assistance in the system tray when you sign in.",
        CLOSE_TO_TRAY => "Keep Swar running in the system tray when you close the window.",
        30 => "Fix typos when you type a comma, period or other punctuation.",
        31 => "Fix the last word before you send a message or switch fields.",
        32 => "Add missing apostrophes in words like don’t and you’re.",
        33 => "Keep words you restore in ignored.txt as plain text.",
        34 => "Show word completions and predictions near the cursor.",
        35 => "Offer emoji that match words like happy or chai.",
        36 => "Press Esc to dismiss the bar and use Tab as usual.",
        _ => "Favor words and pairs you repeat or choose. Undo lowers their rank.",
    };
    row(
        dc,
        r,
        mix(s.card, s.ink, hover),
        matches!(id, 30 | 34 | 37 | 33 | STARTUP),
        matches!(id, 32 | 36 | 37 | 33 | CLOSE_TO_TRAY),
    );
    let ink = if disabled { s.sub } else { s.ink };
    let y = (r.bottom - 40) / 2;
    label(dc, name, rect(20, y, r.right - 100, 20), 5, ink, false);
    label(dc, sub, rect(20, y + 22, r.right - 92, 19), 3, s.sub, false);
    let x = r.right - 60;
    let y = (r.bottom - 22) / 2;
    let mut amount = if on { 1.0 } else { 0.0 };
    if let Some((which, start)) = SLIDE.get() {
        if which == id {
            let left = (1. - start.elapsed().as_secs_f32() / 0.155)
                .clamp(0., 1.)
                .powi(3);
            amount = if on { 1. - left } else { left };
        }
    }
    let track = mix(s.card, s.ink, if disabled { 12 } else { 28 });
    let color = mix(track, s.accent, (100. * amount) as u32);
    rounded(
        dc,
        rect(x, y, 42, 22),
        if disabled { track } else { color },
        22,
    );
    let off = if s.dark { 0xeeeeee } else { 0xffffff };
    let knob = mix(off, s.on, (amount * 100.) as u32);
    let inset = if hover > 0 && !disabled { 3 } else { 4 };
    rounded(
        dc,
        rect(
            x + inset + (20. * amount).round() as i32,
            y + inset,
            22 - inset * 2,
            22 - inset * 2,
        ),
        if disabled { s.sub } else { knob },
        22,
    );
}
unsafe fn swatch(dc: HDC, k: u8, w: i32, selected: bool, hot: bool) {
    let s = skin();
    let tint = match k {
        0 => 0xd68460,
        1 => 0xb177db,
        _ => 0x5e584b,
    };
    let matte = if s.dark { 0x2d2826 } else { 0xfaf6f3 };
    let panel = mix(
        matte,
        tint,
        match k {
            0 => 16,
            1 => 39,
            _ => 1,
        },
    );
    let outer = mix(tint, s.base, if hot { 12 } else { 28 });
    rounded(dc, rect(0, 0, w, 86), outer, 22);
    if k != 2 {
        rounded(
            dc,
            rect(9, 6, 82, 62),
            mix(outer, 0xf1c096, if k == 0 { 44 } else { 23 }),
            62,
        );
        rounded(dc, rect(w - 88, 17, 78, 62), mix(outer, 0x7368eb, 56), 62);
    }
    rounded(dc, rect(22, 13, w - 44, 63), panel, 12);
    let paper = mix(panel, s.ink, if s.dark { 9 } else { 6 });
    rounded(dc, rect(63, 24, w - 92, 46), paper, 8);
    rounded(dc, rect(29, 29, 27, 7), s.accent, 5);
    for i in 0..3 {
        rounded(
            dc,
            rect(30, 42 + 9 * i, 22 - i * 3, 3),
            mix(panel, s.ink, 38),
            3,
        );
        rounded(
            dc,
            rect(70, 33 + i * 12, w - 111 - i * 10, 5),
            mix(paper, s.ink, if i == 0 { 58 } else { 24 }),
            4,
        );
    }
    if selected {
        rounded(dc, rect(w - 30, 55, 24, 24), s.accent, 24);
        symbol(icon!("check"), rect(w - 30, 55, 24, 24), 16, s.on);
    }
}
unsafe fn button(d: &DRAWITEMSTRUCT) {
    let id = d.CtlID as i32;
    let (w, b) = (units(d.rcItem.right), units(d.rcItem.bottom));
    let r = rect(0, 0, w, b);
    let name = text(d.hwndItem);
    let s = skin();
    let focused = d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0;
    let hot = HOT.get() == id || d.itemState & ODS_HOTLIGHT != 0 || focused;
    let disabled = d.itemState & ODS_DISABLED != 0;
    let hover = if disabled {
        0
    } else if d.itemState & ODS_SELECTED != 0 {
        14
    } else if hot {
        8
    } else {
        0
    };
    let ink = if disabled {
        mix(s.card, s.ink, 45)
    } else {
        s.ink
    };
    surface(d.hDC, d.rcItem.right, d.rcItem.bottom, alpha(), |dc| {
        let side = matches!(id, 13 | 15 | 16 | 23);
        fill(dc, r, if side { s.rail } else { s.base });
        if d.CtlType == ODT_STATIC {
            let minor = matches!(id, 20 | 64 | 75);
            let font = match id {
                73 => 4,
                40..=45 => 0,
                20 | 64 | 75 => 3,
                _ => 7,
            };
            label(dc, &name, r, font, if minor { s.sub } else { s.ink }, false);
            return;
        }
        if let Some((_, hint)) = SECTIONS.iter().find(|(key, _)| *key == id) {
            let glyph = match id {
                10 => icon!("typing"),
                11 => icon!("keyboard"),
                12 => icon!("apps"),
                14 => icon!("appearance"),
                _ => icon!("personal"),
            };
            row(dc, r, mix(s.card, s.ink, hover), id == 10, id == 11);
            symbol(glyph, rect(15, 0, 28, b), 21, ink);
            label(dc, &name, rect(56, 8, w - 100, 21), 5, ink, false);
            label(dc, hint, rect(56, 30, w - 100, 20), 3, s.sub, false);
            symbol(icon!("next"), rect(w - 42, 0, 26, b), 16, s.sub);
            return;
        }
        if id == 24 {
            if hot {
                rounded(dc, r, mix(s.base, s.ink, hover), 16);
            }
            symbol(icon!("back"), r, 21, ink);
            return;
        }
        if side {
            let chosen = if PAGE.get() == 3 { id == 13 } else { id == 23 };
            let glyph = match id {
                13 => icon!("test"),
                15 => icon!("tray"),
                16 => icon!("power"),
                _ => icon!("settings"),
            };
            if chosen || hot {
                rounded(
                    dc,
                    r,
                    if chosen {
                        mix(
                            s.rail,
                            s.accent,
                            if s.dark { 22 + hover } else { 13 + hover },
                        )
                    } else {
                        mix(s.rail, s.ink, hover)
                    },
                    16,
                );
            }
            symbol(
                glyph,
                rect(11, 0, 26, b),
                21,
                if chosen {
                    if s.dark {
                        s.accent
                    } else {
                        mix(s.accent, 0, 26)
                    }
                } else {
                    s.sub
                },
            );
            label(
                dc,
                &name,
                rect(47, 0, w - 50, b),
                if chosen { 1 } else { 0 },
                if id == 16 { s.sub } else { ink },
                false,
            );
            return;
        }
        if matches!(id, 30..=37 | STARTUP | CLOSE_TO_TRAY) {
            preference(
                dc,
                id,
                &name,
                r,
                GetWindowLongPtrW(d.hwndItem, GWLP_USERDATA) != 0,
                hover,
                disabled,
            );
            return;
        }
        if (90..=106).contains(&id) {
            let (group, k) = option(id);
            let selected = s.opt[group] == k;
            if group == 0 {
                swatch(dc, k, w, selected, hot);
                label(
                    dc,
                    &name,
                    rect(0, 90, w, 26),
                    if selected { 1 } else { 0 },
                    if selected {
                        if s.dark {
                            s.accent
                        } else {
                            mix(s.accent, 0, 27)
                        }
                    } else {
                        ink
                    },
                    true,
                );
                return;
            }
            if group == 2 && k > 0 {
                let v = COLORS[k as usize];
                let size = if hot { 28 } else { 24 };
                rounded(
                    dc,
                    rect((w - size) / 2, (b - size) / 2, size, size),
                    v,
                    size,
                );
                if selected {
                    symbol(icon!("check"), r, 16, contrast(v))
                }
                return;
            }
            let bg = if selected {
                mix(
                    s.card,
                    s.accent,
                    if s.dark { 29 + hover } else { 18 + hover },
                )
            } else {
                mix(s.card, s.ink, hover)
            };
            rounded(dc, r, bg, 14);
            if group == 2 {
                rounded(dc, rect(15, 10, 16, 16), s.win, 16);
            }
            let p = if group == 2 { 18 } else { 0 };
            label(
                dc,
                &name,
                rect(p, 0, w - p, b),
                if selected { 1 } else { 0 },
                ink,
                true,
            );
            return;
        }
        if id == 22 {
            if hot {
                rounded(dc, r, mix(s.base, s.ink, hover), 18)
            }
            let c = if s.dark {
                s.accent
            } else {
                mix(s.accent, 0, 25)
            };
            label(dc, &name, rect(0, 0, w - 22, b), 1, c, true);
            symbol(icon!("arrow"), rect(w - 29, 0, 22, b), 18, c);
            return;
        }
        let primary = matches!(id, 17 | 18);
        let color = if disabled {
            mix(s.base, s.card, 60)
        } else if primary {
            mix(s.accent, s.ink, hover)
        } else {
            mix(s.card, s.ink, hover + 3)
        };
        rounded(dc, r, color, 18);
        let glyph = match id {
            17 if STATE.get() == 1 => Some(icon!("pause")),
            17 => Some(icon!("play")),
            18 => Some(icon!("check")),
            19 => Some(icon!("reset")),
            38 => Some(icon!("clear")),
            76 => Some(icon!("float")),
            _ => None,
        };
        let fg = if primary { s.on } else { ink };
        let pad = if let Some(mask) = glyph {
            let font = SelectObject(dc, FONTS.get()[1]);
            let mut size = zeroed();
            let text = wide(&name);
            GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut size);
            SelectObject(dc, font);
            let x = (w - units(size.cx) - 24) / 2;
            symbol(mask, rect(x, 0, 18, b), 17, fg);
            24
        } else {
            0
        };
        label(
            dc,
            &name,
            rect(pad, 0, w - pad, b),
            if id >= 80 { 4 } else { 1 },
            fg,
            true,
        );
    })
}
unsafe fn paint(h: HWND) {
    let mut ps = zeroed();
    let target = BeginPaint(h, &mut ps);
    let s = skin();
    surface(target, px(WIDTH), px(HEIGHT), alpha(), |dc| {
        fill(dc, rect(0, 0, WIDTH, HEIGHT), s.rail);
        rounded(dc, rect(220, 0, WIDTH - 200, HEIGHT + 16), s.base, 30);
        DrawIconEx(
            dc,
            px(24),
            px(29),
            LoadImageW(
                GetModuleHandleW(null_mut()),
                1 as _,
                IMAGE_ICON,
                px(36),
                px(36),
                LR_SHARED,
            ),
            px(36),
            px(36),
            0,
            null_mut(),
            DI_NORMAL,
        );
        label(dc, "Swar", rect(72, 20, 135, 30), 6, s.ink, false);
        label(
            dc,
            "English & Hinglish",
            rect(73, 49, 143, 19),
            3,
            s.sub,
            false,
        );
        let page = PAGE.get();
        let active = STATE.get();
        let title = |name: &str, y: i32| label(dc, name, rect(LEFT, y, BODY, 26), 7, s.ink, false);
        let note = |name: &str, y: i32| label(dc, name, rect(LEFT, y, BODY, 22), 0, s.sub, false);
        let inset = if section(page) { 46 } else { 0 };
        label(
            dc,
            TITLES[page],
            rect(LEFT + inset, 21, 365 - inset, 46),
            2,
            s.ink,
            false,
        );
        let dot = match active {
            1 => {
                if s.dark {
                    0x8bd36d
                } else {
                    0x398138
                }
            }
            2 => 0x409de0,
            _ => s.sub,
        };
        rounded(dc, rect(629, 41, 8, 8), dot, 8);
        label(
            dc,
            ["Inactive", "Active", "Paused"][active],
            rect(646, 27, 76, 36),
            0,
            s.sub,
            false,
        );
        match page {
            SETTINGS => {
                title("Startup and closing", 87);
                title("Preferences", 267);
            }
            0 => {
                title("Autocorrect", 92);
                title("Suggestions", 322);
                label(
                    dc,
                    "Press Backspace to undo a correction.",
                    rect(LEFT, 548, 430, 39),
                    3,
                    s.sub,
                    false,
                );
            }
            1 => {
                note("Choose a different key combination for each action.", 76);
                for (x, v) in [(LEFT, "Action"), (518, "Modifiers"), (728, "Key")] {
                    label(dc, v, rect(x, 119, 138, 23), 1, s.ink, false);
                }
            }
            2 => {
                note(
                    "Use app filenames separated by commas, such as chrome.exe.",
                    76,
                );
                for y in [159, 329] {
                    rounded(
                        dc,
                        rect(LEFT, y, BODY, 105),
                        edit_color(GetDlgItem(h, if y == 159 { 62 } else { 63 })),
                        22,
                    );
                }
            }
            3 => {
                note(
                    "Test a phrase here without adding it to your personal profile.",
                    76,
                );
                rounded(
                    dc,
                    rect(LEFT, 166, BODY, 57),
                    edit_color(GetDlgItem(h, 71)),
                    22,
                );
            }
            4 => {
                title("Window material", 88);
                for (i, v) in [
                    "Color mode",
                    "Accent color",
                    "Suggestion size",
                    "Number of suggestions",
                ]
                .iter()
                .enumerate()
                {
                    label(
                        dc,
                        v,
                        rect(LEFT, 254 + i as i32 * 49, 224, 36),
                        0,
                        s.ink,
                        false,
                    );
                }
                rounded(dc, rect(LEFT, 466, BODY, 113), s.card, 26);
                label(
                    dc,
                    "Suggestion preview",
                    rect(LEFT + 20, 489, 225, 28),
                    1,
                    s.ink,
                    false,
                );
                label(
                    dc,
                    "Actual size at the cursor",
                    rect(LEFT + 20, 517, 208, 23),
                    3,
                    s.sub,
                    false,
                );
                crate::bar::example(dc, 694, 508);
                label(dc, "Happy", rect(659, 531, 51, 24), 0, s.ink, false);
                rounded(dc, rect(703, 534, 2, 18), s.accent, 2);
            }
            _ => {
                note(
                    "Your learning profile stays on this PC, protected by Windows.",
                    76,
                );
                title("Local learning", 125);
                let (words, pairs, error) = PROFILE.get();
                let status = if error {
                    "Couldn’t access the profile. Changes may last only for this session."
                        .to_owned()
                } else if GetWindowLongPtrW(GetDlgItem(h, 37), GWLP_USERDATA) == 0 {
                    "Learning is off. Your saved preferences are paused.".to_owned()
                } else if words + pairs == 0 {
                    match active {
                        0 => "Choose Start typing to begin learning in other apps.",
                        1 => "Repeated words and choices will appear in these counts.",
                        _ => "Choose Resume to continue learning in other apps.",
                    }
                    .to_owned()
                } else {
                    format!(
                        "{words} learned word{}   ·   {pairs} word pair{}",
                        if words == 1 { "" } else { "s" },
                        if pairs == 1 { "" } else { "s" }
                    )
                };
                label(
                    dc,
                    &status,
                    rect(LEFT, 252, 456, 44),
                    3,
                    if error && s.dark { 0x84adff } else { s.sub },
                    false,
                );
                title("Correction exceptions", 330);
                note(
                    "Press Backspace immediately after a correction to undo it.",
                    455,
                );
                label(
                    dc,
                    "Clearing learning leaves your exceptions and custom dictionary intact.",
                    rect(LEFT, 532, BODY, 30),
                    3,
                    s.sub,
                    false,
                );
            }
        }
    });
    EndPaint(h, &ps);
}

struct Ui {
    h: HWND,
    s: Settings,
    paused: bool,
    engine: Option<Engine>,
}
impl Ui {
    unsafe fn build(&mut self) {
        let h = self.h;
        for (i, id) in NAV.into_iter().enumerate() {
            btn(h, id, TITLES[nav_page(id)], 12, 98 + i as i32 * 46, 196, 42);
        }
        btn(h, 24, "Back to Settings", LEFT, 25, 38, 38);
        btn(h, STARTUP, "Run on Windows startup", LEFT, 121, BODY, 62);
        btn(h, CLOSE_TO_TRAY, "Minimize on close", LEFT, 183, BODY, 62);
        for (i, (id, _)) in SECTIONS.into_iter().enumerate() {
            btn(
                h,
                id,
                TITLES[nav_page(id)],
                LEFT,
                300 + i as i32 * 56,
                BODY,
                56,
            );
        }
        btn(h, 15, "Hide to tray", 12, 499, 196, 42);
        btn(h, 16, "Quit Swar", 12, 543, 196, 42);
        btn(h, 17, "Start typing", 726, 25, 148, 39);
        btn(h, 18, "Save changes", 720, 532, 154, 40);
        btn(h, 19, "Restore defaults", LEFT, 532, 172, 40);
        tag(h, 20, "", 436, 538, 270, 28, 3);
        btn(h, 22, "Try it out", 758, 548, 116, 39);
        for (i, label) in LABELS.iter().enumerate() {
            let y = [126, 184, 242, 368, 356, 414, 472][i];
            btn(
                h,
                30 + i as i32,
                label,
                LEFT,
                y,
                BODY,
                if i == 3 { 68 } else { 58 },
            );
        }
        btn(h, 37, "Learn from my typing", LEFT, 164, BODY, 70);
        btn(h, 38, "Clear learning", 718, 254, 156, 38);
        for (i, name) in ["Mica", "Acrylic", "Solid"].iter().enumerate() {
            btn(h, 90 + i as i32, name, LEFT + 212 * i as i32, 123, 196, 118);
        }
        for (i, name) in [
            "Windows", "Light", "Dark", "Tiny", "Small", "Regular", "1", "2", "3",
        ]
        .iter()
        .enumerate()
        {
            let g = i / 3;
            btn(
                h,
                [93, 101, 104][g] + (i % 3) as i32,
                name,
                492 + 129 * (i % 3) as i32,
                [254, 352, 401][g],
                124,
                36,
            );
        }
        btn(h, 96, "Windows", 492, 303, 150, 36);
        for (i, name) in ["Iris", "Jade", "Amber", "Rose"].iter().enumerate() {
            btn(h, 97 + i as i32, name, 668 + i as i32 * 56, 303, 36, 36);
        }
        for i in 0..6 {
            let y = 158 + i * 55;
            tag(h, 40 + i, ACTIONS[i as usize], LEFT, y, 246, 28, 0);
            for j in 0..2 {
                let c = child(
                    h,
                    46 + i * 2 + j,
                    "COMBOBOX",
                    "",
                    WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
                    518 + j * 210,
                    y,
                    if j == 0 { 192 } else { 146 },
                    280,
                    0,
                );
                SendMessageW(c, CB_SETITEMHEIGHT, usize::MAX, px(29) as isize);
                for k in 0..if j == 0 { 4 } else { 38 } {
                    let v = if j == 0 {
                        MODS[k].to_string()
                    } else {
                        key_name(k)
                    };
                    SendMessageW(c, CB_ADDSTRING, 0, wide(&v).as_ptr() as isize);
                }
            }
        }
        tag(h, 60, "Skip typing assistance", LEFT, 122, BODY, 28, 1);
        tag(h, 61, "Use Unicode input", LEFT, 292, BODY, 28, 1);
        for i in 0..2 {
            child(
                h,
                62 + i,
                "EDIT",
                "",
                WS_TABSTOP | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32,
                LEFT + 6,
                170 + i * 170,
                BODY - 12,
                83,
                0,
            );
        }
        tag(
            h,
            64,
            "Swar always skips known password managers.",
            LEFT,
            449,
            BODY,
            30,
            3,
        );
        tag(h, 70, "Type a phrase", LEFT, 127, BODY, 28, 7);
        let edit = child(
            h,
            71,
            "EDIT",
            "happy ",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            LEFT + 6,
            182,
            BODY - 12,
            26,
            4,
        );
        SendMessageW(edit, EM_SETLIMITTEXT, 300, 0);
        tag(h, 72, "After correction", LEFT, 253, BODY, 28, 7);
        tag(h, 73, "", LEFT, 289, BODY, 46, 4);
        tag(h, 74, "Suggestions", LEFT, 373, 356, 28, 7);
        for i in 0..3 {
            btn(h, 80 + i, "", LEFT + 212 * i, 426, 196, 46)
        }
        tag(h, 75, "", LEFT, 488, BODY, 38, 3);
        btn(h, 76, "Show bar", 736, 369, 138, 38);
        self.populate();
        self.page(SETTINGS);
    }
    fn profile<R>(&mut self, action: impl FnOnce(&mut crate::habits::Habits) -> R) -> Option<R> {
        if let Some(e) = self.engine.as_mut() {
            Some(action(&mut e.habits))
        } else {
            with_engine(|e| action(&mut e.habits))
        }
    }
    unsafe fn sync_learning(&mut self) {
        let enabled = self.s.learn;
        let h = self.h;
        if let Some((w, p, failed, clearable)) = self.profile(|v| {
            v.enabled = enabled;
            let (w, p) = v.counts();
            (w, p, v.failed, v.can_clear())
        }) {
            PROFILE.set((w, p, failed));
            EnableWindow(GetDlgItem(h, 38), clearable as i32);
        }
        SetWindowLongPtrW(GetDlgItem(h, 37), GWLP_USERDATA, enabled as isize);
        InvalidateRect(GetDlgItem(h, 37), null_mut(), 0);
        for id in [35, 36] {
            EnableWindow(GetDlgItem(h, id), self.s.flags[4] as i32);
        }
    }
    unsafe fn populate(&self) {
        let h = self.h;
        for (i, &on) in self.s.flags.iter().enumerate() {
            let b = GetDlgItem(h, 30 + i as i32);
            SetWindowLongPtrW(b, GWLP_USERDATA, on as isize);
            InvalidateRect(b, null_mut(), 0);
        }
        for (i, &(m, k)) in self.s.keys.iter().enumerate() {
            for (j, v) in [m, k].iter().enumerate() {
                SendDlgItemMessageW(h, 46 + (i * 2 + j) as i32, CB_SETCURSEL, *v, 0);
            }
        }
        set(h, 62, &list(&self.s.off));
        set(h, 63, &list(&self.s.unicode));
    }
    unsafe fn apply_look(&self) {
        let h = self.h;
        crate::bar::hide();
        configure(h, self.s.looks);
        for id in 46..=71 {
            let b = GetDlgItem(h, id);
            if !b.is_null() {
                SetWindowTheme(
                    b,
                    wide(if skin().dark {
                        "DarkMode_Explorer"
                    } else {
                        "Explorer"
                    })
                    .as_ptr(),
                    null_mut(),
                );
            }
        }
        RedrawWindow(h, null_mut(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
    unsafe fn commit_live(&mut self) {
        let h = self.h;
        crate::bar::hide();
        KillTimer(h, 2);
        update(self.s.clone(), self.paused);
        self.sync_learning();
        if self.s.save().is_err() {
            message(
                h,
                "Changes are active for this session. Swar could not write data/settings.ini.",
            )
        }
        for i in 0..7 {
            let b = GetDlgItem(h, 30 + i as i32);
            SetWindowLongPtrW(b, GWLP_USERDATA, self.s.flags[i] as isize);
            InvalidateRect(b, null_mut(), 0);
        }
        self.preview();
    }
    unsafe fn sync_general(&self) {
        let startup = crate::startup::enabled();
        EnableWindow(GetDlgItem(self.h, STARTUP), startup.is_ok() as i32);
        for (id, on) in [
            (STARTUP, startup.unwrap_or(false)),
            (CLOSE_TO_TRAY, self.s.close_to_tray),
        ] {
            let control = GetDlgItem(self.h, id);
            SetWindowLongPtrW(control, GWLP_USERDATA, on as isize);
            InvalidateRect(control, null_mut(), 0);
        }
    }
    unsafe fn page(&mut self, i: usize) {
        crate::bar::hide();
        let h = self.h;
        let previous = PAGE.get();
        if i == SETTINGS {
            self.sync_general();
        }
        if i == previous && IsWindowVisible(h) != 0 {
            if i == 3 {
                SetFocus(GetDlgItem(h, 71));
            }
            return;
        }
        // An edit losing focus repaints its parent. Finish that on the outgoing page.
        if matches!(GetDlgCtrlID(GetFocus()), 62 | 63 | 71) {
            SetFocus(GetDlgItem(h, if i == 3 { 13 } else { 23 }));
        }
        SLIDE.set(None);
        if i == 3 {
            self.preview();
        }
        PAGE.set(i);
        self.sync_learning();

        // Change visibility as one transaction, then present the whole page without erasing.
        let mut changes = Vec::new();
        for id in 10..=106 {
            let show = match id {
                10..=12 | 14 | 21 | STARTUP | CLOSE_TO_TRAY => i == SETTINGS,
                24 => section(i),
                33 | 37 | 38 => i == 5,
                22 | 30..=36 => i == 0,
                40..=59 => i == 1,
                60..=69 => i == 2,
                70..=76 => i == 3,
                80..=82 => i == 3 && GetWindowTextLengthW(GetDlgItem(h, id)) > 0,
                90..=106 => i == 4,
                18..=20 => i == 1 || i == 2,
                _ => true,
            };
            let c = GetDlgItem(h, id);
            if !c.is_null() && (GetWindowLongW(c, GWL_STYLE) as u32 & WS_VISIBLE != 0) != show {
                changes.push((c, if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW }));
            }
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW;
        let mut batch = BeginDeferWindowPos(changes.len() as i32);
        for &(child, state) in &changes {
            if batch.is_null() {
                break;
            }
            batch = DeferWindowPos(batch, child, null_mut(), 0, 0, 0, 0, flags | state);
        }
        if batch.is_null() || EndDeferWindowPos(batch) == 0 {
            for (child, state) in changes {
                SetWindowPos(child, null_mut(), 0, 0, 0, 0, flags | state);
            }
        }
        if i == 3 {
            SetFocus(GetDlgItem(h, 71));
            SendDlgItemMessageW(h, 71, EM_SETSEL, usize::MAX, -1);
        }
        if (previous == 3) != (i == 3) {
            for id in NAV {
                InvalidateRect(GetDlgItem(h, id), null_mut(), 0);
            }
        }
        let area = physical(rect(220, 0, WIDTH - 220, HEIGHT));
        RedrawWindow(
            h,
            &area,
            null_mut(),
            RDW_INVALIDATE | RDW_NOERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        );
        // Moving focus can synchronously repaint a child. Paint the new page first.
        if i == SETTINGS && section(previous) {
            if let Some((key, _)) = SECTIONS.iter().find(|(key, _)| nav_page(*key) == previous) {
                SetFocus(GetDlgItem(h, *key));
            }
        } else if section(i) {
            SetFocus(GetDlgItem(h, 24));
        }
    }
    unsafe fn preview(&mut self) {
        let h = self.h;
        let s = text(GetDlgItem(h, 71));
        let (v, opts) = if let Some(e) = self.engine.as_mut() {
            e.contractions = self.s.flags[2];
            e.emojis = self.s.flags[5];
            e.preview(&s)
        } else {
            preview(&s).unwrap_or_default()
        };
        set(h, 73, &v);
        let enabled = self.s.flags[4];
        let mut opts = opts;
        if !enabled {
            opts.clear()
        } else {
            opts.truncate(self.s.looks[4] as usize + 1)
        }
        set(
            h,
            75,
            if enabled {
                "Space finishes a word. Click a suggestion to insert it."
            } else {
                "Suggestions are off. Enable them on the Typing page."
            },
        );
        EnableWindow(GetDlgItem(h, 76), (!opts.is_empty()) as i32);
        for i in 0..3 {
            let id = 80 + i;
            let v = opts.get(i as usize);
            set(h, id, v.map_or("", String::as_str));
            ShowWindow(
                GetDlgItem(h, id),
                if v.is_some() && PAGE.get() == 3 {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
    }
    unsafe fn save(&mut self) -> bool {
        let h = self.h;
        let mut s = self.s.clone();
        for i in 0..7 {
            s.flags[i] = GetWindowLongPtrW(GetDlgItem(h, 30 + i as i32), GWLP_USERDATA) != 0
        }
        for i in 0..6 {
            let get =
                |j: i32| SendDlgItemMessageW(h, 46 + i as i32 * 2 + j, CB_GETCURSEL, 0, 0) as usize;
            s.keys[i] = (get(0), get(1))
        }
        if !s.valid() {
            message(h, "Choose a different shortcut for each action.");
            return false;
        }
        s.off = apps(&text(GetDlgItem(h, 62)));
        s.unicode = apps(&text(GetDlgItem(h, 63)));
        if s.save().is_err() {
            message(
                h,
                "Could not save settings. Check that the data folder is writable.",
            );
            return false;
        }
        self.s = s;
        update(self.s.clone(), self.paused);
        set(h, 20, "Settings saved");
        self.preview();
        true
    }

    unsafe fn toggle(&mut self, at_login: bool) {
        crate::bar::hide();
        if !running() {
            if !at_login && !self.save() {
                return;
            }
            if let Err(e) = start(self.h, self.s.clone(), &mut self.engine) {
                message(self.h, &e);
                return;
            }
            self.paused = false;
            SetTimer(self.h, 1, 175, None);
            SetTimer(self.h, 4, 45000, None);
        } else {
            self.paused = !self.paused;
            update(self.s.clone(), self.paused)
        }
        set(
            self.h,
            17,
            if self.paused {
                "Resume"
            } else {
                "Pause typing"
            },
        );
        set(
            self.h,
            20,
            if self.paused {
                "Paused"
            } else {
                "Typing active"
            },
        );
        STATE.set(if self.paused { 2 } else { 1 });
        self.sync_learning();
        InvalidateRect(self.h, null_mut(), 0);
        tray(
            self.h,
            NIM_MODIFY,
            if self.paused { "Paused" } else { "Active" },
        );
    }
    unsafe fn action(&mut self, a: usize, hw: HWND) {
        let h = self.h;
        match a {
            0=>self.toggle(false),
            1=>{self.page(SETTINGS);show(h)},
            2..=4=>{
                let app=name(hw);
                if blocked(&app){message(h,"Swar cannot edit this app.");return}
                if a!=4 {
                    let apps=if a==2{&mut self.s.off}else{&mut self.s.unicode};
                    if !apps.remove(&app){apps.insert(app.clone());}
                    update(self.s.clone(),self.paused);
                    if self.s.save().is_err(){message(h,"App rule changed for this session only.")}
                    set(h,62,&list_of(&self.s.off));
                    set(h,63,&list_of(&self.s.unicode));
                }
                let status=if self.s.off.contains(&app){"off"}else if self.paused{"paused"}else{"on"};
                let method=if self.s.unicode.contains(&app){"Unicode"}else{"standard"};
                message(h,&format!("{app}\nAutocorrect {status}\nInput method {method}"));
            }
            5=>{PostMessageW(h,EXIT,0,0);}
            6=>message(h,"Windows rejected the correction. Check app permissions or change the input method."),
            _=>{}
        }
    }
    unsafe fn click(&mut self, id: i32, notification: u32) {
        let h = self.h;
        match id {
            10..=14 | 21 | 23 | 24 => self.page(nav_page(id)),
            22 => self.page(3),
            38 => {
                let prompt=wide("Delete learned words, pairs and feedback? Your dictionary and exceptions will stay.");
                let answer = MessageBoxW(
                    h,
                    prompt.as_ptr(),
                    wide("Clear learning?").as_ptr(),
                    MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                );
                if answer == IDYES {
                    if !matches!(self.profile(|v| v.clear()), Some(Ok(()))) {
                        message(h,"Swar could not clear the profile. Check access to Local AppData and try again.")
                    }
                    self.sync_learning();
                    self.preview();
                    InvalidateRect(h, null_mut(), 0);
                }
            }
            15 => minimize(h),
            16 => {
                PostMessageW(h, EXIT, 0, 0);
            }
            STARTUP | CLOSE_TO_TRAY => {
                let result = if id == STARTUP {
                    let on = GetWindowLongPtrW(GetDlgItem(h, id), GWLP_USERDATA) == 0;
                    crate::startup::set(on)
                } else {
                    let mut next = self.s.clone();
                    next.close_to_tray = !next.close_to_tray;
                    next.save().map(|_| self.s = next)
                };
                self.sync_general();
                match result {
                    Ok(()) => animate_switch(h, id),
                    Err(e) => message(h, &format!("Couldn’t change this setting. {e}")),
                }
            }
            17 => self.toggle(false),
            18 => {
                self.save();
            }

            19 => {
                let old = self.s.clone();
                let def = Settings::default();
                if PAGE.get() == 1 {
                    self.s.keys = def.keys;
                } else {
                    self.s.off = def.off;
                    self.s.unicode = def.unicode;
                }
                self.populate();
                self.s = old;
                set(h, 20, "Save to apply");
            }
            30..=37 => {
                let target = if id == 37 {
                    &mut self.s.learn
                } else {
                    &mut self.s.flags[(id - 30) as usize]
                };
                *target = !*target;
                animate_switch(h, id);
                self.commit_live();
                InvalidateRect(h, null_mut(), 0);
            }
            90..=106 => {
                let (idx, v) = option(id);
                self.s.looks[idx] = v as u8;
                self.apply_look();
                self.commit_live();
            }
            46..=57 if notification == CBN_SELCHANGE => set(h, 20, "Save to apply"),
            62 | 63 if notification == EN_CHANGE => set(h, 20, "Save to apply"),
            71 if notification == EN_CHANGE => {
                crate::bar::hide();
                self.preview()
            }
            76 if self.s.flags[4] => {
                let items = (80..83)
                    .map(|i| text(GetDlgItem(h, i)))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                SetFocus(GetDlgItem(h, 71));
                SendDlgItemMessageW(h, 71, EM_SETSEL, usize::MAX, -1);
                crate::bar::demo(h, items);
            }
            80..=82 if self.s.flags[4] => {
                let choice = text(GetDlgItem(h, id));
                let mut v = text(GetDlgItem(h, 73));
                if choice.is_ascii() {
                    while v.ends_with(|c: char| c.is_ascii_alphabetic()) {
                        v.pop();
                    }
                } else if !v.ends_with(' ') {
                    v.push(' ')
                }
                set(h, 71, &format!("{v}{choice} "));
                self.preview();
                SetFocus(GetDlgItem(h, 71));
                SendDlgItemMessageW(h, 71, EM_SETSEL, usize::MAX, -1);
            }
            _ => {}
        }
    }
}
use crate::typing::list as list_of;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
unsafe fn tray(h: HWND, op: u32, status: &str) -> bool {
    let mut data: NOTIFYICONDATAW = zeroed();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = h;
    data.uID = 1;
    data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    data.uCallbackMessage = TRAY;
    data.hIcon = LoadIconW(GetModuleHandleW(null_mut()), 1 as _);
    for (d, s) in data
        .szTip
        .iter_mut()
        .zip(wide(&format!("Swar  ·  {status}")))
    {
        *d = s
    }
    Shell_NotifyIconW(op, &data) != 0
}
unsafe fn animate_switch(h: HWND, id: i32) {
    let mut animate = 0i32;
    if SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        (&mut animate as *mut i32).cast(),
        0,
    ) != 0
        && animate != 0
    {
        SLIDE.set(Some((id, std::time::Instant::now())));
        SetTimer(h, 5, 15, None);
    }
}
fn tray_status() -> &'static str {
    ["Ready", "Active", "Paused"][STATE.get()]
}
unsafe fn minimize(h: HWND) {
    crate::bar::hide();
    let status = tray_status();
    if tray(h, NIM_MODIFY, status) || tray(h, NIM_ADD, status) {
        ShowWindow(h, SW_HIDE);
    } else {
        ShowWindow(h, SW_MINIMIZE);
    }
}
unsafe fn show(h: HWND) {
    ShowWindow(h, SW_RESTORE);
    SetForegroundWindow(h);
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_PAINT => paint(h),
        WM_DPICHANGED => rescale(h, (w & 65535) as i32, *(l as *const RECT)),
        WM_ERASEBKGND => return 1,
        WM_CTLCOLORBTN => return GetStockObject(NULL_BRUSH) as isize,

        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = w as HDC;
            let s = skin();
            let id = GetDlgCtrlID(l as HWND);
            SetTextColor(
                dc,
                if matches!(id, 20 | 64 | 75) {
                    s.sub
                } else {
                    s.ink
                },
            );
            let c = if msg == WM_CTLCOLORSTATIC {
                s.base
            } else if msg == WM_CTLCOLOREDIT {
                edit_color(l as HWND)
            } else {
                s.card
            };
            SetBkColor(dc, c);
            SetDCBrushColor(dc, c);
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            APP.with(|a| {
                if let Ok(x) = a.try_borrow() {
                    if let Some(ui) = x.as_ref() {
                        ui.apply_look()
                    }
                }
            });
        }
        WM_DRAWITEM => {
            button(&*(l as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_TIMER if w == 4 => {
            with_engine(|e| e.habits.flush());
            if PAGE.get() == 5 && IsWindowVisible(h) != 0 {
                APP.with(|slot| {
                    if let Ok(mut state) = slot.try_borrow_mut() {
                        if let Some(ui) = state.as_mut() {
                            ui.sync_learning();
                        }
                    }
                });
                InvalidateRect(h, null_mut(), 0);
            }
        }
        WM_TIMER if w == 5 => {
            if let Some((id, start)) = SLIDE.get() {
                InvalidateRect(GetDlgItem(h, id), null_mut(), 0);
                if start.elapsed().as_millis() >= 155 {
                    SLIDE.set(None);
                }
            }
            if SLIDE.get().is_none() {
                KillTimer(h, 5);
            }
        }
        WM_TIMER => {
            KillTimer(h, w);
            match w {
                2 => offer(),
                3 => resolve(true),
                _ => warm(),
            }
        }
        LOCATED => resolve(false),
        WM_COMMAND | ACTION => APP.with(|a| {
            if let Ok(mut a) = a.try_borrow_mut() {
                if let Some(ui) = a.as_mut() {
                    if msg == ACTION {
                        ui.action(w, l as HWND)
                    } else {
                        ui.click((w & 65535) as i32, (w >> 16) as u32)
                    }
                }
            }
        }),
        _ if msg != 0 && msg == TASKBAR_CREATED.get() => {
            // Explorer removes notification icons when it restarts.
            if !tray(h, NIM_ADD, tray_status())
                && !tray(h, NIM_MODIFY, tray_status())
                && IsWindowVisible(h) == 0
            {
                ShowWindow(h, SW_SHOWMINNOACTIVE);
            }
        }
        TRAY => {
            if matches!(l as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
                show(h)
            }
        }
        WM_CLOSE
            if APP.with(|a| {
                a.try_borrow()
                    .is_ok_and(|ui| ui.as_ref().is_some_and(|u| u.s.close_to_tray))
            }) =>
        {
            minimize(h)
        }
        EXIT | WM_CLOSE => {
            crate::bar::hide();
            DestroyWindow(h);
        }
        WM_DESTROY => {
            stop();
            tray(h, NIM_DELETE, "");
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
thread_local! {static CHILDREN: RefCell<Vec<(i32,RECT,usize)>>=const{RefCell::new(Vec::new())};}
unsafe fn frame(style: u32) -> RECT {
    let mut r = physical(rect(0, 0, WIDTH, HEIGHT));
    AdjustWindowRectExForDpi(&mut r, style, 0, WINDOW_EX, dpi() as u32);
    r
}
unsafe fn create_fonts() {
    FONTS.set(
        [
            (-15, 400),
            (-15, 600),
            (-32, 600),
            (-14, 400),
            (-18, 400),
            (-16, 400),
            (-23, 600),
            (-18, 600),
        ]
        .map(|(sz, weight)| {
            CreateFontW(
                px(sz),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide(if sz <= -22 {
                    "Segoe UI Variable Display"
                } else {
                    "Segoe UI Variable Text"
                })
                .as_ptr(),
            )
        }),
    );
}
unsafe fn rescale(h: HWND, d: i32, suggested: RECT) {
    if d == dpi() {
        return;
    }
    set_dpi(d);
    crate::bar::hide();
    let old = FONTS.get();
    create_fonts();
    let size = frame(GetWindowLongW(h, GWL_STYLE) as u32);
    SetWindowPos(
        h,
        null_mut(),
        suggested.left,
        suggested.top,
        size.right - size.left,
        size.bottom - size.top,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
    CHILDREN.with(|all| {
        for &(id, r, font) in all.borrow().iter() {
            let win = GetDlgItem(h, id);
            SendMessageW(win, WM_SETFONT, FONTS.get()[font] as usize, 0);
            SetWindowPos(
                win,
                null_mut(),
                px(r.left),
                px(r.top),
                px(r.right - r.left),
                px(r.bottom - r.top),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            if matches!(id, 62 | 63 | 71) {
                SendMessageW(win, EM_SETMARGINS, 3, px(10) as isize * 65537);
            }
        }
    });
    for f in old {
        DeleteObject(f);
    }
    RedrawWindow(h, null_mut(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}
pub unsafe fn run() {
    let at_login = std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == crate::startup::ARG);
    if at_login && !crate::startup::enabled().unwrap_or(false) {
        return;
    }
    TASKBAR_CREATED.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
    let cls = wide(CLASS);
    let existing = FindWindowW(cls.as_ptr(), null_mut());
    if !existing.is_null() {
        if !at_login {
            show(existing);
        }
        return;
    }
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|x| x.parent().map(|p| p.to_owned()))
    else {
        return;
    };
    if std::env::set_current_dir(dir).is_err() {
        return;
    }
    let engine = match Engine::open() {
        Ok(e) => e,
        Err(e) => {
            message(
                null_mut(),
                &format!(
                    "Cannot open the language files. Keep Swar.exe beside its data folder.\n{e}"
                ),
            );
            return;
        }
    };
    BufferedPaintInit();
    let instance = GetModuleHandleW(null_mut());
    let mut wc: WNDCLASSW = zeroed();
    wc.hInstance = instance;
    wc.lpszClassName = cls.as_ptr();
    wc.lpfnWndProc = Some(proc);
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hIcon = LoadIconW(GetModuleHandleW(null_mut()), 1 as _);
    RegisterClassW(&wc);
    set_dpi(GetDpiForSystem() as i32);
    create_fonts();
    let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let r = frame(style);
    let h = CreateWindowExW(
        WINDOW_EX,
        cls.as_ptr(),
        wide("Swar").as_ptr(),
        style,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        r.right - r.left,
        r.bottom - r.top,
        null_mut(),
        null_mut(),
        instance,
        null_mut(),
    );
    if h.is_null() {
        return;
    }
    let mut initial = zeroed();
    GetWindowRect(h, &mut initial);
    rescale(h, GetDpiForWindow(h) as i32, initial);
    let mut ui = Ui {
        h,
        s: Settings::load(),
        paused: false,
        engine: Some(engine),
    };
    if let Some(e) = ui.engine.as_mut() {
        if let Some(m) = &e.model {
            e.habits = crate::habits::Habits::open(m, ui.s.learn);
        }
    }
    configure(h, ui.s.looks);
    ui.build();
    ui.apply_look();
    tray(h, NIM_ADD, "Ready");
    if at_login {
        ui.toggle(true);
    }
    APP.with(|a| *a.borrow_mut() = Some(ui));
    if at_login && running() {
        minimize(h);
    } else {
        ShowWindow(h, SW_SHOW);
        UpdateWindow(h);
    }
    let mut msg = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if IsDialogMessageW(h, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    BufferedPaintUnInit();
    for f in FONTS.get() {
        DeleteObject(f);
    }
}
