//! 窗口焦点探测（Linux/X11）
//!
//! miniquad 0.4 在 X11 下没有焦点事件，pointer grab 也不会在窗口失焦时自动松开。
//! 如果一直抓着，Alt-Tab 之后指针就被关在窗口里出不来了。
//!
//! 这里自己开一条 X 连接，按窗口标题认出自己，再轮询 `XGetInputFocus`：
//! 焦点不在游戏上就放开鼠标，回来再抓。查不到窗口时返回 `true`，退化成"一直抓"。

use std::ptr;

use x11_dl::xlib::{Display, Xlib};

pub struct FocusWatch {
    xlib: Xlib,
    display: *mut Display,
    window: Option<u64>,
    title: &'static str,
    tries: u8,
}

impl FocusWatch {
    pub fn new(title: &'static str) -> Option<FocusWatch> {
        let xlib = Xlib::open().ok()?;
        let display = unsafe { (xlib.XOpenDisplay)(ptr::null()) };
        if display.is_null() {
            return None;
        }
        let mut watch = FocusWatch {
            xlib,
            display,
            window: None,
            title,
            tries: 0,
        };
        watch.window = watch.find();
        Some(watch)
    }

    /// 焦点在本窗口上吗？窗口都认不出来时假定是，保持旧行为。
    pub fn focused(&mut self) -> bool {
        // 窗口刚创建时可能还没挂上标题，前几秒多试几次；之后不再每帧遍历窗口树
        if self.window.is_none() && self.tries < 60 {
            self.tries += 1;
            self.window = self.find();
        }
        let Some(win) = self.window else {
            return true;
        };
        let mut focus = 0u64;
        let mut revert = 0i32;
        unsafe {
            (self.xlib.XGetInputFocus)(self.display, &mut focus, &mut revert);
        }
        focus == win
    }

    fn find(&self) -> Option<u64> {
        unsafe {
            let root = (self.xlib.XDefaultRootWindow)(self.display);
            self.walk(root, 0)
        }
    }

    /// WM 会把窗口重新挂到 frame 下面，所以得往下找几层
    unsafe fn walk(&self, win: u64, depth: u8) -> Option<u64> {
        if self.title_of(win).is_some_and(|t| t.contains(self.title)) {
            return Some(win);
        }
        if depth >= 3 {
            return None;
        }

        let mut root = 0u64;
        let mut parent = 0u64;
        let mut kids: *mut u64 = ptr::null_mut();
        let mut count = 0u32;
        if (self.xlib.XQueryTree)(
            self.display,
            win,
            &mut root,
            &mut parent,
            &mut kids,
            &mut count,
        ) == 0
        {
            return None;
        }

        let mut found = None;
        for i in 0..count as usize {
            if let Some(w) = self.walk(*kids.add(i), depth + 1) {
                found = Some(w);
                break;
            }
        }
        if !kids.is_null() {
            (self.xlib.XFree)(kids as *mut _);
        }
        found
    }

    unsafe fn title_of(&self, win: u64) -> Option<String> {
        let atom = (self.xlib.XInternAtom)(self.display, b"_NET_WM_NAME\0".as_ptr() as *const _, 0);
        let utf8 = (self.xlib.XInternAtom)(self.display, b"UTF8_STRING\0".as_ptr() as *const _, 0);
        let mut kind = 0u64;
        let mut format = 0i32;
        let mut items = 0u64;
        let mut rest = 0u64;
        let mut data: *mut u8 = ptr::null_mut();
        let status = (self.xlib.XGetWindowProperty)(
            self.display,
            win,
            atom,
            0,
            256,
            0,
            utf8,
            &mut kind,
            &mut format,
            &mut items,
            &mut rest,
            &mut data,
        );
        if status != 0 || data.is_null() {
            return None;
        }
        let len = (items * format as u64 / 8) as usize;
        let title = String::from_utf8_lossy(std::slice::from_raw_parts(data, len)).into_owned();
        (self.xlib.XFree)(data as *mut _);
        Some(title)
    }
}

impl Drop for FocusWatch {
    fn drop(&mut self) {
        unsafe {
            (self.xlib.XCloseDisplay)(self.display);
        }
    }
}
