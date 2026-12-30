use crate::bar;
use crate::{guard::Guard, typing::*, Engine};
use std::{
    cell::RefCell,
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::UI::Accessibility::*;
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
pub const ACTION: u32 = WM_APP + 5;
const MAGIC: usize = 0x53574152;
// Replay the generated key-downs only into hidden windows owned by this test.
// Never install global hooks or send events to the user's active window.
#[test]
fn native_edit_controls() {
    unsafe {
        let mut engine = Engine::open().unwrap();
        for style in [0, ES_MULTILINE, ES_PASSWORD] {
            let edit = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide("").as_ptr(),
                (style | ES_AUTOHSCROLL) as u32,
                0,
                0,
                900,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null_mut()),
                null_mut(),
            );
            assert!(!edit.is_null());
            assert_eq!(is_password(edit), style == ES_PASSWORD);
            let mut t = Track::default();
            for c in b"teh speling wrld youre wrok " {
                let change = if !is_password(edit) {
                    t.input(
                        &mut engine,
                        &Settings::default(),
                        c.to_ascii_uppercase() as u32,
                        false,
                        false,
                    )
                } else {
                    None
                };
                if let Some(change) = change {
                    for event in events(&change, false, false, false).iter().step_by(2) {
                        let k = event.Anonymous.ki;
                        let ch = if k.wVk == 0 {
                            k.wScan
                        } else {
                            (k.wVk as u8).to_ascii_lowercase() as u16
                        };
                        SendMessageW(edit, WM_CHAR, ch as usize, 1);
                    }
                } else {
                    SendMessageW(edit, WM_CHAR, *c as usize, 1);
                }
            }
            let mut text = [0; 200];
            let n = GetWindowTextW(edit, text.as_mut_ptr(), 200);
            DestroyWindow(edit);
            assert_eq!(
                String::from_utf16_lossy(&text[..n as usize]),
                if style == ES_PASSWORD {
                    "teh speling wrld youre wrok "
                } else {
                    "the spelling world you're work "
                }
            );
        }
    }
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn held(k: i32) -> bool {
    GetAsyncKeyState(k) < 0
}
pub unsafe fn name(hwnd: HWND) -> String {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if p.is_null() {
        return String::new();
    }
    let mut buf = [0; 1024];
    let mut len = 1024;
    let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(p);
    if ok == 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
        .rsplit('\\')
        .next()
        .unwrap_or("")
        .to_lowercase()
}
unsafe fn is_password(h: HWND) -> bool {
    let mut cls = [0; 128];
    let n = GetClassNameW(h, cls.as_mut_ptr(), 128);
    n == 0
        || String::from_utf16_lossy(&cls[..n as usize])
            .to_lowercase()
            .contains("edit")
            && GetWindowLongW(h, GWL_STYLE) & 32 != 0
}
unsafe fn focus(hwnd: HWND) -> HWND {
    let t = GetWindowThreadProcessId(hwnd, null_mut());
    let mut info: GUITHREADINFO = zeroed();
    info.cbSize = size_of::<GUITHREADINFO>() as u32;
    if t == 0 || GetGUIThreadInfo(t, &mut info) == 0 || info.hwndFocus.is_null() {
        return null_mut();
    }
    let layout = GetKeyboardLayout(t) as usize & 0x3ff;
    if layout != 9 {
        return null_mut();
    }
    if is_password(info.hwndFocus) {
        return null_mut();
    }
    info.hwndFocus
}
fn events(edit: &Edit, shift: bool, caps: bool, unicode: bool) -> Vec<INPUT> {
    let mut events = vec![];
    let mut add = |vk: u16, scan: u16| {
        for flag in [0, KEYEVENTF_KEYUP] {
            events.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: scan,
                        dwFlags: flag | if vk == 0 { KEYEVENTF_UNICODE } else { 0 },
                        time: 0,
                        dwExtraInfo: MAGIC,
                    },
                },
            })
        }
    };
    for _ in 0..edit.back {
        add(8, 0)
    }
    for c in edit.text.encode_utf16() {
        let a = c as u8;
        if !unicode
            && c < 128
            && a.is_ascii_alphabetic()
            && a.is_ascii_uppercase() == (shift ^ caps)
        {
            add(a.to_ascii_uppercase() as u16, 0)
        } else if !unicode && c == 32 {
            add(32, 0)
        } else {
            add(0, c)
        }
    }
    if edit.key != 0 {
        add(edit.key as u16, 0)
    }
    events
}
struct Runtime {
    h: HWND,
    k: HHOOK,
    m: HHOOK,
    f: HWINEVENTHOOK,
    guard: Guard,
    anchor: Option<bar::Caret>,
    pending: Option<Vec<String>>,
    app: String,
    last: HWND,
    field: HWND,
    t: Track,
    pub s: Settings,
    pub e: Engine,
    paused: bool,
}
thread_local! {static RT:RefCell<Option<Runtime>>=const{RefCell::new(None)};}
pub fn running() -> bool {
    RT.with(|r| r.borrow().is_some())
}
pub fn preview(s: &str) -> Option<(String, Vec<String>)> {
    RT.with(|cell| {
        let mut slot = cell.try_borrow_mut().ok()?;
        let r = slot.as_mut()?;
        r.e.contractions = r.s.flags[2];
        r.e.emojis = r.s.flags[5];
        Some(r.e.preview(s))
    })
}
pub fn with_engine<T>(f: impl FnOnce(&mut Engine) -> T) -> Option<T> {
    RT.with(|r| Some(f(&mut r.try_borrow_mut().ok()?.as_mut()?.e)))
}
pub fn update(s: Settings, pause: bool) {
    RT.with(|r| {
        if let Some(x) = r.borrow_mut().as_mut() {
            x.e.habits.enabled = s.learn;
            x.s = s;
            x.paused = pause;
            x.reset()
        }
    })
}
pub unsafe fn stop() {
    bar::hide();
    RT.with(|r| {
        if let Some(mut x) = r.borrow_mut().take() {
            UnhookWindowsHookEx(x.k);
            UnhookWindowsHookEx(x.m);
            UnhookWinEvent(x.f);
            x.e.habits.flush();
        }
    })
}
pub unsafe fn start(h: HWND, s: Settings, engine: &mut Option<Engine>) -> Result<(), String> {
    let old = OpenEventW(
        0x100000,
        0,
        wide("Local\\HinglishAutocorrect.Quit.v1").as_ptr(),
    );
    if !old.is_null() {
        CloseHandle(old);
        return Err(
            "The Python version is running. Use its quit.bat first to prevent double corrections."
                .into(),
        );
    }
    if engine.is_none() {
        return Err("Engine unavailable".into());
    }
    let module = GetModuleHandleW(null_mut());
    let k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0);
    let m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0);
    if k.is_null() || m.is_null() {
        UnhookWindowsHookEx(k);
        UnhookWindowsHookEx(m);
        return Err("Windows could not start the input hooks.".into());
    }
    let f = SetWinEventHook(
        EVENT_OBJECT_FOCUS,
        EVENT_OBJECT_FOCUS,
        null_mut(),
        Some(changed),
        0,
        0,
        WINEVENT_SKIPOWNPROCESS,
    );
    if f.is_null() {
        UnhookWindowsHookEx(k);
        UnhookWindowsHookEx(m);
        return Err("Windows could not monitor focus changes.".into());
    }
    RT.with(|r| {
        *r.borrow_mut() = Some(Runtime {
            h,
            k,
            m,
            f,
            guard: Guard::new(),
            anchor: None,
            pending: None,
            app: String::new(),
            last: null_mut(),
            field: null_mut(),
            t: Track::default(),
            s,
            e: engine.take().unwrap(),
            paused: false,
        })
    });
    Ok(())
}
unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    _: u32,
    source: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // A background window refreshing its own controls must not discard the active phrase.
    if !source.is_null() && GetAncestor(source, GA_ROOT) != GetForegroundWindow() {
        return;
    }
    RT.with(|r| {
        if let Ok(mut rt) = r.try_borrow_mut() {
            if let Some(x) = rt.as_mut() {
                x.reset();
                SetTimer(x.h, 1, 45, None);
            }
        }
    })
}
pub unsafe fn warm() {
    RT.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        let Some(r) = slot.as_mut() else { return };
        if r.paused {
            return;
        }
        let w = GetForegroundWindow();
        if w.is_null() || w == r.h {
            r.reset();
            return;
        }
        if r.last != w {
            r.reset();
            r.last = w;
            r.app = name(w)
        }
        if blocked(&r.app) || r.s.off.contains(&r.app) {
            return;
        }
        let f = focus(w);
        if f != r.field {
            r.anchor = None;
            r.field = f;
            r.t.reset(false);
            if !f.is_null() {
                r.guard.refresh()
            }
        }
    });
}

