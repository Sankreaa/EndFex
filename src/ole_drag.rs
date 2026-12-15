use std::path::PathBuf;

/// Starts a native Windows OLE file drag-out (`DoDragDrop` with `CF_HDROP`) so files can be
/// dropped onto the Desktop, Explorer, browsers, or other applications.
#[cfg(windows)]
pub fn start_external_file_drag(paths: &[PathBuf]) -> bool {
    if paths.is_empty() {
        return false;
    }
    win_ole::do_drag_drop_files(paths)
}

#[cfg(not(windows))]
pub fn start_external_file_drag(_paths: &[PathBuf]) -> bool {
    false
}

/// Copies `paths` onto the native Windows clipboard (`CF_HDROP`) so they can be pasted into
/// File Explorer, Desktop, or other apps.
#[cfg(windows)]
pub fn set_clipboard_files(paths: &[PathBuf]) -> bool {
    win_ole::set_clipboard_files(paths)
}

#[cfg(not(windows))]
pub fn set_clipboard_files(_paths: &[PathBuf]) -> bool {
    false
}

/// Returns `true` if the Windows clipboard currently holds files (`CF_HDROP`).
#[cfg(windows)]
pub fn has_clipboard_files() -> bool {
    win_ole::has_clipboard_files()
}

#[cfg(not(windows))]
pub fn has_clipboard_files() -> bool {
    false
}

/// Reads file paths from the Windows clipboard (`CF_HDROP`), e.g. copied from File Explorer.
#[cfg(windows)]
pub fn get_clipboard_files() -> Vec<PathBuf> {
    win_ole::get_clipboard_files()
}

#[cfg(not(windows))]
pub fn get_clipboard_files() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(windows)]
pub fn get_clipboard_sequence_number() -> u32 {
    win_ole::get_clipboard_sequence_number()
}

#[cfg(not(windows))]
pub fn get_clipboard_sequence_number() -> u32 {
    0
}

#[cfg(windows)]
mod win_ole {
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::ptr::{copy_nonoverlapping, null_mut};
    use std::sync::atomic::{AtomicU32, Ordering};

    const S_OK: i32 = 0;
    const S_FALSE: i32 = 1;
    const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
    const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
    const DV_E_FORMATETC: i32 = 0x8004_0064_u32 as i32;
    const DRAGDROP_S_DROP: i32 = 0x0004_0100;
    const DRAGDROP_S_CANCEL: i32 = 0x0004_0101;
    const DRAGDROP_S_USEDEFAULTCURSORS: i32 = 0x0004_0102;
    const CF_HDROP: u16 = 15;
    const TYMED_HGLOBAL: u32 = 1;
    const DVASPECT_CONTENT: u32 = 1;
    const DROPEFFECT_COPY: u32 = 1;
    const DROPEFFECT_MOVE: u32 = 2;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const GMEM_ZEROINIT: u32 = 0x0040;
    const MK_LBUTTON: u32 = 0x0001;

