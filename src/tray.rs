use crossbeam_channel::{Receiver, unbounded};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    ShowWindow,
    ExitApp,
}

pub struct SystemTray {
    rx: Receiver<TrayEvent>,
    #[cfg(windows)]
    hwnd_raw: std::sync::Arc<std::sync::atomic::AtomicIsize>,
}

impl SystemTray {
    pub fn spawn(ctx: eframe::egui::Context) -> Self {
        let (tx, rx) = unbounded();
        #[cfg(windows)]
        let hwnd_raw = std::sync::Arc::new(std::sync::atomic::AtomicIsize::new(0));
        #[cfg(windows)]
        {
            let hwnd_clone = std::sync::Arc::clone(&hwnd_raw);
            std::thread::spawn(move || {
                win_tray::run_tray_loop(tx, ctx, hwnd_clone);
            });
        }
        #[cfg(not(windows))]
        {
            let _ = (tx, ctx);
        }
        Self {
            rx,
            #[cfg(windows)]
            hwnd_raw,
        }
    }

    pub fn try_recv(&self) -> Option<TrayEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for SystemTray {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let raw = self.hwnd_raw.load(std::sync::atomic::Ordering::Relaxed);
            if raw != 0 {
                win_tray::post_close(raw);
            }
        }
    }
}

#[cfg(windows)]
mod win_tray {
    use super::TrayEvent;
    use crossbeam_channel::Sender;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicIsize, Ordering};

    type HWND = *mut c_void;
    type HICON = *mut c_void;
    type HMENU = *mut c_void;
    type HINSTANCE = *mut c_void;

    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_COMMAND: u32 = 0x0111;
    const WM_APP: u32 = 0x8000;
    const WM_TRAYICON: u32 = WM_APP + 1;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const MF_STRING: u32 = 0x0000_0000;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const ID_TRAY_OPEN: usize = 1001;
    const ID_TRAY_EXIT: usize = 1002;
    const IDI_APPLICATION: usize = 32512;

    #[repr(C)]
    struct WNDCLASSW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(HWND, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: HINSTANCE,
        h_icon: HICON,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct MSG {
        hwnd: HWND,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt_x: i32,
        pt_y: i32,
    }

    #[repr(C)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct NOTIFYICONDATAW {
        cb_size: u32,
        hwnd: HWND,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: HICON,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: [u8; 16],
        h_balloon_icon: HICON,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(wc: *const WNDCLASSW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: HWND,
            menu: HMENU,
            inst: HINSTANCE,
            param: *mut c_void,
        ) -> HWND;
        fn DefWindowProcW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
        fn DestroyWindow(hwnd: HWND) -> i32;
        fn PostMessageW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> i32;
        fn PostQuitMessage(code: i32);
        fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const MSG) -> i32;
        fn DispatchMessageW(msg: *const MSG) -> isize;
        fn LoadIconW(inst: HINSTANCE, name: *const u16) -> HICON;
        fn CreatePopupMenu() -> HMENU;
        fn AppendMenuW(menu: HMENU, flags: u32, id: usize, text: *const u16) -> i32;
        fn TrackPopupMenu(
            menu: HMENU,
            flags: u32,
            x: i32,
            y: i32,
            reserved: i32,
            hwnd: HWND,
            rect: *const c_void,
        ) -> i32;
        fn DestroyMenu(menu: HMENU) -> i32;
        fn GetCursorPos(pt: *mut POINT) -> i32;
        fn SetForegroundWindow(hwnd: HWND) -> i32;
        fn SetWindowLongPtrW(hwnd: HWND, index: i32, new_val: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NOTIFYICONDATAW) -> i32;
        fn ExtractIconW(inst: HINSTANCE, exe_path: *const u16, icon_idx: u32) -> HICON;
    }

    struct TrayState {
        tx: Sender<TrayEvent>,
        ctx: eframe::egui::Context,
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn post_close(raw: isize) {
        unsafe {
            PostMessageW(raw as HWND, WM_CLOSE, 0, 0);
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wp: usize,
        lp: isize,
    ) -> isize {
        const GWLP_USERDATA: i32 = -21;
        let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const TrayState;

        match msg {
            WM_TRAYICON => {
                let ev = (lp as u32) & 0xFFFF;
                if ev == WM_LBUTTONDBLCLK {
                    if !state_ptr.is_null() {
                        let st = unsafe { &*state_ptr };
                        let _ = st.tx.send(TrayEvent::ShowWindow);
                        st.ctx.request_repaint();
                    }
                } else if ev == WM_RBUTTONUP {
                    let menu = unsafe { CreatePopupMenu() };
                    if !menu.is_null() {
                        let open_w = to_wide("Open Endfex");
                        let exit_w = to_wide("Exit");
                        unsafe {
                            AppendMenuW(menu, MF_STRING, ID_TRAY_OPEN, open_w.as_ptr());
                            AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, exit_w.as_ptr());
                            let mut pt = POINT { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null());
                            DestroyMenu(menu);
                        }
                    }
                }
                0
            }
            WM_COMMAND => {
                let cmd_id = wp & 0xFFFF;
                if !state_ptr.is_null() {
                    let st = unsafe { &*state_ptr };
                    if cmd_id == ID_TRAY_OPEN {
                        let _ = st.tx.send(TrayEvent::ShowWindow);
                        st.ctx.request_repaint();
                    } else if cmd_id == ID_TRAY_EXIT {
                        let _ = st.tx.send(TrayEvent::ExitApp);
                        st.ctx.request_repaint();
                    }
                }
                0
            }
            WM_CLOSE => {
                unsafe { DestroyWindow(hwnd) };
                0
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }

    pub fn run_tray_loop(
        tx: Sender<TrayEvent>,
        ctx: eframe::egui::Context,
        hwnd_out: Arc<AtomicIsize>,
    ) {
        unsafe {
            let hinst = GetModuleHandleW(null());
            let cls_name = to_wide("EndfexTrayHiddenWnd");
            let wc = WNDCLASSW {
                style: 0,
                lpfn_wnd_proc: wnd_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: hinst,
                h_icon: null_mut(),
                h_cursor: null_mut(),
                hbr_background: null_mut(),
                lpsz_menu_name: null(),
                lpsz_class_name: cls_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                0,
                cls_name.as_ptr(),
                cls_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                hinst,
                null_mut(),
            );
            if hwnd.is_null() {
                return;
            }
            hwnd_out.store(hwnd as isize, Ordering::Relaxed);

            let state = Box::into_raw(Box::new(TrayState { tx, ctx }));
            SetWindowLongPtrW(hwnd, -21, state as isize);

            let mut icon = std::env::current_exe()
                .ok()
                .map(|p| {
                    let w = to_wide(&p.to_string_lossy());
                    ExtractIconW(hinst, w.as_ptr(), 0)
                })
                .filter(|&h| !h.is_null() && (h as usize) > 1)
                .unwrap_or_else(|| LoadIconW(null_mut(), IDI_APPLICATION as *const u16));

            if icon.is_null() {
                icon = LoadIconW(null_mut(), IDI_APPLICATION as *const u16);
            }

            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hwnd = hwnd;
            nid.u_id = 1;
            nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.u_callback_message = WM_TRAYICON;
            nid.h_icon = icon;
            let tip: Vec<u16> = "Endfex (Auto-Sort Downloads)".encode_utf16().collect();
            for (i, ch) in tip.iter().take(127).enumerate() {
                nid.sz_tip[i] = *ch;
            }

            Shell_NotifyIconW(NIM_ADD, &nid);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            Shell_NotifyIconW(NIM_DELETE, &nid);
            drop(Box::from_raw(state));
        }
    }
}