pub const LOCATED: u32 = WM_APP + 30;
fn inside(r: RECT, c: bar::Caret) -> bool {
    c.0 >= r.left && c.0 < r.right && c.1 >= r.top && c.1 < r.bottom
}
unsafe fn valid(w: HWND, c: bar::Caret) -> bool {
    let mut r = zeroed();
    GetWindowRect(w, &mut r) != 0 && inside(r, c)
}
unsafe fn fallback(x: &Runtime) -> Option<bar::Caret> {
    let mut win: RECT = zeroed();
    if GetWindowRect(x.last, &mut win) == 0 {
        return None;
    }
    let mut field = win;
    GetWindowRect(x.field, &mut field);
    let r = x.guard.bounds().unwrap_or(field);
    let mut rc = zeroed();
    let r = if windows_sys::Win32::Graphics::Gdi::IntersectRect(&mut rc, &r, &win) != 0 {
        rc
    } else {
        win
    };
    if let Some(c) = x.anchor.filter(|&c| inside(r, c)) {
        return Some(c);
    }
    let mut pt = zeroed();
    if GetCursorPos(&mut pt) != 0 && inside(r, (pt.x, pt.y, 0)) {
        return Some((pt.x, (pt.y - 10).max(r.top), 20));
    }
    Some((
        r.left + (r.right - r.left) / 2,
        (r.bottom - 32).max(r.top),
        20,
    ))
}
pub unsafe fn resolve(timeout: bool) {
    RT.with(|r| {
        let Ok(mut slot) = r.try_borrow_mut() else {
            return;
        };
        let Some(x) = slot.as_mut() else { return };
        if x.pending.is_none() {
            return;
        }
        let c = x.guard.take().filter(|&p| valid(x.last, p));
        if c.is_none() && !timeout {
            return;
        }
        KillTimer(x.h, 3);
        let items = x.pending.take().unwrap();
        if !x.safe_target() {
            bar::hide();
            return;
        }
        if let Some(p) = c.or_else(|| fallback(x)) {
            x.anchor = Some(p);
            bar::show(p, items)
        }
    })
}
pub unsafe fn offer() {
    RT.with(|r| {
        let Ok(mut slot) = r.try_borrow_mut() else {
            return;
        };
        let Some(x) = slot.as_mut() else { return };
        if !x.safe_target() {
            bar::hide();
            return;
        }
        let items = x.t.choices(&x.e, x.s.flags[5]);
        if !items.is_empty() && x.safe_target() {
            if let Some(c) = bar::native(x.last).filter(|&p| valid(x.last, p)) {
                x.anchor = Some(c);
                bar::show(c, items)
            } else {
                x.pending = Some(items);
                x.guard.locate(x.h as usize);
                SetTimer(x.h, 3, 65, None);
            }
        }
    });
}
pub unsafe fn accept(i: usize) {
    RT.with(|r| {
        if let Ok(mut slot) = r.try_borrow_mut() {
            if let Some(x) = slot.as_mut() {
                x.insert(i);
            }
        }
    })
}
impl Runtime {
    unsafe fn safe_target(&self) -> bool {
        !self.paused
            && self.s.flags[4]
            && !self.field.is_null()
            && self.guard.allowed()
            && !blocked(&self.app)
            && !self.s.off.contains(&self.app)
            && self.last == GetForegroundWindow()
            && focus(self.last) == self.field
            && self.text_field()
    }
    unsafe fn text_field(&self) -> bool {
        self.guard.editable() || {
            let mut info: GUITHREADINFO = zeroed();
            info.cbSize = size_of::<GUITHREADINFO>() as u32;
            GetGUIThreadInfo(GetWindowThreadProcessId(self.last, null_mut()), &mut info) != 0
                && !info.hwndCaret.is_null()
        }
    }
    unsafe fn insert(&mut self, i: usize) -> bool {
        let Some(choice) = bar::current(i) else {
            return false;
        };
        bar::hide();
        if !self.safe_target() || [16, 17, 18, 91, 92].iter().any(|&k| held(k)) {
            return false;
        }
        let selected = self.t.selection(&self.e, &choice);
        let Some(edit) = self.t.complete(&choice) else {
            return false;
        };
        let input = events(
            &edit,
            false,
            GetKeyState(20) & 1 != 0,
            self.s.unicode.contains(&self.app),
        );
        if !self.safe_target() {
            self.reset();
            return false;
        }
        let sent = SendInput(
            input.len() as u32,
            input.as_ptr(),
            size_of::<INPUT>() as i32,
        );
        if sent != input.len() as u32 {
            self.reset();
            PostMessageW(self.h, ACTION, 6, 0);
        } else {
            if let Some(key) = selected {
                self.e.habits.observe(key, 3);
            }
            SetTimer(self.h, 2, 65, None);
        }
        sent > 0
    }

