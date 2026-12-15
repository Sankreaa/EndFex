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

/// Returns `true` if the current process is already running with elevated Administrator privileges.
#[cfg(windows)]
pub fn is_process_elevated() -> bool {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION: u32 = 20;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(
            process_handle: *mut c_void,
            desired_access: u32,
            token_handle: *mut *mut c_void,
        ) -> i32;
        fn GetTokenInformation(
            token_handle: *mut c_void,
            token_info_class: u32,
            token_info: *mut c_void,
            token_info_len: u32,
            return_len: *mut u32,
        ) -> i32;
    }

    let mut token: *mut c_void = null_mut();
    let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if ok == 0 || token.is_null() {
        return false;
    }
    let mut elevation: u32 = 0;
    let mut ret_len: u32 = 0;
    let got = unsafe {
        GetTokenInformation(
            token,
            TOKEN_ELEVATION,
            (&mut elevation as *mut u32).cast::<c_void>(),
            4,
            &mut ret_len,
        )
    };
    unsafe { CloseHandle(token) };
    got != 0 && elevation != 0
}

#[cfg(not(windows))]
pub fn is_process_elevated() -> bool {
    false
}

/// Relaunches the current Endfex executable with Windows Administrator (UAC) privileges,
/// optionally opening `initial_dir`.
#[cfg(windows)]
pub fn relaunch_as_admin(initial_dir: Option<&std::path::Path>) -> io::Result<()> {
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
    let arg_str = initial_dir
        .map(|d| format!("\"{}\"", d.to_string_lossy()))
        .unwrap_or_default();
    let params = to_w(&arg_str);
    let param_ptr = if arg_str.is_empty() { null() } else { params.as_ptr() };
    // SW_SHOWNORMAL = 1
    let res = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), param_ptr, null(), 1) };
    if res <= 32 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Administrator elevation cancelled",
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn relaunch_as_admin(_initial_dir: Option<&std::path::Path>) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "UAC elevation is Windows-only",
    ))
}

#[derive(serde::Serialize, serde::Deserialize)]
pub enum ElevatedOp {
    CopyOrMove {
        items: Vec<(PathBuf, PathBuf)>,
        is_move: bool,
        overwrite: bool,
    },
    DeleteToTrash(Vec<PathBuf>),
    Rename(Vec<(PathBuf, PathBuf)>),
    CreateDir(PathBuf),
    WriteFile { path: PathBuf, bytes: Vec<u8> },
}

/// Runs an `ElevatedOp` payload inside an elevated `endfex.exe --elevated-ops <json>` helper
/// (no PowerShell needed; UAC prompt displays Endfex itself).
#[cfg(windows)]
fn run_elevated_op(op: &ElevatedOp) -> io::Result<()> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::time::{SystemTime, UNIX_EPOCH};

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

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let task_path =
        std::env::temp_dir().join(format!("endfex_op_{}_{nonce}.json", std::process::id()));
    let json = serde_json::to_vec(op).map_err(io::Error::other)?;
    std::fs::write(&task_path, json)?;

    let exe = std::env::current_exe()?;
    let to_w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let verb = to_w("runas");
    let file = to_w(&exe.to_string_lossy());
    let params = to_w(&format!("--elevated-ops \"{}\"", task_path.to_string_lossy()));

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
        let _ = std::fs::remove_file(&task_path);
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Access denied (UAC cancelled or declined)",
        ));
    }
    let mut exit_code = 0u32;
    if !sei.h_process.is_null() {
        unsafe {
            WaitForSingleObject(sei.h_process, INFINITE);
            GetExitCodeProcess(sei.h_process, &mut exit_code);
            CloseHandle(sei.h_process);
        }
    }
    let _ = null_mut::<c_void>();
    let _ = std::fs::remove_file(&task_path);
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
fn run_elevated_op(_op: &ElevatedOp) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Elevated file operations are Windows-only",
    ))
}

/// Executes an `ElevatedOp` JSON file from the elevated `--elevated-ops` helper entrypoint.
pub fn execute_elevated_ops_file(task_path: &std::path::Path) -> bool {
    let Ok(bytes) = std::fs::read(task_path) else {
        return false;
    };
    let Ok(op) = serde_json::from_slice::<ElevatedOp>(&bytes) else {
        return false;
    };
    match op {
        ElevatedOp::CopyOrMove {
            items,
            is_move,
            overwrite,
        } => {
            for (src, dst) in items {
                if overwrite && dst.exists() {
                    let rm = if dst.is_dir() {
                        std::fs::remove_dir_all(&dst)
                    } else {
                        std::fs::remove_file(&dst)
                    };
                    if rm.is_err() {
                        return false;
                    }
                }
                let res = if is_move {
                    crate::fs_ops::move_path(&src, &dst)
                } else {
                    crate::fs_ops::copy_recursive(&src, &dst)
                };
                if res.is_err() {
                    return false;
                }
            }
            true
        }
        ElevatedOp::DeleteToTrash(paths) => crate::fs_ops::move_to_trash(&paths).is_ok(),
        ElevatedOp::Rename(pairs) => {
            for (from, to) in pairs {
                if from != to && (to.exists() || std::fs::rename(&from, &to).is_err()) {
                    return false;
                }
            }
            true
        }
        ElevatedOp::CreateDir(path) => std::fs::create_dir_all(&path).is_ok(),
        ElevatedOp::WriteFile { path, bytes } => std::fs::write(&path, bytes).is_ok(),
    }
}

/// Retries a batch of copy/move operations in a single Windows UAC prompt (`runas`).
pub fn run_elevated_copy_or_move_batch(
    items: &[(PathBuf, PathBuf)],
    is_move: bool,
    overwrite: bool,
) -> io::Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    run_elevated_op(&ElevatedOp::CopyOrMove {
        items: items.to_vec(),
        is_move,
        overwrite,
    })
}

/// Moves protected files/folders (e.g. in `Program Files`) to Recycle Bin via a single UAC prompt.
pub fn run_elevated_delete_to_trash(paths: &[PathBuf]) -> io::Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    run_elevated_op(&ElevatedOp::DeleteToTrash(paths.to_vec()))
}

/// Renames protected files/folders via a single Windows UAC prompt.
pub fn run_elevated_rename_batch(pairs: &[(PathBuf, PathBuf)]) -> io::Result<()> {
    if pairs.is_empty() {
        return Ok(());
    }
    run_elevated_op(&ElevatedOp::Rename(pairs.to_vec()))
}

/// Creates a directory in a protected location via Windows UAC prompt.
pub fn run_elevated_create_dir(path: &std::path::Path) -> io::Result<()> {
    run_elevated_op(&ElevatedOp::CreateDir(path.to_path_buf()))
}

/// Writes a file in a protected location via Windows UAC prompt.
pub fn run_elevated_write_file(path: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    run_elevated_op(&ElevatedOp::WriteFile {
        path: path.to_path_buf(),
        bytes: bytes.to_vec(),
    })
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
