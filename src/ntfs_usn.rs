use crate::fs_ops::IndexedItem;
use std::io;
use std::path::PathBuf;

/// Enumerates NTFS volumes via `FSCTL_ENUM_USN_DATA` (requires elevated privileges).
/// Intended to run from the optional on-demand `--build-usn-index` helper pass so the main
/// Endfex UI stays unprivileged (matching Arke's security model).
#[cfg(windows)]
pub fn build_usn_index_for_drives(drives: &[PathBuf], cap: usize) -> io::Result<Vec<IndexedItem>> {
    win_usn::enumerate_drives(drives, cap)
}

#[cfg(not(windows))]
pub fn build_usn_index_for_drives(_drives: &[PathBuf], _cap: usize) -> io::Result<Vec<IndexedItem>> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "NTFS USN Journal is Windows-only",
    ))
}

/// Launches the current executable with `--build-usn-index` via UAC `runas` so the main UI
/// never needs Administrator privileges.
#[cfg(windows)]
pub fn spawn_elevated_index_rebuild() -> io::Result<()> {
    use std::ffi::c_void;
    use std::ptr::null;

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> isize;
    }

    let exe = std::env::current_exe()?;
    let to_w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let verb = to_w("runas");
    let file = to_w(&exe.to_string_lossy());
    let params = to_w("--build-usn-index");
    // SW_HIDE = 0
    let res = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), null(), 0) };
    if res <= 32 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Elevation cancelled or failed",
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn spawn_elevated_index_rebuild() -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Elevated NTFS indexing is Windows-only",
    ))
}

/// Retries a single copy or move operation with a Windows UAC prompt (`runas`) when hitting
/// `PermissionDenied` (`os error 5`) on protected locations like `Program Files`.
#[cfg(windows)]
pub fn run_elevated_copy_or_move(
    src: &std::path::Path,
    dst: &std::path::Path,
    is_move: bool,
) -> io::Result<()> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    const INFINITE: u32 = 0xFFFF_FFFF;

    #[repr(C)]
    struct SHELLEXECUTEINFOW {
        cb_size: u32,
        f_mask: u32,
        hwnd: *mut c_void,
        lp_verb: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show: i32,
        h_inst_app: *mut c_void,
        lp_id_list: *mut c_void,
        lp_class: *const u16,
        hkey_class: *mut c_void,
        dw_hot_key: u32,
        h_icon_or_monitor: *mut c_void,
        h_process: *mut c_void,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteExW(info: *mut SHELLEXECUTEINFOW) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
        fn GetExitCodeProcess(handle: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    let esc = |p: &std::path::Path| p.to_string_lossy().replace('\'', "''");
    let ps_cmd = if is_move {
        format!(
            "Move-Item -LiteralPath '{}' -Destination '{}' -Force -ErrorAction Stop",
            esc(src),
            esc(dst)
        )
    } else {
        format!(
            "Copy-Item -LiteralPath '{}' -Destination '{}' -Recurse -Force -ErrorAction Stop",
            esc(src),
            esc(dst)
        )
    };
    let to_w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let verb = to_w("runas");
    let file = to_w("powershell.exe");
    let params = to_w(&format!("-NoProfile -Command \"{}\"", ps_cmd.replace('"', "\\\"")));

    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cb_size = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.f_mask = SEE_MASK_NOCLOSEPROCESS;
    sei.lp_verb = verb.as_ptr();
    sei.lp_file = file.as_ptr();
    sei.lp_parameters = params.as_ptr();
    sei.lp_directory = null();
    sei.n_show = 0; // SW_HIDE

    let ok = unsafe { ShellExecuteExW(&mut sei) };
    if ok == 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Access denied (UAC cancelled or declined)",
        ));
    }
    if sei.h_process.is_null() {
        return Ok(());
    }
    unsafe { WaitForSingleObject(sei.h_process, INFINITE) };
    let mut exit_code = 1u32;
    unsafe {
        GetExitCodeProcess(sei.h_process, &mut exit_code);
        CloseHandle(sei.h_process);
    }
    let _ = null_mut::<c_void>();
    if exit_code == 0 {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Elevated operation failed (file may be locked by another app)",
        ))
    }
}

#[cfg(not(windows))]
pub fn run_elevated_copy_or_move(
    _src: &std::path::Path,
    _dst: &std::path::Path,
    _is_move: bool,
) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Elevated file operations are Windows-only",
    ))
}

