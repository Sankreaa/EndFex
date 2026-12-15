use crate::fs_ops::classify_path;
use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use image::imageops::FilterType;
use std::fs;
use std::path::{Path, PathBuf};

pub struct ThumbResult {
    pub path: PathBuf,
    pub rgba: Option<(usize, usize, Vec<u8>)>,
}

pub struct ThumbnailLoader {
    tx: Sender<PathBuf>,
    rx: Receiver<ThumbResult>,
}

impl ThumbnailLoader {
    pub fn spawn(ctx: eframe::egui::Context) -> Self {
        let (tx, req_rx) = bounded::<PathBuf>(256);
        let (res_tx, rx) = unbounded::<ThumbResult>();

        std::thread::spawn(move || {
            #[cfg(windows)]
            let _com = win_thumb::ComStaGuard::new();

            while let Ok(path) = req_rx.recv() {
                let rgba = load_thumbnail_rgba(&path, 160);
                let _ = res_tx.send(ThumbResult { path, rgba });
                ctx.request_repaint();
            }
        });

        Self { tx, rx }
    }

    pub fn request(&self, path: PathBuf) -> bool {
        self.tx.try_send(path).is_ok()
    }

    pub fn try_recv(&self) -> Option<ThumbResult> {
        self.rx.try_recv().ok()
    }
}

/// Extracts a thumbnail RGBA image for any file that has an image or Windows Shell thumbnail.
pub fn load_thumbnail_rgba(path: &Path, target_px: u32) -> Option<(usize, usize, Vec<u8>)> {
    if path.is_dir() || !path.is_file() {
        return None;
    }

    if let Some(cached) = read_disk_thumb_cache(path, target_px) {
        return Some(cached);
    }

    #[cfg(windows)]
    if let Some(res) = win_thumb::extract_shell_thumbnail(path, target_px) {
        write_disk_thumb_cache(path, target_px, &res.0, &res.1, &res.2);
        return Some(res);
    }

    // Fallback to `image` crate for standard image formats (e.g. WebP/GIF/non-Windows).
    if classify_path(path, false).is_image_previewable() {
        if let Ok(meta) = fs::metadata(path)
            && meta.len() > 25 * 1024 * 1024
        {
            return None;
        }
        let img = image::open(path).ok()?;
        let thumb = if img.width() > target_px || img.height() > target_px {
            img.resize(target_px, target_px, FilterType::Triangle)
        } else {
            img
        };
        let rgba_img = thumb.to_rgba8();
        let (w, h) = rgba_img.dimensions();
        let res = (w as usize, h as usize, rgba_img.into_raw());
        write_disk_thumb_cache(path, target_px, &res.0, &res.1, &res.2);
        return Some(res);
    }

    None
}

fn thumb_cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("endfex").join("thumbs"))
}

pub fn clear_disk_thumb_cache() -> usize {
    let Some(dir) = thumb_cache_dir() else {
        return 0;
    };
    let Ok(read) = fs::read_dir(&dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in read.flatten() {
        if fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

fn thumb_cache_file(path: &Path, target_px: u32) -> Option<PathBuf> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = format!("{}|{}|{}|{}", path.to_string_lossy(), meta.len(), mtime, target_px);
    let hash = blake3::hash(key.as_bytes()).to_hex().to_string();
    thumb_cache_dir().map(|d| d.join(format!("{hash}.bin")))
}

fn read_disk_thumb_cache(path: &Path, target_px: u32) -> Option<(usize, usize, Vec<u8>)> {
    let cache_path = thumb_cache_file(path, target_px)?;
    let bytes = fs::read(cache_path).ok()?;
    if bytes.len() < 8 {
        return None;
    }
    let w = u32::from_le_bytes(bytes[0..4].try_into().ok()?) as usize;
    let h = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    let expected = w.checked_mul(h)?.checked_mul(4)?;
    if bytes.len() != 8 + expected {
        return None;
    }
    Some((w, h, bytes[8..].to_vec()))
}

fn write_disk_thumb_cache(path: &Path, target_px: u32, w: &usize, h: &usize, rgba: &[u8]) {
    let Some(cache_path) = thumb_cache_file(path, target_px) else {
        return;
    };
    if let Some(parent) = cache_path.parent() {
        let _ = fs::create_dir_all(parent);
        prune_disk_thumb_cache(parent);
    }
    let mut out = Vec::with_capacity(8 + rgba.len());
    out.extend_from_slice(&(*w as u32).to_le_bytes());
    out.extend_from_slice(&(*h as u32).to_le_bytes());
    out.extend_from_slice(rgba);
    let _ = fs::write(cache_path, out);
}

fn prune_disk_thumb_cache(dir: &Path) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static WRITES: AtomicU32 = AtomicU32::new(0);
    // Check at most once every 32 writes so normal caching has zero directory-scan overhead.
    if !WRITES.fetch_add(1, Ordering::Relaxed).is_multiple_of(32) {
        return;
    }
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = read
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let m = e.metadata().ok()?.modified().ok()?;
            Some((m, p))
        })
        .collect();
    if files.len() <= 500 {
        return;
    }
    files.sort_by_key(|(t, _)| *t);
    let remove_count = files.len().saturating_sub(350);
    for (_, p) in files.into_iter().take(remove_count) {
        let _ = fs::remove_file(p);
    }
}