    fn reset(&mut self) {
        bar::hide();
        unsafe {
            KillTimer(self.h, 2);
            KillTimer(self.h, 3);
            self.pending = None;
            self.guard.cancel();
        }
        self.t.reset(false);
        self.anchor = None;
        self.last = null_mut();
        self.field = null_mut()
    }
    unsafe fn key(&mut self, k: u32) -> bool {
        if matches!(k,16..=18|20|91|92|160..=165) {
            return false;
        }
        KillTimer(self.h, 2);
        KillTimer(self.h, 3);
        self.pending = None;
        self.guard.cancel();
        if k == 27 && self.safe_target() && bar::current(0).is_some() {
            bar::hide();
            return true;
        }
        if k == 9 && self.s.flags[6] && self.insert(0) {
            return true;
        }
        bar::hide();
        let (ctrl, alt, shift) = (held(17), held(18), held(16));
        let win = GetForegroundWindow();
        if let Some(a) = self.s.action(k, ctrl, alt, shift) {
            self.reset();
            PostMessageW(self.h, ACTION, a, win as isize);
            return true;
        }
        if self.paused || win.is_null() || win == self.h {
            self.reset();
            return false;
        }
        if ctrl || alt || held(91) || held(92) {
            self.t.reset(!(ctrl && k == 65));
            if matches!(k, 9 | 76 | 84) {
                self.reset();
                SetTimer(self.h, 1, 80, None);
            }
            return false;
        }
        if self.last != win {
            self.app = name(win);
            self.last = win;
            self.field = null_mut();
            self.t.reset(false)
        }
        if blocked(&self.app) || self.s.off.contains(&self.app) {
            return false;
        }
        let f = focus(win);
        if f.is_null() {
            self.reset();
            return false;
        }
        if f != self.field {
            self.anchor = None;
            self.field = f;
            self.t.reset(false);
            self.guard.refresh()
        }
        if !self.guard.allowed() {
            self.t.reset(true);
            if k == 32 || k == 9 || k == 13 {
                self.reset();
                SetTimer(self.h, 1, 45, None);
            }
            return false;
        }
        let caps = GetKeyState(20) & 1 != 0;
        let edit = self.t.input(&mut self.e, &self.s, k, shift, caps);
        if self.s.flags[4] && matches!(k, 8 | 32 | 65..=90) {
            SetTimer(self.h, 2, 24, None);
        }
        let feedback = self.t.feedback.take().filter(|_| {
            self.guard.allowed()
                && self.text_field()
                && GetForegroundWindow() == win
                && focus(win) == f
        });
        if matches!(k, 9 | 13) {
            self.reset();
            SetTimer(self.h, 1, 65, None);
        }
        if let Some(edit) = edit {
            if GetForegroundWindow() != win || focus(win) != f {
                self.reset();
                return false;
            }
            let events = events(&edit, shift, caps, self.s.unicode.contains(&self.app));
            let sent = SendInput(
                events.len() as u32,
                events.as_ptr(),
                size_of::<INPUT>() as i32,
            );
            if sent != events.len() as u32 {
                self.reset();
                PostMessageW(self.h, ACTION, 6, 0);
            } else if let Some((key, score)) = feedback {
                self.e.habits.observe(key, score);
            }
            return sent > 0;
        }
        if let Some((key, score)) = feedback {
            self.e.habits.observe(key, score);
        }
        false
    }
}
unsafe extern "system" fn keyboard(code: i32, msg: usize, l: isize) -> isize {
    if code == 0 && matches!(msg as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
        let data = &*(l as *const KBDLLHOOKSTRUCT);
        if data.dwExtraInfo != MAGIC
            && RT.with(|r| {
                let Ok(mut rt) = r.try_borrow_mut() else {
                    return false;
                };
                let Some(x) = rt.as_mut() else { return false };
                if data.flags & LLKHF_INJECTED != 0 {
                    x.reset();
                    false
                } else {
                    x.key(data.vkCode)
                }
            })
        {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, msg, l)
}
unsafe extern "system" fn mouse(code: i32, msg: usize, l: isize) -> isize {
    if code == 0
        && matches!(
            msg as u32,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL
        )
    {
        if bar::is_bar((*(l as *const MSLLHOOKSTRUCT)).pt) {
            return CallNextHookEx(null_mut(), code, msg, l);
        }
        RT.with(|r| {
            if let Ok(mut rt) = r.try_borrow_mut() {
                if let Some(x) = rt.as_mut() {
                    x.reset();
                    SetTimer(x.h, 1, 60, None);
                }
            }
        })
    }
    CallNextHookEx(null_mut(), code, msg, l)
}
#[test]
fn replacements() {
    assert!(blocked("keepass.exe"));
    let v = events(
        &Edit {
            back: 2,
            text: "he".into(),
            key: 32,
        },
        false,
        false,
        false,
    );
    assert_eq!(v.len(), 10);
    unsafe {
        assert_eq!(v[4].Anonymous.ki.wVk, 72);
        assert_eq!(v[8].Anonymous.ki.wVk, 32)
    }
}
// Exercise the same suggestion pipeline as keyboard() without installing any hooks.
// This opt-in GUI test creates and focuses only its own temporary EDIT control.
#[test]
#[ignore = "needs a foreground Windows session with English keyboard layout"]
fn live_suggestions() {
    unsafe {
        let instance = GetModuleHandleW(null_mut());
        let host = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide("WinCorrect field test").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            120,
            170,
            440,
            170,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide("").as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            30,
            60,
            300,
            28,
            host,
            null_mut(),
            instance,
            null_mut(),
        );
        let controller = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null_mut(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            instance,
            null_mut(),
        );
        assert!(!edit.is_null() && !controller.is_null());
        SetForegroundWindow(host);
        SetFocus(edit);
        assert_eq!(host, GetForegroundWindow());
        assert_eq!(edit, focus(host));
        let mut r = Runtime {
            h: controller,
            k: null_mut(),
            m: null_mut(),
            f: null_mut(),
            guard: Guard::new(),
            anchor: None,
            pending: None,
            app: String::new(),
            last: null_mut(),
            field: null_mut(),
            t: Track::default(),
            s: Settings::default(),
            e: Engine::open().unwrap(),
            paused: false,
        };
        r.s.flags[4] = true;
        RT.with(|slot| *slot.borrow_mut() = Some(r));
        warm();
        let start = std::time::Instant::now();
        while !RT.with(|slot| slot.borrow().as_ref().unwrap().guard.allowed()) {
            let mut msg = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            assert!(
                start.elapsed().as_secs() < 5,
                "UIA didn't approve the test field"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let key = |k| RT.with(|slot| slot.borrow_mut().as_mut().unwrap().key(k));
        for ch in b"HAP" {
            assert_eq!(GetForegroundWindow(), host);
            assert!(!key(*ch as u32));
            SendMessageW(edit, WM_CHAR, ch.to_ascii_lowercase() as usize, 1);
        }
        let c = bar::native(host).unwrap();
        offer();
        let popup = FindWindowW(wide("WinCorrect.Choices.2").as_ptr(), null_mut());
        assert!(IsWindowVisible(popup) != 0 && bar::current(0).is_some());
        let mut rect = zeroed();
        GetWindowRect(popup, &mut rect);
        assert!(rect.bottom <= c.1 && rect.left <= c.0 && rect.right >= c.0);
        assert_eq!(host, GetForegroundWindow());
        assert!(key(27));
        assert_eq!(IsWindowVisible(popup), 0);
        assert!(DestroyCaret() != 0);
        assert!(bar::native(host).is_none());
        offer();
        resolve(true);
        assert!(IsWindowVisible(popup) != 0, "no fallback");
        assert_eq!(GetForegroundWindow(), host);
        bar::hide();
        offer();
        let mut settings = Settings::default();
        settings.flags[4] = false;
        update(settings, false);
        resolve(true);
        offer();
        assert_eq!(IsWindowVisible(popup), 0);
        RT.with(|r| r.borrow_mut().take());
        DestroyWindow(popup);
        DestroyWindow(controller);
        DestroyWindow(host);
    }
}
