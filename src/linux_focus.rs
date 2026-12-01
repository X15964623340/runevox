//! 窗口焦点与指针归位（Linux/X11）
//!
//! miniquad 0.4 在 X11 下既没有焦点事件，也不提供 warp。这里自己开一条 X 连接：
//! 按窗口标题认出自己，轮询 `XGetInputFocus` 判断前台，再用 `XWarpPointer`
//! 每帧把指针拉回窗口中心，视角就能一直转、也不会把指针锁在窗口里。
//!
//! 查不到窗口时 `focused()` 返回 `true`，退化成老行为。

use std::ptr;
use std::time::{Duration, Instant};

use x11_dl::xlib::{Display, Xlib};

pub struct FocusWatch {
    xlib: Xlib,
    display: *mut Display,
    window: Option<u64>,
    title: &'static str,
    tries: u8,
    focused: bool,
    /// 焦点查询要往返一次 X 服务器，节流到 4Hz，别每帧都问
    last_focus: Option<Instant>,
    /// 窗口中心的根坐标，窗口可能被拖动/改变大小，一秒刷一次
    center: Option<(i32, i32, Instant)>,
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
            focused: true,
            last_focus: None,
            center: None,
        };
        watch.window = watch.find();
        Some(watch)
    }

    /// 焦点在本窗口上吗？窗口都认不出来时假定是，保持旧行为。
    pub fn focused(&mut self) -> bool {
        if let Some(t) = self.last_focus {
            if t.elapsed() < Duration::from_millis(250) {
                return self.focused;
            }
        }
        self.last_focus = Some(Instant::now());

        // 窗口刚创建时可能还没挂上标题，前几秒多试几次；之后不再遍历窗口树
        if self.window.is_none() && self.tries < 60 {
            self.tries += 1;
            self.window = self.find();
        }
        let Some(win) = self.window else {
            self.focused = true;
            return true;
        };
        let mut focus = 0u64;
        let mut revert = 0i32;
        unsafe {
            (self.xlib.XGetInputFocus)(self.display, &mut focus, &mut revert);
        }
        self.focused = focus == win;
        self.focused
    }

    /// 把指针拉回窗口中心。窗口中心按根坐标算，且缓存一秒，避免每帧两次往返。
    pub fn warp_to_center(&mut self) {
        let Some(win) = self.window else {
            return;
        };
        let fresh = matches!(self.center, Some((_, _, t)) if t.elapsed() < Duration::from_secs(1));
        if !fresh {
            self.center = self.query_center(win).map(|(x, y)| (x, y, Instant::now()));
        }
        let Some((x, y, _)) = self.center else {
            return;
        };
        unsafe {
            let root = (self.xlib.XDefaultRootWindow)(self.display);
            (self.xlib.XWarpPointer)(self.display, 0, root, 0, 0, 0, 0, x as _, y as _);
            (self.xlib.XFlush)(self.display);
        }
    }

    /// 指针在窗口里的坐标（像素，左上角原点）。指针跑到别的窗口也照样给相对坐标。
    pub fn pointer_pos(&self) -> Option<(f32, f32)> {
        let win = self.window?;
        unsafe {
            let mut root = 0u64;
            let mut child = 0u64;
            let mut root_x = 0i32;
            let mut root_y = 0i32;
            let mut win_x = 0i32;
            let mut win_y = 0i32;
            let mut mask = 0u32;
            let ok = (self.xlib.XQueryPointer)(
                self.display,
                win,
                &mut root,
                &mut child,
                &mut root_x,
                &mut root_y,
                &mut win_x,
                &mut win_y,
                &mut mask,
            );
            if ok == 0 {
                return None;
            }
            Some((win_x as f32, win_y as f32))
        }
    }

    /// 归位之后再把指针真实坐标读回来。
    ///
    /// 缓存里的窗口中心可能已经过期（Hyprland 平铺随时改窗口大小/位置），
    /// 如果按"它一定在中心"当基准，偏差会被每帧当成位移，视角就会自己打转。
    pub fn warp_and_measure(&mut self) -> Option<(f32, f32)> {
        self.warp_to_center();
        unsafe {
            (self.xlib.XSync)(self.display, 0);
        }
        self.pointer_pos()
    }

    fn query_center(&self, win: u64) -> Option<(i32, i32)> {
        unsafe {
            let mut root = 0u64;
            let mut x = 0i32;
            let mut y = 0i32;
            let mut w = 0u32;
            let mut h = 0u32;
            let mut border = 0u32;
            let mut depth = 0u32;
            if (self.xlib.XGetGeometry)(
                self.display,
                win,
                &mut root,
                &mut x,
                &mut y,
                &mut w,
                &mut h,
                &mut border,
                &mut depth,
            ) == 0
            {
                return None;
            }
            let mut abs_x = 0i32;
            let mut abs_y = 0i32;
            let mut child = 0u64;
            if (self.xlib.XTranslateCoordinates)(
                self.display,
                win,
                root,
                0,
                0,
                &mut abs_x,
                &mut abs_y,
                &mut child,
            ) == 0
            {
                return None;
            }
            Some((abs_x + w as i32 / 2, abs_y + h as i32 / 2))
        }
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
