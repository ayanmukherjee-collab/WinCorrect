use std::sync::Mutex;
// UI Automation calls can block. Keep them off the low-level keyboard callback.
// The worker receives only a generation number, never keystrokes or field contents.
use std::{
    ffi::c_void,
    ptr::null_mut,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc,
    },
};
use windows_sys::{core::GUID, Win32::System::Com::*};
type Obj = *mut c_void;
unsafe fn slot(obj: Obj, i: usize) -> Obj {
    *(*(obj as *mut *mut Obj)).add(i)
}
pub struct Guard {
    bounds: Arc<Mutex<Option<(u64, windows_sys::Win32::Foundation::RECT)>>>,
    editable: Arc<AtomicU64>,
    request: mpsc::Sender<(u64, usize, u64)>,
    located: Arc<Mutex<Option<(u64, crate::bar::Caret)>>>,
    serial: u64,
    approved: Arc<AtomicU64>,
    generation: u64,
}
impl Guard {
    pub fn new() -> Self {
        let (request, rx) = mpsc::channel::<(u64, usize, u64)>();
        let approved = Arc::new(AtomicU64::new(0));
        let out = approved.clone();
        let located = Arc::new(Mutex::new(None));
        let result = located.clone();
        let editable = Arc::new(AtomicU64::new(0));
        let valid = editable.clone();
        let bounds = Arc::new(Mutex::new(None));
        let field = bounds.clone();
        std::thread::spawn(move || unsafe {
            let Ok(first) = rx.recv() else { return };
            if CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32) < 0 {
                return;
            }
            let mut cli = null_mut();
            if CoCreateInstance(
                &GUID::from_u128(0xff48dba4_60ef_4201_aa87_54103eef594e),
                null_mut(),
                CLSCTX_INPROC_SERVER,
                &GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee),
                &mut cli,
            ) >= 0
                && !cli.is_null()
            {
                // IUIAutomation::GetFocusedElement, IUIAutomationElement::get_CurrentIsPassword, IUnknown::Release.
                let focus: unsafe extern "system" fn(Obj, *mut Obj) -> i32 =
                    std::mem::transmute(slot(cli, 8));
                let release = |o| {
                    let f: unsafe extern "system" fn(Obj) -> u32 = std::mem::transmute(slot(o, 2));
                    f(o);
                };
                let mut pending = Some(first);
                while let Some(mut req) = pending.take().or_else(|| rx.recv().ok()) {
                    while let Ok(g) = rx.try_recv() {
                        req = g
                    }
                    let (gen, hw, id) = req;
                    let mut el = null_mut();
                    if focus(cli, &mut el) >= 0 && !el.is_null() {
                        let flag: unsafe extern "system" fn(Obj, *mut i32) -> i32 =
                            std::mem::transmute(slot(el, 35));
                        let mut pw = 1;
                        if flag(el, &mut pw) >= 0 && pw == 0 {
                            // Only show the bar in accessible text controls or windows with a real caret.
                            let kind: unsafe extern "system" fn(Obj, *mut i32) -> i32 =
                                std::mem::transmute(slot(el, 21));
                            let mut role = 0;
                            // Custom web editors may expose a text pattern instead of an Edit role.
                            if kind(el, &mut role) >= 0
                                && (matches!(role, 50003 | 50004 | 50030)
                                    || matches!(role, 50025 | 50033) && text_pattern(el).is_some())
                            {
                                let rect: unsafe extern "system" fn(
                                    Obj,
                                    *mut windows_sys::Win32::Foundation::RECT,
                                )
                                    -> i32 = std::mem::transmute(slot(el, 43));
                                let mut rc = std::mem::zeroed();
                                if rect(el, &mut rc) >= 0 {
                                    if let Ok(mut slot) = field.lock() {
                                        *slot = Some((gen, rc));
                                    }
                                }
                                valid.store(gen, Ordering::Release);
                            }
                            out.store(gen, Ordering::Release);
                            if hw != 0 {
                                if let Some(point) = location(el) {
                                    if let Ok(mut out) = result.lock() {
                                        *out = Some((id, point));
                                    }
                                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                                        hw as _,
                                        crate::input::LOCATED,
                                        0,
                                        0,
                                    );
                                }
                            }
                        } else {
                            out.store(0, Ordering::Release);
                            valid.store(0, Ordering::Release);
                        }
                        release(el);
                    }
                }
                release(cli);
            }
            CoUninitialize();
        });
        Self {
            request,
            approved,
            generation: 1,
            located,
            serial: 0,
            editable,
            bounds,
        }
    }
    pub fn refresh(&mut self) {
        self.cancel();
        self.generation += 1;
        let _ = self.request.send((self.generation, 0, 0));
    }
    pub fn cancel(&mut self) {
        self.serial = self.serial.wrapping_add(1)
    }
    pub fn locate(&mut self, hw: usize) {
        self.cancel();
        let _ = self.request.send((self.generation, hw, self.serial));
    }
    pub fn take(&self) -> Option<crate::bar::Caret> {
        let (id, point) = self.located.lock().ok()?.take()?;
        (self.serial == id).then_some(point)
    }
    pub fn bounds(&self) -> Option<windows_sys::Win32::Foundation::RECT> {
        let (gen, r) = (*self.bounds.lock().ok()?)?;
        (gen == self.generation).then_some(r)
    }
    pub fn editable(&self) -> bool {
        self.editable.load(Ordering::Acquire) == self.generation
    }
    pub fn allowed(&self) -> bool {
        self.approved.load(Ordering::Acquire) == self.generation
    }
}
// Read only the caret geometry. No calls to GetText or the value pattern.
#[link(name = "oleaut32")]
extern "system" {
    fn SafeArrayDestroy(a: Obj) -> i32;
    fn SafeArrayGetDim(a: Obj) -> u32;
    fn SafeArrayGetLBound(a: Obj, dim: u32, lower: *mut i32) -> i32;
    fn SafeArrayGetUBound(a: Obj, dim: u32, upper: *mut i32) -> i32;
    fn SafeArrayGetElemsize(a: Obj) -> u32;
    fn SafeArrayAccessData(a: Obj, data: *mut Obj) -> i32;
    fn SafeArrayUnaccessData(a: Obj) -> i32;
}
struct Com(Obj);
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            let f: unsafe extern "system" fn(Obj) -> u32 = std::mem::transmute(slot(self.0, 2));
            f(self.0);
        }
    }
}
unsafe fn pattern_as(el: Obj, id: i32, iid: u128) -> Option<Com> {
    let pattern: unsafe extern "system" fn(Obj, i32, *const GUID, *mut Obj) -> i32 =
        std::mem::transmute(slot(el, 14));
    let mut ptr = null_mut();
    if pattern(el, id, &GUID::from_u128(iid), &mut ptr) < 0 || ptr.is_null() {
        None
    } else {
        Some(Com(ptr))
    }
}
unsafe fn text_pattern(el: Obj) -> Option<Com> {
    pattern_as(el, 10014, 0x32eba289_3583_42c9_9c59_3b6d9a1e9b6a)
}
unsafe fn location(el: Obj) -> Option<crate::bar::Caret> {
    if let Some(text) = pattern_as(el, 10024, 0x506a921a_fcc9_409f_b23b_37eb74106872) {
        let range: unsafe extern "system" fn(Obj, *mut i32, *mut Obj) -> i32 =
            std::mem::transmute(slot(text.0, 10));
        let mut r = null_mut();
        let mut active = 0;
        if range(text.0, &mut active, &mut r) >= 0 && !r.is_null() {
            let caret = Com(r);
            if active != 0 {
                if let Some(pos) = geometry(caret) {
                    return Some(pos);
                }
            }
        }
    }
    // Older UIA providers expose a collapsed selection but no GetCaretRange.
    let text = text_pattern(el)?;
    let selection: unsafe extern "system" fn(Obj, *mut Obj) -> i32 =
        std::mem::transmute(slot(text.0, 5));
    let mut ptr = null_mut();
    if selection(text.0, &mut ptr) < 0 || ptr.is_null() {
        return None;
    }
    let ranges = Com(ptr);
    let item: unsafe extern "system" fn(Obj, i32, *mut Obj) -> i32 =
        std::mem::transmute(slot(ranges.0, 4));
    ptr = null_mut();
    if item(ranges.0, 0, &mut ptr) < 0 || ptr.is_null() {
        return None;
    }
    geometry(Com(ptr))
}
unsafe fn geometry(caret: Com) -> Option<crate::bar::Caret> {
    let bounds: unsafe extern "system" fn(Obj, *mut Obj) -> i32 =
        std::mem::transmute(slot(caret.0, 10));
    let mut array = null_mut();
    if bounds(caret.0, &mut array) < 0 || array.is_null() {
        return None;
    }
    let (mut lo, mut hi) = (0, 0);
    let mut bytes = null_mut();
    let mut result = None;
    if SafeArrayGetDim(array) == 1
        && SafeArrayGetElemsize(array) == 8
        && SafeArrayGetLBound(array, 1, &mut lo) >= 0
        && SafeArrayGetUBound(array, 1, &mut hi) >= 0
        && hi as i64 - lo as i64 >= 3
        && SafeArrayAccessData(array, &mut bytes) >= 0
    {
        if !bytes.is_null() {
            let v = std::slice::from_raw_parts(bytes as *const f64, 4);
            if v.iter().all(|n| n.is_finite() && n.abs() < 100000.) && v[3] > 0. && v[3] < 256. {
                result = Some((
                    v[0].round() as i32,
                    v[1].round() as i32,
                    v[3].round() as i32,
                ))
            }
        }
        SafeArrayUnaccessData(array);
    }
    SafeArrayDestroy(array);
    result
}