#[cfg(windows)]
mod win_thumb {
    use std::ffi::c_void;
    use std::path::Path;
    use std::ptr::{null, null_mut};

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const S_OK: i32 = 0;
    const S_FALSE: i32 = 1;
    const SIIGBF_BIGGERSIZEOK: u32 = 0x01;
    const SIIGBF_ICONONLY: u32 = 0x04;
    const SIIGBF_THUMBNAILONLY: u32 = 0x08;
    const BI_RGB: u32 = 0;
    const DIB_RGB_COLORS: u32 = 0;

    #[repr(C)]
    struct GUID {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    // {BCC18B79-BA16-442F-80C4-8A59C30C463B}
    const IID_ISHELLITEMIMAGEFACTORY: GUID = GUID {
        data1: 0xBCC18B79,
        data2: 0xBA16,
        data3: 0x442F,
        data4: [0x80, 0xC4, 0x8A, 0x59, 0xC3, 0x0C, 0x46, 0x3B],
    };

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SIZE {
        cx: i32,
        cy: i32,
    }

    #[repr(C)]
    struct IShellItemImageFactoryVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_image: unsafe extern "system" fn(*mut c_void, SIZE, u32, *mut *mut c_void) -> i32,
    }

    #[repr(C)]
    struct BITMAP {
        bm_type: i32,
        bm_width: i32,
        bm_height: i32,
        bm_width_bytes: i32,
        bm_planes: u16,
        bm_bits_pixel: u16,
        bm_bits: *mut c_void,
    }

    #[repr(C)]
    struct BITMAPINFOHEADER {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BITMAPINFO {
        bmi_header: BITMAPINFOHEADER,
        bmi_colors: [u32; 1],
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> i32;
        fn CoUninitialize();
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHCreateItemFromParsingName(
            path: *const u16,
            pbc: *mut c_void,
            riid: *const GUID,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetObjectW(h: *mut c_void, c: i32, pv: *mut c_void) -> i32;
        fn GetDIBits(
            hdc: *mut c_void,
            hbm: *mut c_void,
            start: u32,
            lines: u32,
            bits: *mut c_void,
            lpbmi: *mut c_void,
            usage: u32,
        ) -> i32;
        fn DeleteObject(ho: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    }

    pub struct ComStaGuard(bool);

    impl ComStaGuard {
        pub fn new() -> Self {
            let hr = unsafe { CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED) };
            Self(hr == S_OK || hr == S_FALSE)
        }
    }

    impl Drop for ComStaGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    struct ComFactory(*mut c_void);

