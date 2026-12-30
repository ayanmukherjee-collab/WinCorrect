//! Window chrome, navigation and the settings directory.
use super::*;
pub(super) const GENERAL: usize = 7;
pub(super) const LAST_ID: i32 = 133;
const ALL: u8 = 0b111111;
pub(super) const ITEMS: [(i32, &str); 6] = [
    (10, "Autocorrect, suggestions and emoji"),
    (21, "Learning and correction exceptions"),
    (14, "Window, colors and suggestion bar"),
    (12, "Excluded apps and input methods"),
    (11, "Keyboard controls"),
    (27, "Windows sign-in and system tray"),
];

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub w: i32,
    pub h: i32,
    pub rail: i32,
    pub left: i32,
    pub dy: i32,
}
impl Layout {
    fn new(w: i32, h: i32, collapsed: bool) -> Self {
        let rail = if collapsed {
            88
        } else {
            (w - 680).clamp(228, 328)
        };
        let left = rail + (w - rail - BODY) / 2 + 6;
        let dy = (h - 612).clamp(60, 103) + (h - HEIGHT).max(0) / 5;
        Self {
            w,
            h,
            rail,
            left,
            dy,
        }
    }
    fn compact(self) -> bool {
        self.rail == 88
    }
    fn row_top(self) -> i32 {
        self.dy + 193
    }
    fn footer(self) -> i32 {
        self.h - 102
    }
    fn pins_y(self) -> i32 {
        (self.h - 437).clamp(240, 257)
    }
    fn rail_step(self) -> i32 {
        ((self.footer() - self.pins_y() - 41) / 6).clamp(30, 40)
    }
    pub fn body(self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        rect(self.left + x - LEFT, y + self.dy, w, h)
    }
    fn position(self, id: i32, base: RECT) -> RECT {
        let width = base.right - base.left;
        let height = base.bottom - base.top;
        let sidebar = |y, b| rect(12, y, self.rail - 34, b);
        let y = self.dy;
        let x = self.left;
        let row_y = |n| self.row_top() + 56 * rank(n, ONLY_PINNED.get());
        if let Some(n) = index(id) {
            return rect(x + 32, row_y(n), BODY - 32, 56);
        }
        match id {
            107..=109 => rect(16 + (id - 107) * 22, 18, 22, 24),
            110 => {
                if self.compact() {
                    rect(25, 55, 32, 32)
                } else {
                    rect(self.rail - 56, 14, 32, 32)
                }
            }
            111 => sidebar(64, 42),
            13 => sidebar(119, 40),
            23 => sidebar(159, 40),
            17 => sidebar(199, 40),
            15 => sidebar(self.footer(), 40),
            16 => sidebar(self.footer() + 40, 40),
            113 => rect(14, self.pins_y(), self.rail - 73, 40),
            114 => rect(self.rail - 56, self.pins_y() + 4, 32, 32),
            120..=125 => sidebar(
                self.pins_y() + 40 + rank((id - 120) as usize, true) * self.rail_step(),
                self.rail_step(),
            ),
            24 => rect(self.rail + 12, 27, 32, 32),
            112 => rect(self.rail + 44, 27, 32, 32),
            115 => rect(x, y + 16, 36, 36),
            116 => rect(x, y + 76, 122, 32),
            117 => rect(x + 134, y + 76, 99, 32),
            118 => rect(x, self.row_top() - 48, 32, 48),
            126..=131 => rect(x, row_y((id - 126) as usize), 32, 56),
            _ => self.body(base.left, base.top, width, height),
        }
    }
}
thread_local! {
    pub(super) static NATIVE:Cell<bool>=const{Cell::new(false)};
    static SIZE:Cell<(i32,i32)>=const{Cell::new((WIDTH,HEIGHT))};
    static COLLAPSED:Cell<bool>=const{Cell::new(false)};
    static EXPANDED:Cell<bool>=const{Cell::new(true)};
    static PINS:Cell<u8>=const{Cell::new(ALL)};
    static ONLY_PINNED:Cell<bool>=const{Cell::new(false)};
}
pub(super) fn layout() -> Layout {
    let (w, h) = SIZE.get();
    Layout::new(w, h, COLLAPSED.get())
}
fn index(id: i32) -> Option<usize> {
    ITEMS.iter().position(|&(key, _)| id == key)
}
fn rank(i: usize, filtered: bool) -> i32 {
    if filtered {
        (PINS.get() & ((1 << i) - 1)).count_ones() as i32
    } else {
        i as i32
    }
}
fn pinned(n: usize) -> bool {
    PINS.get() & (1 << n) != 0
}
fn item(n: usize) -> usize {
    nav_page(ITEMS[n].0)
}
fn glyph(n: usize) -> &'static [u8; 5184] {
    match n {
        0 => icon!("lucide/spell-check"),
        1 => icon!("lucide/user-round-pen"),
        2 => icon!("lucide/palette"),
        3 => icon!("lucide/panels-top-left"),
        4 => icon!("lucide/keyboard"),
        _ => icon!("lucide/power"),
    }
}
pub(super) fn visible(id: i32, page: usize) -> Option<bool> {
    if let Some(n) = index(id) {
        return Some(page == SETTINGS && (!ONLY_PINNED.get() || pinned(n)));
    }
    Some(match id {
        107..=109 => !NATIVE.get(),
        132 | 133 => page == 4,
        111 | 113 | 114 => !layout().compact(),
        120..=125 => pinned((id - 120) as usize) && (EXPANDED.get() || layout().compact()),
        126..=131 => page == SETTINGS && (!ONLY_PINNED.get() || pinned((id - 126) as usize)),
        116..=118 => page == SETTINGS,
        STARTUP | CLOSE_TO_TRAY => page == GENERAL,
        _ => return None,
    })
}
pub(super) unsafe fn build_shell(h: HWND) {
    btn(h, 132, "Windows", 492, 450, 188, 36);
    btn(h, 133, "Mac", 685, 450, 188, 36);
    let pins = std::fs::read_to_string("data/sidebar.ini")
        .ok()
        .and_then(|s| s.trim().parse::<u8>().ok())
        .unwrap_or(ALL);
    PINS.set(pins & ALL);
    for (id, name) in [
        (107, "Close"),
        (108, "Minimize"),
        (109, "Maximize or restore"),
        (110, "Toggle sidebar"),
        (111, "WinCorrect"),
        (13, "Try it out"),
        (23, "Settings"),
        (17, "Start typing"),
        (113, "Pinned"),
        (114, "Manage pinned pages"),
        (15, "Hide to tray"),
        (16, "Quit WinCorrect"),
        (24, "Back"),
        (112, "Forward"),
        (115, "Quick actions"),
        (116, "All settings"),
        (117, "Pinned"),
        (118, "Pin or unpin all pages"),
    ] {
        btn(h, id, name, 0, 0, 32, 32)
    }
    for (n, &(id, _)) in ITEMS.iter().enumerate() {
        let name = TITLES[item(n)];
        btn(h, 120 + n as i32, name, 0, 0, 40, 40);
        btn(
            h,
            126 + n as i32,
            &format!("Pin {name} to sidebar"),
            0,
            0,
            32,
            56,
        );
        btn(h, id, name, 0, 0, 40, 40);
    }
}
pub(super) unsafe fn arrange(h: HWND, fonts: bool) {
    let mut client = zeroed();
    GetClientRect(h, &mut client);
    if client.right == 0 || client.bottom == 0 {
        return;
    }
    SIZE.set((units(client.right), units(client.bottom)));
    let view = layout();
    CHILDREN.with(|all| {
        for &(id, base, font) in all.borrow().iter() {
            let c = GetDlgItem(h, id);
            if c.is_null() {
                continue;
            }
            let r = physical(view.position(id, base));
            if fonts {
                SendMessageW(c, WM_SETFONT, FONTS.get()[font] as usize, 0);
                if matches!(id, 62 | 63 | 71) {
                    SendMessageW(c, EM_SETMARGINS, 3, px(10) as isize * 65537);
                }
                if (46..=57).contains(&id) {
                    SendMessageW(c, CB_SETITEMHEIGHT, usize::MAX, px(29) as isize);
                }
            }
            let vis = match visible(id, PAGE.get()) {
                Some(true) => SWP_SHOWWINDOW,
                Some(false) => SWP_HIDEWINDOW,
                _ => 0,
            };
            SetWindowPos(
                c,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW | vis,
            );
        }
    });
    RedrawWindow(
        h,
        null_mut(),
        null_mut(),
        RDW_INVALIDATE | RDW_NOERASE | RDW_ALLCHILDREN,
    );
}
fn blue(s: Skin) -> u32 {
    if s.opt[2] != 0 {
        s.accent
    } else if s.dark {
        0xffb379
    } else {
        0xb75a0c
    }
}
fn tint(s: Skin) -> u32 {
    mix(s.base, blue(s), if s.dark { 9 } else { 11 })
}
fn line(s: Skin) -> u32 {
    mix(s.base, s.ink, 8)
}
unsafe fn separator(dc: HDC, w: i32, y: i32) {
    fill(dc, rect(0, y, w, 1), line(skin()));
}
unsafe fn checkbox(dc: HDC, b: i32, on: bool, partial: bool, hot: bool) {
    let s = skin();
    let y = (b - 13) / 2;
    let color = if on || partial {
        if s.opt[2] == 0 {
            0xfc9341
        } else {
            s.accent
        }
    } else {
        mix(s.base, s.ink, if hot { 32 } else { 14 })
    };
    rounded(dc, rect(3, y, 13, 13), color, 6);
    if on || partial {
        symbol(
            if partial {
                icon!("minus")
            } else {
                icon!("check")
            },
            rect(3, y, 13, 13),
            12,
            if s.opt[2] == 0 { 0xffffff } else { s.on },
        );
    } else {
        rounded(
            dc,
            rect(4, y + 1, 11, 11),
            mix(s.base, s.ink, if hot { 13 } else { 5 }),
            4,
        );
    }
}
pub(super) fn in_rail(id: i32) -> bool {
    matches!(id,13|15..=17|23|107..=111|113|114|120..=125)
}
pub(super) unsafe fn shell_button(
    dc: HDC,
    id: i32,
    name: &str,
    r: RECT,
    hover: u32,
    disabled: bool,
) -> bool {
    let s = skin();
    let view = layout();
    let (w, b) = (r.right, r.bottom);
    let hot = hover > 0;
    let ink = if disabled {
        mix(s.base, s.ink, 47)
    } else {
        s.ink
    };
    if let Some(n) = index(id) {
        if hot {
            rounded(dc, rect(0, 3, w, b - 6), mix(s.base, s.ink, hover / 2), 16)
        }
        symbol(glyph(n), rect(0, 0, 22, b), 21, blue(s));
        label(dc, name, rect(31, 0, 205, b), 5, ink, false);
        label(dc, ITEMS[n].1, rect(240, 0, w - 270, b), 3, s.sub, false);
        if hot {
            symbol(icon!("next"), rect(w - 24, 0, 22, b), 14, s.sub)
        }
        if rank(n, ONLY_PINNED.get()) > 0 {
            separator(dc, w, 0);
        }
        return true;
    }
    match id {
        132 | 133 => {
            let selected = NATIVE.get() == (id == 132);
            rounded(
                dc,
                r,
                mix(if selected { tint(s) } else { s.card }, s.ink, hover / 2),
                b,
            );
            label(dc, name, r, 1, if selected { blue(s) } else { ink }, true);
        }
        107..=109 => {
            let (color, mask) = match id {
                107 => (0x575ffe, icon!("close")),
                108 => (0x2ebcff, icon!("minus")),
                _ => (0x41c82a, icon!("zoom")),
            };
            rounded(dc, rect(4, 5, 14, 14), color, 14);
            if hot {
                symbol(mask, r, 11, mix(color, 0, 65));
            }
        }
        110 | 114 | 24 | 112 => {
            let mask = match id {
                110 => icon!("panel"),
                114 => icon!("plus"),
                24 => icon!("prev"),
                _ => icon!("next"),
            };
            if hot {
                rounded(
                    dc,
                    r,
                    mix(if in_rail(id) { s.rail } else { s.base }, s.ink, hover),
                    32,
                );
            }
            symbol(
                mask,
                r,
                match id {
                    110 => 18,
                    114 => 19,
                    _ => 15,
                },
                if disabled {
                    ink
                } else if hot {
                    s.ink
                } else {
                    s.sub
                },
            );
        }
        111 => {
            if hot {
                rounded(dc, r, mix(s.rail, s.ink, hover), 18)
            }
            let size = px(32);
            let icon = LoadImageW(
                GetModuleHandleW(null_mut()),
                1 as _,
                IMAGE_ICON,
                size,
                size,
                LR_SHARED,
            );
            DrawIconEx(dc, px(8), px(5), icon, size, size, 0, null_mut(), DI_NORMAL);
            label(dc, "WinCorrect", rect(48, 0, w - 84, b), 7, ink, false);
            symbol(icon!("down"), rect(w - 29, 0, 22, b), 15, s.sub);
        }
        113 => {
            label(dc, "Pinned", rect(6, 0, 62, b), 1, ink, false);
            symbol(
                if EXPANDED.get() {
                    icon!("down")
                } else {
                    icon!("next")
                },
                rect(62, 0, 20, b),
                14,
                if hot { ink } else { s.sub },
            );
        }
        13 | 15..=17 | 23 | 120..=125 => {
            let page = PAGE.get();
            let selected = match id {
                13 => page == 3,
                23 => {
                    page == SETTINGS
                        || (section(page)
                            && !ITEMS.iter().enumerate().any(|(n, _)| {
                                item(n) == page && visible(120 + n as i32, page) == Some(true)
                            }))
                }
                120..=125 => page == item((id - 120) as usize),
                _ => false,
            };
            let mask = match id {
                13 => icon!("lucide/house"),
                15 => icon!("tray"),
                16 => icon!("power"),
                17 if STATE.get() == 1 => icon!("pause"),
                17 => icon!("play"),
                23 => icon!("lucide/settings"),
                _ => glyph((id - 120) as usize),
            };
            if selected || hot {
                let c = if selected {
                    mix(s.rail, s.ink, if s.dark { 13 } else { 9 })
                } else {
                    s.rail
                };
                rounded(dc, r, mix(c, s.ink, hover / 2), b);
            }
            let color = if matches!(id, 15 | 16) && !hot {
                s.sub
            } else {
                ink
            };
            symbol(mask, rect(12, 0, 24, b), 20, color);
            if !view.compact() {
                label(dc, name, rect(48, 0, w - 74, b), 5, color, false);
            }
            if id == 17 {
                let color = [s.sub, 0x5bce44, 0x2ebcff][STATE.get()];
                rounded(
                    dc,
                    rect(
                        if view.compact() { w - 13 } else { w - 21 },
                        b / 2 - 3,
                        7,
                        7,
                    ),
                    color,
                    7,
                );
            }
        }
        115 => {
            rounded(dc, r, mix(s.card, s.ink, hover + 1), b);
            symbol(icon!("plus"), r, 18, ink);
        }
        116 | 117 => {
            let selected = (id == 117) == ONLY_PINNED.get();
            let color = if selected { blue(s) } else { ink };
            rounded(
                dc,
                r,
                mix(if selected { tint(s) } else { s.card }, s.ink, hover / 2),
                b,
            );
            symbol(
                if id == 116 {
                    icon!("lucide/settings")
                } else {
                    icon!("lucide/pin")
                },
                rect(10, 0, 20, b),
                17,
                color,
            );
            label(dc, name, rect(34, 0, w - 38, b), 0, color, false);
        }
        118 => {
            checkbox(
                dc,
                b,
                PINS.get() == ALL,
                PINS.get() != 0 && PINS.get() != ALL,
                hot,
            );
            separator(dc, w, b - 1);
        }
        126..=131 => {
            let n = (id - 126) as usize;
            checkbox(dc, b, pinned(n), false, hot);
            if rank(n, ONLY_PINNED.get()) > 0 {
                separator(dc, w, 0);
            }
        }
        _ => return false,
    }
    true
}
pub(super) unsafe fn paint_shell(dc: HDC, page: usize) {
    let v = layout();
    let s = skin();
    let x = v.left;
    let y = v.dy;
    fill(dc, rect(0, 0, v.w + 1, v.h + 1), s.rail);
    rounded(
        dc,
        rect(v.rail, 11, v.w - v.rail - 11, v.h - 22),
        s.base,
        32,
    );
    fill(dc, rect(x + 52, y + 22, 1, 24), mix(s.base, s.ink, 13));
    label(
        dc,
        TITLES[page],
        rect(x + 68, y + 10, BODY - 70, 48),
        2,
        s.ink,
        false,
    );
    if page == SETTINGS {
        let top = v.row_top();
        label(dc, "Name", rect(x + 32, top - 48, 228, 48), 3, s.sub, false);
        label(
            dc,
            "Description",
            rect(x + 272, top - 48, 300, 48),
            3,
            s.sub,
            false,
        );
        fill(dc, rect(x + 32, top - 1, BODY - 32, 1), line(s));
        if ONLY_PINNED.get() && PINS.get() == 0 {
            label(
                dc,
                "Use + to pin a settings page here.",
                rect(x, top + 12, BODY, 36),
                0,
                s.sub,
                false,
            );
        } else {
            label(
                dc,
                "Check a page to pin it to the sidebar.",
                rect(x, top + 56 * rank(6, ONLY_PINNED.get()) + 16, BODY, 27),
                3,
                s.sub,
                false,
            );
        }
    }
}

