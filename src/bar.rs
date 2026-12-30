// A no-activate popup. The app which owns the caret keeps keyboard focus.
use crate::input::{accept, wide};
use crate::skin::*;
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
thread_local! {
 static BAR_DPI:Cell<i32>=const{Cell::new(96)};
 static DEMO:Cell<HWND>=const{Cell::new(null_mut())};
 static WINDOW:Cell<HWND>=const{Cell::new(null_mut())};
 static ITEMS:RefCell<Vec<(String,i32)>>=const{RefCell::new(Vec::new())};
 static HOVER:Cell<i32>=const{Cell::new(-1)};
}
pub fn is_bar(pt: POINT) -> bool {
    let h = WINDOW.get();
    unsafe { !h.is_null() && IsWindowVisible(h) != 0 && WindowFromPoint(pt) == h }
}
pub fn current(i: usize) -> Option<String> {
    ITEMS.with(|v| v.borrow().get(i).map(|(s, _)| s.clone()))
}
pub fn hide() {
    DEMO.set(null_mut());
    let h = WINDOW.get();
    if !h.is_null() {
        unsafe {
            ShowWindow(h, SW_HIDE);
            KillTimer(h, 8);
        }
        ITEMS.with(|v| v.borrow_mut().clear());
        HOVER.set(-1)
    }
}
fn hit(x: i32) -> i32 {
    ITEMS.with(|v| {
        v.borrow()
            .iter()
            .position(|(_, right)| x < *right)
            .map_or(-1, |i| i as i32)
    })
}
unsafe fn create() -> HWND {
    let class = wide("WinCorrect.Choices.2");
    let mut wc: WNDCLASSW = zeroed();
    wc.hInstance = GetModuleHandleW(null_mut());
    wc.lpszClassName = class.as_ptr();
    wc.lpfnWndProc = Some(proc);
    wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        wide("WinCorrect suggestions").as_ptr(),
        WS_POPUP,
        0,
        0,
        1,
        dims().0,
        null_mut(),
        null_mut(),
        wc.hInstance,
        null_mut(),
    );
    WINDOW.set(h);
    h
}
pub type Caret = (i32, i32, i32);
pub unsafe fn native(win: HWND) -> Option<Caret> {
    let mut g: GUITHREADINFO = zeroed();
    g.cbSize = size_of::<GUITHREADINFO>() as u32;
    let tid = GetWindowThreadProcessId(win, null_mut());
    if tid == 0 || GetGUIThreadInfo(tid, &mut g) == 0 || g.hwndCaret.is_null() {
        return None;
    }
    let mut p = POINT {
        x: g.rcCaret.left,
        y: g.rcCaret.top,
    };
    if ClientToScreen(g.hwndCaret, &mut p) == 0 {
        return None;
    }
    Some((p.x, p.y, (g.rcCaret.bottom - g.rcCaret.top).clamp(12, 72)))
}
pub unsafe fn demo(win: HWND, items: Vec<String>) {
    let mut pos = POINT { x: 0, y: 0 };
    let edit = GetDlgItem(win, 71);
    let caret = if GetCaretPos(&mut pos) != 0 && ClientToScreen(edit, &mut pos) != 0 {
        Some((pos.x, pos.y, 22))
    } else {
        native(win)
    };
    if let Some(c) = caret {
        show(c, items);
        DEMO.set(win)
    }
}
fn dims() -> (i32, i32, i32) {
    let (a, b, c) = [(26, 13, 7), (30, 14, 9), (36, 16, 12)][skin().opt[3] as usize];
    (px(a), px(b), px(c))
}
unsafe fn font(icon: bool) -> HFONT {
    let sz = dims().1;
    CreateFontW(
        -sz - if icon { px(2) } else { 0 },
        0,
        0,
        0,
        if icon { 400 } else { 500 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(if icon {
            "Segoe UI Emoji"
        } else {
            "Segoe UI Variable Text"
        })
        .as_ptr(),
    )
}
unsafe fn layout(dc: HDC, items: Vec<String>) -> (Vec<(String, i32)>, i32) {
    let mut width = px(3);
    let (_, sz, pad) = dims();
    let f = font(false);
    let old = SelectObject(dc, f);
    let v = items
        .into_iter()
        .take(skin().opt[4] as usize + 1)
        .map(|s| {
            let mut m: SIZE = zeroed();
            let b = wide(&s);
            GetTextExtentPoint32W(dc, b.as_ptr(), (b.len() - 1) as i32, &mut m);
            width += if s.is_ascii() {
                (m.cx + 2 * pad + px(3)).clamp(px(24), sz * 9)
            } else {
                sz + 2 * pad
            };
            (s, width)
        })
        .collect();
    SelectObject(dc, old);
    DeleteObject(f);
    (v, width + px(3))
}
fn position((x, y, cy): Caret, r: RECT, w: i32, h: i32) -> (i32, i32) {
    let top = y - h - px(4);
    (
        (x - w / 2).min(r.right - w - 2).max(r.left + 2),
        (if top >= r.top + 2 {
            top
        } else {
            y + cy + px(4)
        })
        .min(r.bottom - h - 2)
        .max(r.top + 2),
    )
}
pub unsafe fn show(c: Caret, items: Vec<String>) {
    DEMO.set(null_mut());
    if items.is_empty() {
        hide();
        return;
    }
    let h = if WINDOW.get().is_null() {
        create()
    } else {
        WINDOW.get()
    };
    if h.is_null() {
        return;
    }
    let mut mon: MONITORINFO = zeroed();
    mon.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(
        MonitorFromPoint(POINT { x: c.0, y: c.1 }, MONITOR_DEFAULTTONEAREST),
        &mut mon,
    ) == 0
    {
        hide();
        return;
    }
    let monitor = MonitorFromPoint(POINT { x: c.0, y: c.1 }, MONITOR_DEFAULTTONEAREST);
    let (mut dx, mut dy) = (96, 96);
    windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(monitor, 0, &mut dx, &mut dy);
    BAR_DPI.set(dx as i32);
    let old_dpi = set_dpi(dx as i32);
    let screen = GetDC(null_mut());
    let (v, width) = layout(screen, items);
    ReleaseDC(null_mut(), screen);
    let height = dims().0;
    let (x, y) = position(c, mon.rcWork, width, height);
    set_dpi(old_dpi);
    ITEMS.with(|a| *a.borrow_mut() = v);
    HOVER.set(-1);
    backdrop(h, skin(), true);
    SetWindowPos(
        h,
        HWND_TOPMOST,
        x,
        y,
        width,
        height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    InvalidateRect(h, null_mut(), 0);
    SetTimer(h, 8, 5200, None);
}
unsafe fn shape(dc: HDC, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
    smooth(
        dc,
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        },
        c,
        px(r),
    );
}
unsafe fn draw(dc: HDC, ox: i32, oy: i32, w: i32, items: &[(String, i32)], hot: i32) {
    let s = skin();
    let height = dims().0;
    let glass = s.opt[0] == 1;
    if ox != 0 || oy != 0 {
        shape(dc, ox, oy, w, height, 14, s.base);
    }
    SetBkMode(dc, TRANSPARENT as i32);
    let mut x = px(3);
    for (i, (name, end)) in items.iter().enumerate() {
        let selected = hot == i as i32;
        if selected || i == 0 {
            shape(
                dc,
                ox + x,
                oy + px(3),
                end - x,
                height - px(6),
                10,
                if selected {
                    s.accent
                } else {
                    mix(s.base, s.accent, if glass { 30 } else { 19 })
                },
            );
        }
        let f = font(!name.is_ascii());
        let old = SelectObject(dc, f);
        SetTextColor(
            dc,
            if selected {
                s.on
            } else if i == 0 {
                mix(s.ink, s.accent, 26)
            } else {
                s.ink
            },
        );
        lettering(
            dc,
            name,
            RECT {
                left: ox + x + px(3),
                top: oy,
                right: ox + end - px(3),
                bottom: oy + height,
            },
            DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
        DeleteObject(f);
        x = *end;
    }
}
pub unsafe fn example(dc: HDC, x: i32, y: i32) {
    let (items, w) = layout(
        dc,
        vec!["😊".into(), "birthday".into(), "anniversary".into()],
    );
    draw(dc, px(x) - w / 2, px(y) - dims().0 / 2, w, &items, -1)
}
unsafe fn paint(h: HWND, dc: HDC) {
    let mut r: RECT = zeroed();
    GetClientRect(h, &mut r);
    let prev = set_dpi(BAR_DPI.get());
    surface(
        dc,
        r.right,
        r.bottom,
        if skin().opt[0] == 1 { 149 } else { 208 },
        |b| {
            smooth(b, r, skin().base, 0);
            ITEMS.with(|items| draw(b, 0, 0, r.right, &items.borrow(), HOVER.get()))
        },
    );
    set_dpi(prev);
}
#[test]
fn alignment() {
    let r = RECT {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1080,
    };
    assert_eq!(position((-500, 80, 16), r, 160, 26), (-580, 50));
    assert_eq!(position((-3, 10, 16), r, 160, 26), (-162, 30));
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            paint(h, dc);
            EndPaint(h, &ps);
        }
        WM_PRINT | WM_PRINTCLIENT => paint(h, w as HDC),
        WM_MOUSEMOVE => {
            let idx = hit(l as i16 as i32);
            if HOVER.replace(idx) != idx {
                InvalidateRect(h, null_mut(), 0);
            }
        }
        WM_LBUTTONUP => {
            let i = hit(l as i16 as i32);
            if i >= 0 {
                let demo = DEMO.get();
                if demo.is_null() {
                    accept(i as usize);
                } else {
                    hide();
                    PostMessageW(demo, WM_COMMAND, 80 + i as usize, 0);
                }
            }
        }
        WM_TIMER | WM_RBUTTONUP => hide(),
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