#[cfg(windows)]
mod win_usn {
    use crate::fs_ops::{IndexedItem, is_heavy_auto_skip_folder};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::io;
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};

    type HANDLE = *mut c_void;
    const INVALID_HANDLE_VALUE: HANDLE = (-1isize) as HANDLE;
    const GENERIC_READ: u32 = 0x8000_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0000_0010;
    const FSCTL_QUERY_USN_JOURNAL: u32 = 0x0009_00F4;
    const FSCTL_ENUM_USN_DATA: u32 = 0x0009_00B3;

    #[repr(C)]
    #[derive(Default)]
    struct UsnJournalDataV0 {
        usn_journal_id: u64,
        first_usn: i64,
        next_usn: i64,
        lowest_valid_usn: i64,
        max_usn: i64,
        maximum_size: u64,
        allocation_delta: u64,
    }

    #[repr(C)]
    struct MftEnumDataV0 {
        start_file_reference_number: u64,
        low_usn: i64,
        high_usn: i64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            sec: *mut c_void,
            creation: u32,
            flags: u32,
            template: HANDLE,
        ) -> HANDLE;
        fn DeviceIoControl(
            device: HANDLE,
            code: u32,
            in_buf: *mut c_void,
            in_size: u32,
            out_buf: *mut c_void,
            out_size: u32,
            bytes_ret: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(h: HANDLE) -> i32;
    }

    struct HandleGuard(HANDLE);

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if self.0 != INVALID_HANDLE_VALUE && !self.0.is_null() {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    pub fn enumerate_drives(drives: &[PathBuf], cap: usize) -> io::Result<Vec<IndexedItem>> {
        let mut results = Vec::new();
        for drive in drives {
            if results.len() >= cap {
                break;
            }
            let drive_str = drive.to_string_lossy();
            let Some(letter) = drive_str.chars().next() else {
                continue;
            };
            if !letter.is_ascii_alphabetic() {
                continue;
            }
            let vol_path = format!(r"\\.\{}:", letter.to_ascii_uppercase());
            let root_prefix = format!(r"{}:\", letter.to_ascii_uppercase());
            match enumerate_volume(&vol_path, &root_prefix, cap - results.len()) {
                Ok(mut items) => results.append(&mut items),
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err(e),
                Err(_) => continue,
            }
        }
        Ok(results)
    }

    fn enumerate_volume(vol_path: &str, root_prefix: &str, cap: usize) -> io::Result<Vec<IndexedItem>> {
        let wide: Vec<u16> = vol_path.encode_utf16().chain(std::iter::once(0)).collect();
        let h = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null_mut(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let _guard = HandleGuard(h);

        let mut journal = UsnJournalDataV0::default();
        let mut bytes_ret = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                h,
                FSCTL_QUERY_USN_JOURNAL,
                null_mut(),
                0,
                &mut journal as *mut _ as *mut c_void,
                std::mem::size_of::<UsnJournalDataV0>() as u32,
                &mut bytes_ret,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }

        let mut med = MftEnumDataV0 {
            start_file_reference_number: 0,
            low_usn: 0,
            high_usn: journal.next_usn,
        };
        let mut buf = vec![0u8; 64 * 1024];
        // frn -> (parent_frn, name, is_dir)
        let mut records: HashMap<u64, (u64, String, bool)> = HashMap::new();
        let max_records = cap.saturating_mul(2).min(500_000);

        loop {
            bytes_ret = 0;
            let ok = unsafe {
                DeviceIoControl(
                    h,
                    FSCTL_ENUM_USN_DATA,
                    &mut med as *mut _ as *mut c_void,
                    std::mem::size_of::<MftEnumDataV0>() as u32,
                    buf.as_mut_ptr() as *mut c_void,
                    buf.len() as u32,
                    &mut bytes_ret,
                    null_mut(),
                )
            };
            if ok == 0 || bytes_ret <= 8 {
                break;
            }
            let next_frn = u64::from_le_bytes(buf[0..8].try_into().unwrap());
            let mut offset = 8usize;
            let total = bytes_ret as usize;
            while offset + 60 <= total {
                let rec_len = u32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap()) as usize;
                if rec_len < 60 || offset + rec_len > total {
                    break;
                }
                let frn = u64::from_le_bytes(buf[offset + 8..offset + 16].try_into().unwrap());
                let parent_frn = u64::from_le_bytes(buf[offset + 16..offset + 24].try_into().unwrap());
                let attrs = u32::from_le_bytes(buf[offset + 52..offset + 56].try_into().unwrap());
                let name_len = u16::from_le_bytes(buf[offset + 56..offset + 58].try_into().unwrap()) as usize;
                let name_off = u16::from_le_bytes(buf[offset + 58..offset + 60].try_into().unwrap()) as usize;
                let start = offset + name_off;
                if start + name_len <= offset + rec_len && name_len >= 2 {
                    let units: Vec<u16> = buf[start..start + name_len]
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .collect();
                    let name = String::from_utf16_lossy(&units);
                    let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
                    if !name.starts_with('$') && !name.starts_with('.') {
                        records.insert(frn, (parent_frn, name, is_dir));
                    }
                }
                offset += rec_len;
            }
            if records.len() >= max_records {
                break;
            }
            med.start_file_reference_number = next_frn;
        }

        let mut out = Vec::new();
        for (frn, (_, name, is_dir)) in &records {
            if out.len() >= cap {
                break;
            }
            if is_heavy_auto_skip_folder(name) {
                continue;
            }
            if let Some(full) = reconstruct_path(*frn, &records, root_prefix) {
                out.push(IndexedItem {
                    name: name.clone(),
                    name_lower: name.to_lowercase(),
                    path: PathBuf::from(full),
                    is_dir: *is_dir,
                });
            }
        }
        let _ = null::<u16>;
        Ok(out)
    }

    fn reconstruct_path(
        frn: u64,
        records: &HashMap<u64, (u64, String, bool)>,
        root_prefix: &str,
    ) -> Option<String> {
        let mut parts = Vec::with_capacity(8);
        let mut cur = frn;
        for _ in 0..32 {
            let (parent, name, _) = records.get(&cur)?;
            parts.push(name.as_str());
            if *parent == cur || !records.contains_key(parent) {
                break;
            }
            cur = *parent;
        }
        parts.reverse();
        Some(format!("{root_prefix}{}", parts.join("\\")))
    }
}