#[derive(Default)]
pub(super) struct History {
    back: Vec<usize>,
    forward: Vec<usize>,
}
impl History {
    fn push(stack: &mut Vec<usize>, page: usize) {
        if stack.len() == 64 {
            stack.remove(0);
        }
        stack.push(page);
    }
    fn visit(&mut self, old: usize) {
        Self::push(&mut self.back, old);
        self.forward.clear();
    }
    fn step(&mut self, old: usize, back: bool) -> Option<usize> {
        let (from, to) = if back {
            (&mut self.back, &mut self.forward)
        } else {
            (&mut self.forward, &mut self.back)
        };
        let next = from.pop()?;
        Self::push(to, old);
        Some(next)
    }
    pub fn enabled(&self, id: i32) -> bool {
        match id {
            24 => !self.back.is_empty(),
            112 => !self.forward.is_empty(),
            _ => true,
        }
    }
}
impl Ui {
    pub(super) unsafe fn page(&mut self, page: usize) {
        let current = PAGE.get();
        if page != current {
            self.history.visit(current);
        }
        self.display(page);
    }
    unsafe fn pins(&self, mask: u8) {
        let pins = PINS.get() ^ mask;
        let res = std::fs::write("data/sidebar.tmp", pins.to_string())
            .and_then(|_| std::fs::rename("data/sidebar.tmp", "data/sidebar.ini"));
        if res.is_err() {
            message(
                self.h,
                "Couldn’t save the sidebar. Check that the data folder is writable.",
            );
            return;
        }
        PINS.set(pins);
        if pins != 0 {
            EXPANDED.set(true)
        }
        arrange(self.h, false);
    }
    unsafe fn menu(&mut self, id: i32) {
        let h = self.h;
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let add = |key: usize, name: &str, flags: u32| {
            AppendMenuW(menu, flags, key, wide(name).as_ptr());
        };
        if id == 111 {
            add(17, &text(GetDlgItem(h, 17)), 0);
            add(23, "Settings", 0);
            add(15, "Hide to tray", 0);
            add(16, "Quit WinCorrect", 0);
        } else {
            if id == 115 {
                add(13, "Try a phrase", 0);
                add(12, "Edit app rules", 0);
                add(0, "", MF_SEPARATOR);
            }
            add(0, "Pin to sidebar", MF_DISABLED);
            for n in 0..ITEMS.len() {
                add(
                    126 + n,
                    TITLES[item(n)],
                    if pinned(n) { MF_CHECKED } else { 0 },
                );
            }
        }
        let mut r = zeroed();
        GetWindowRect(GetDlgItem(h, id), &mut r);
        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            r.left,
            r.bottom,
            0,
            h,
            null_mut(),
        );
        DestroyMenu(menu);
        if selected != 0 {
            self.click(selected, 0);
        }
    }
    pub(super) unsafe fn shell_click(&mut self, id: i32) {
        let h = self.h;
        match id {
            107 => {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
            108 => {
                ShowWindow(h, SW_MINIMIZE);
            }
            109 => {
                ShowWindow(
                    h,
                    if IsZoomed(h) != 0 {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
            }
            110 => {
                COLLAPSED.set(!COLLAPSED.get());
                arrange(h, false);
            }
            111 | 114 | 115 => self.menu(id),
            113 => {
                EXPANDED.set(!EXPANDED.get());
                arrange(h, false);
            }
            116 | 117 => {
                ONLY_PINNED.set(id == 117);
                arrange(h, false);
            }
            118 => self.pins(if PINS.get() == ALL {
                ALL
            } else {
                ALL ^ PINS.get()
            }),
            120..=125 => self.page(item((id - 120) as usize)),
            126..=131 => self.pins(1 << (id - 126)),
            24 | 112 => {
                if let Some(page) = self.history.step(PAGE.get(), id == 24) {
                    self.display(page);
                }
            }
            _ => {}
        }
    }
}
pub(super) unsafe fn hit_test(h: HWND, l: isize) -> isize {
    if NATIVE.get() {
        return DefWindowProcW(h, WM_NCHITTEST, 0, l);
    }
    let mut pt = POINT {
        x: l as i16 as i32,
        y: (l >> 16) as i16 as i32,
    };
    ScreenToClient(h, &mut pt);
    if units(pt.y) < 64 && ChildWindowFromPointEx(h, pt, CWP_SKIPINVISIBLE) == h {
        HTCAPTION as isize
    } else {
        HTCLIENT as isize
    }
}
pub(super) unsafe fn work_area(h: HWND) -> (RECT, RECT) {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
    (info.rcWork, info.rcMonitor)
}
pub(super) unsafe fn max_bounds(h: HWND, l: isize) {
    let (work, screen) = work_area(h);
    let m = &mut *(l as *mut MINMAXINFO);
    m.ptMaxPosition = POINT {
        x: work.left - screen.left,
        y: work.top - screen.top,
    };
    m.ptMaxSize = POINT {
        x: work.right - work.left,
        y: work.bottom - work.top,
    };
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_history() {
        let mut history = History::default();
        history.visit(SETTINGS);
        history.visit(1);
        assert_eq!(history.step(4, true), Some(1));
        assert_eq!(history.step(1, false), Some(4));
        assert_eq!(history.step(4, true), Some(1));
        history.visit(1);
        assert!(!history.enabled(112));
        assert_eq!(history.step(3, true), Some(1));
        assert_eq!(history.step(1, true), Some(SETTINGS));
    }
    #[test]
    fn sections_fit() {
        for (w, h) in [(912, 672), (1024, 685), (WIDTH, HEIGHT), (1920, 1080)] {
            for collapsed in [false, true] {
                let l = Layout::new(w, h, collapsed);
                assert!(l.left >= l.rail + 16 && l.left + BODY < w - 12);
                assert!(l.pins_y() + 40 + 6 * l.rail_step() <= l.footer());
                assert!(l.row_top() + 336 + 43 < h - 10);
            }
        }
    }
}