    impl Drop for ComFactory {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let vtbl = *(self.0 as *const *const IShellItemImageFactoryVtbl);
                    ((*vtbl).release)(self.0);
                }
            }
        }
    }

    struct BitmapGuard(*mut c_void);

    impl Drop for BitmapGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteObject(self.0);
                }
            }
        }
    }

    struct DcGuard(*mut c_void);

    impl Drop for DcGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    ReleaseDC(null_mut(), self.0);
                }
            }
        }
    }

    pub fn extract_shell_thumbnail(path: &Path, target_px: u32) -> Option<(usize, usize, Vec<u8>)> {
        let _com = ComStaGuard::new();
        let wide: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        let mut factory_ptr: *mut c_void = null_mut();
        let hr = unsafe {
            SHCreateItemFromParsingName(
                wide.as_ptr(),
                null_mut(),
                &IID_ISHELLITEMIMAGEFACTORY,
                &mut factory_ptr,
            )
        };
        if hr != S_OK || factory_ptr.is_null() {
            return None;
        }
        let factory = ComFactory(factory_ptr);

        let mut hbm: *mut c_void = null_mut();
        let size = SIZE {
            cx: target_px as i32,
            cy: target_px as i32,
        };
        let is_app_icon_ext = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("lnk"));

        let mut hr = unsafe {
            let vtbl = *(factory.0 as *const *const IShellItemImageFactoryVtbl);
            ((*vtbl).get_image)(
                factory.0,
                size,
                SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK,
                &mut hbm,
            )
        };
        if (hr != S_OK || hbm.is_null()) && is_app_icon_ext {
            hr = unsafe {
                let vtbl = *(factory.0 as *const *const IShellItemImageFactoryVtbl);
                ((*vtbl).get_image)(
                    factory.0,
                    size,
                    SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
                    &mut hbm,
                )
            };
        }
        if hr != S_OK || hbm.is_null() {
            return None;
        }
        let _bm_guard = BitmapGuard(hbm);

        let mut bm = BITMAP {
            bm_type: 0,
            bm_width: 0,
            bm_height: 0,
            bm_width_bytes: 0,
            bm_planes: 0,
            bm_bits_pixel: 0,
            bm_bits: null_mut(),
        };
        let got = unsafe {
            GetObjectW(
                hbm,
                std::mem::size_of::<BITMAP>() as i32,
                &mut bm as *mut _ as *mut c_void,
            )
        };
        if got == 0 || bm.bm_width <= 0 || bm.bm_height <= 0 {
            return None;
        }

        let w = bm.bm_width as usize;
        let h = bm.bm_height as usize;
        let mut bmi = BITMAPINFO {
            bmi_header: BITMAPINFOHEADER {
                bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                bi_width: bm.bm_width,
                bi_height: -bm.bm_height, // top-down DIB
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0],
        };

        let mut rgba = vec![0u8; w * h * 4];
        let hdc = DcGuard(unsafe { GetDC(null_mut()) });
        if hdc.0.is_null() {
            return None;
        }
        let lines = unsafe {
            GetDIBits(
                hdc.0,
                hbm,
                0,
                bm.bm_height as u32,
                rgba.as_mut_ptr() as *mut c_void,
                &mut bmi as *mut _ as *mut c_void,
                DIB_RGB_COLORS,
            )
        };
        if lines == 0 {
            return None;
        }

        // Convert BGRA -> RGBA and track whether alpha channel carries real transparency.
        let mut any_alpha = false;
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
            if px[3] != 0 {
                any_alpha = true;
            }
        }
        if !any_alpha {
            for px in rgba.chunks_exact_mut(4) {
                px[3] = 255;
            }
        }
        let _ = null::<u8>;
        Some((w, h, rgba))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_thumbnail_for_valid_bmp_and_skips_txt() {
        let dir = std::env::temp_dir().join(format!("endfex_thumb_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let bmp_path = dir.join("tiny.bmp");
        let tiny_bmp: [u8; 58] = [
            b'B', b'M', 58, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0,
            1, 0, 24, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            255, 255, 255, 0,
        ];
        fs::write(&bmp_path, tiny_bmp).unwrap();
        let res = load_thumbnail_rgba(&bmp_path, 64);
        assert!(res.is_some());

        let txt_path = dir.join("plain.txt");
        fs::write(&txt_path, b"hello").unwrap();
        assert!(load_thumbnail_rgba(&txt_path, 64).is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