    #[repr(C)]
    struct GUID {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_IUNKNOWN: GUID = GUID {
        data1: 0x0000_0000,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_IDATAOBJECT: GUID = GUID {
        data1: 0x0000_010E,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_IDROPSOURCE: GUID = GUID {
        data1: 0x0000_0121,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };

    fn guid_eq(a: &GUID, b: &GUID) -> bool {
        a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
    }

    #[repr(C)]
    struct FORMATETC {
        cf_format: u16,
        ptd: *mut c_void,
        dw_aspect: u32,
        lindex: i32,
        tymed: u32,
    }

    #[repr(C)]
    struct STGMEDIUM {
        tymed: u32,
        hglobal: *mut c_void,
        p_unk_for_release: *mut c_void,
    }

    #[repr(C)]
    struct DROPFILES {
        p_files: u32,
        pt_x: i32,
        pt_y: i32,
        f_nc: i32,
        f_wide: i32,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn OleInitialize(reserved: *mut c_void) -> i32;
        fn OleUninitialize();
        fn DoDragDrop(
            data_obj: *mut c_void,
            drop_src: *mut c_void,
            ok_effects: u32,
            effect: *mut u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(hmem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(hmem: *mut c_void) -> i32;
        fn GlobalFree(hmem: *mut c_void) -> *mut c_void;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, hmem: *mut c_void) -> *mut c_void;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn CloseClipboard() -> i32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardSequenceNumber() -> u32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn DragQueryFileW(hdrop: *mut c_void, i_file: u32, lpsz_file: *mut u16, cch: u32) -> u32;
    }

    #[repr(C)]
    struct IDataObjectVtbl {
        query_interface:
            unsafe extern "system" fn(*mut FileDataObject, *const GUID, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut FileDataObject) -> u32,
        release: unsafe extern "system" fn(*mut FileDataObject) -> u32,
        get_data:
            unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, *mut STGMEDIUM) -> i32,
        get_data_here:
            unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, *mut STGMEDIUM) -> i32,
        query_get_data: unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC) -> i32,
        get_canonical_format_etc:
            unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, *mut FORMATETC) -> i32,
        set_data:
            unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, *mut STGMEDIUM, i32) -> i32,
        enum_format_etc:
            unsafe extern "system" fn(*mut FileDataObject, u32, *mut *mut c_void) -> i32,
        d_advise: unsafe extern "system" fn(
            *mut FileDataObject,
            *const FORMATETC,
            u32,
            *mut c_void,
            *mut u32,
        ) -> i32,
        d_unadvise: unsafe extern "system" fn(*mut FileDataObject, u32) -> i32,
        enum_d_advise: unsafe extern "system" fn(*mut FileDataObject, *mut *mut c_void) -> i32,
    }

    #[repr(C)]
    struct FileDataObject {
        vtbl: *const IDataObjectVtbl,
        ref_count: AtomicU32,
        hdrop_bytes: Vec<u8>,
    }

    static DATA_OBJ_VTBL: IDataObjectVtbl = IDataObjectVtbl {
        query_interface: data_qi,
        add_ref: data_add_ref,
        release: data_release,
        get_data: data_get_data,
        get_data_here: data_not_impl_2,
        query_get_data: data_query_get_data,
        get_canonical_format_etc: data_not_impl_2_fmt,
        set_data: data_not_impl_set,
        enum_format_etc: data_not_impl_enum,
        d_advise: data_not_impl_adv,
        d_unadvise: data_not_impl_unadv,
        enum_d_advise: data_not_impl_enum_adv,
    };

    unsafe extern "system" fn data_qi(
        this: *mut FileDataObject,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> i32 {
        let g = unsafe { &*riid };
        if guid_eq(g, &IID_IUNKNOWN) || guid_eq(g, &IID_IDATAOBJECT) {
            unsafe {
                *ppv = this as *mut c_void;
                data_add_ref(this);
            }
            S_OK
        } else {
            unsafe { *ppv = null_mut() };
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn data_add_ref(this: *mut FileDataObject) -> u32 {
        unsafe { (*this).ref_count.fetch_add(1, Ordering::Relaxed) + 1 }
    }

    unsafe extern "system" fn data_release(this: *mut FileDataObject) -> u32 {
        let prev = unsafe { (*this).ref_count.fetch_sub(1, Ordering::Release) };
        if prev == 1 {
            std::sync::atomic::fence(Ordering::Acquire);
            unsafe { drop(Box::from_raw(this)) };
            0
        } else {
            prev - 1
        }
    }

    fn is_hdrop(fmt: &FORMATETC) -> bool {
        fmt.cf_format == CF_HDROP
            && (fmt.dw_aspect & DVASPECT_CONTENT) != 0
            && (fmt.tymed & TYMED_HGLOBAL) != 0
    }

    unsafe extern "system" fn data_query_get_data(
        _this: *mut FileDataObject,
        fmt: *const FORMATETC,
    ) -> i32 {
        if fmt.is_null() {
            return DV_E_FORMATETC;
        }
        if is_hdrop(unsafe { &*fmt }) {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }

    unsafe extern "system" fn data_get_data(
        this: *mut FileDataObject,
        fmt: *const FORMATETC,
        med: *mut STGMEDIUM,
    ) -> i32 {
        if fmt.is_null() || med.is_null() || !is_hdrop(unsafe { &*fmt }) {
            return DV_E_FORMATETC;
        }
        let bytes = unsafe { &(*this).hdrop_bytes };
        let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len()) };
        if hmem.is_null() {
            return DV_E_FORMATETC;
        }
        let locked = unsafe { GlobalLock(hmem) };
        if locked.is_null() {
            unsafe { GlobalFree(hmem) };
            return DV_E_FORMATETC;
        }
        unsafe {
            copy_nonoverlapping(bytes.as_ptr(), locked as *mut u8, bytes.len());
            GlobalUnlock(hmem);
            *med = STGMEDIUM {
                tymed: TYMED_HGLOBAL,
                hglobal: hmem,
                p_unk_for_release: null_mut(),
            };
        }
        S_OK
    }

    unsafe extern "system" fn data_not_impl_2(
        _this: *mut FileDataObject,
        _a: *const FORMATETC,
        _b: *mut STGMEDIUM,
    ) -> i32 {
        E_NOTIMPL
    }
    unsafe extern "system" fn data_not_impl_2_fmt(
        _this: *mut FileDataObject,
        _a: *const FORMATETC,
        _b: *mut FORMATETC,
    ) -> i32 {
        E_NOTIMPL
    }
    unsafe extern "system" fn data_not_impl_set(
        _this: *mut FileDataObject,
        _a: *const FORMATETC,
        _b: *mut STGMEDIUM,
        _c: i32,
    ) -> i32 {
        E_NOTIMPL
    }
    unsafe extern "system" fn data_not_impl_enum(
        _this: *mut FileDataObject,
        _dir: u32,
        _ppv: *mut *mut c_void,
    ) -> i32 {
        E_NOTIMPL
    }
    unsafe extern "system" fn data_not_impl_adv(
        _this: *mut FileDataObject,
        _a: *const FORMATETC,
        _b: u32,
        _c: *mut c_void,
        _d: *mut u32,
    ) -> i32 {
        E_NOTIMPL
    }
    unsafe extern "system" fn data_not_impl_unadv(_this: *mut FileDataObject, _c: u32) -> i32 {
        E_NOTIMPL
    }
    unsafe extern "system" fn data_not_impl_enum_adv(
        _this: *mut FileDataObject,
        _ppv: *mut *mut c_void,
    ) -> i32 {
        E_NOTIMPL
    }

    #[repr(C)]
    struct IDropSourceVtbl {
        query_interface:
            unsafe extern "system" fn(*mut FileDropSource, *const GUID, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut FileDropSource) -> u32,
        release: unsafe extern "system" fn(*mut FileDropSource) -> u32,
        query_continue_drag: unsafe extern "system" fn(*mut FileDropSource, i32, u32) -> i32,
        give_feedback: unsafe extern "system" fn(*mut FileDropSource, u32) -> i32,
    }

    #[repr(C)]
    struct FileDropSource {
        vtbl: *const IDropSourceVtbl,
        ref_count: AtomicU32,
    }

    static DROP_SRC_VTBL: IDropSourceVtbl = IDropSourceVtbl {
        query_interface: src_qi,
        add_ref: src_add_ref,
        release: src_release,
        query_continue_drag: src_query_continue,
        give_feedback: src_give_feedback,
    };

    unsafe extern "system" fn src_qi(
        this: *mut FileDropSource,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> i32 {
        let g = unsafe { &*riid };
        if guid_eq(g, &IID_IUNKNOWN) || guid_eq(g, &IID_IDROPSOURCE) {
            unsafe {
                *ppv = this as *mut c_void;
                src_add_ref(this);
            }
            S_OK
        } else {
            unsafe { *ppv = null_mut() };
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn src_add_ref(this: *mut FileDropSource) -> u32 {
        unsafe { (*this).ref_count.fetch_add(1, Ordering::Relaxed) + 1 }
    }

    unsafe extern "system" fn src_release(this: *mut FileDropSource) -> u32 {
        let prev = unsafe { (*this).ref_count.fetch_sub(1, Ordering::Release) };
        if prev == 1 {
            std::sync::atomic::fence(Ordering::Acquire);
            unsafe { drop(Box::from_raw(this)) };
            0
        } else {
            prev - 1
        }
    }

    unsafe extern "system" fn src_query_continue(
        _this: *mut FileDropSource,
        escape_pressed: i32,
        key_state: u32,
    ) -> i32 {
        if escape_pressed != 0 {
            DRAGDROP_S_CANCEL
        } else if (key_state & MK_LBUTTON) == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    unsafe extern "system" fn src_give_feedback(_this: *mut FileDropSource, _effect: u32) -> i32 {
        DRAGDROP_S_USEDEFAULTCURSORS
    }

    fn build_dropfiles_bytes(paths: &[PathBuf]) -> Vec<u8> {
        let header_size = std::mem::size_of::<DROPFILES>();
        let mut wide_chars: Vec<u16> = Vec::new();
        for p in paths {
            wide_chars.extend(p.to_string_lossy().encode_utf16());
            wide_chars.push(0);
        }
        wide_chars.push(0);

        let mut buf = Vec::with_capacity(header_size + wide_chars.len() * 2);
        let hdr = DROPFILES {
            p_files: header_size as u32,
            pt_x: 0,
            pt_y: 0,
            f_nc: 0,
            f_wide: 1,
        };
        let hdr_bytes = unsafe {
            std::slice::from_raw_parts(&hdr as *const DROPFILES as *const u8, header_size)
        };
        buf.extend_from_slice(hdr_bytes);
        for w in wide_chars {
            buf.extend_from_slice(&w.to_le_bytes());
        }
        buf
    }

    pub fn do_drag_drop_files(paths: &[PathBuf]) -> bool {
        unsafe {
            let hr = OleInitialize(null_mut());
            let need_uninit = hr == S_OK || hr == S_FALSE;

            let data_obj = Box::into_raw(Box::new(FileDataObject {
                vtbl: &DATA_OBJ_VTBL,
                ref_count: AtomicU32::new(1),
                hdrop_bytes: build_dropfiles_bytes(paths),
            }));
            let drop_src = Box::into_raw(Box::new(FileDropSource {
                vtbl: &DROP_SRC_VTBL,
                ref_count: AtomicU32::new(1),
            }));

            let mut effect = 0u32;
            let res = DoDragDrop(
                data_obj as *mut c_void,
                drop_src as *mut c_void,
                DROPEFFECT_COPY | DROPEFFECT_MOVE,
                &mut effect,
            );

            data_release(data_obj);
            src_release(drop_src);
            if need_uninit {
                OleUninitialize();
            }
            res == DRAGDROP_S_DROP
        }
    }

    pub fn get_clipboard_sequence_number() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    pub fn has_clipboard_files() -> bool {
        unsafe { IsClipboardFormatAvailable(CF_HDROP as u32) != 0 }
    }

    pub fn set_clipboard_files(paths: &[PathBuf]) -> bool {
        if paths.is_empty() {
            return false;
        }
        let bytes = build_dropfiles_bytes(paths);
        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len());
            if hmem.is_null() {
                return false;
            }
            let ptr = GlobalLock(hmem);
            if ptr.is_null() {
                GlobalFree(hmem);
                return false;
            }
            copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
            GlobalUnlock(hmem);
            if OpenClipboard(null_mut()) == 0 {
                GlobalFree(hmem);
                return false;
            }
            EmptyClipboard();
            let ok = !SetClipboardData(CF_HDROP as u32, hmem).is_null();
            CloseClipboard();
            if !ok {
                GlobalFree(hmem);
            }
            ok
        }
    }

    pub fn get_clipboard_files() -> Vec<PathBuf> {
        let mut out = Vec::new();
        unsafe {
            if IsClipboardFormatAvailable(CF_HDROP as u32) == 0 || OpenClipboard(null_mut()) == 0 {
                return out;
            }
            let hdrop = GetClipboardData(CF_HDROP as u32);
            if !hdrop.is_null() {
                let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, null_mut(), 0);
                for idx in 0..count {
                    let len = DragQueryFileW(hdrop, idx, null_mut(), 0);
                    if len > 0 {
                        let mut buf = vec![0u16; len as usize + 1];
                        let copied = DragQueryFileW(hdrop, idx, buf.as_mut_ptr(), len + 1);
                        if copied > 0 {
                            out.push(PathBuf::from(String::from_utf16_lossy(
                                &buf[..copied as usize],
                            )));
                        }
                    }
                }
            }
            CloseClipboard();
        }
        out
    }
}
