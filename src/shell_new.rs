use crate::fs_ops::{FileKind, classify_path, unique_destination};
use crate::i18n::Lang;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewTemplateAction {
    NullFile,
    Bytes(Vec<u8>),
    CopyFile(PathBuf),
    Command(String),
}

#[derive(Debug, Clone)]
pub struct NewTemplate {
    pub ext: String,
    pub label: String,
    pub kind: FileKind,
    pub action: NewTemplateAction,
}

// Minimal valid 1x1 24-bit white BMP (58 bytes) so image viewers/Paint open it cleanly.
const MINIMAL_BMP: [u8; 58] = [
    b'B', b'M', 58, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0,
    24, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255,
    0,
];

// Minimal valid empty ZIP End-of-Central-Directory record (22 bytes).
const EMPTY_ZIP: [u8; 22] = [
    0x50, 0x4B, 0x05, 0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// Fast built-in templates available immediately before (or without) Windows Registry discovery.
pub fn builtin_templates() -> Vec<NewTemplate> {
    vec![
        NewTemplate {
            ext: "txt".into(),
            label: "Text Document".into(),
            kind: FileKind::Text,
            action: NewTemplateAction::NullFile,
        },
        NewTemplate {
            ext: "bmp".into(),
            label: "Bitmap image".into(),
            kind: FileKind::Image,
            action: NewTemplateAction::Bytes(MINIMAL_BMP.to_vec()),
        },
        NewTemplate {
            ext: "md".into(),
            label: "Markdown Document".into(),
            kind: FileKind::Text,
            action: NewTemplateAction::NullFile,
        },
        NewTemplate {
            ext: "json".into(),
            label: "JSON File".into(),
            kind: FileKind::Text,
            action: NewTemplateAction::Bytes(b"{}\n".to_vec()),
        },
        NewTemplate {
            ext: "py".into(),
            label: "Python Source File".into(),
            kind: FileKind::Text,
            action: NewTemplateAction::NullFile,
        },
        NewTemplate {
            ext: "zip".into(),
            label: "Compressed (zipped) Folder".into(),
            kind: FileKind::Archive,
            action: NewTemplateAction::Bytes(EMPTY_ZIP.to_vec()),
        },
    ]
}

/// Discovers Windows ShellNew templates from HKCR and merges them with essential built-in types.
pub fn discover_templates() -> Vec<NewTemplate> {
    let mut result = Vec::new();
    let mut seen_exts = HashSet::new();

    #[cfg(windows)]
    {
        for item in win_reg::scan_hkcr_shell_new() {
            if seen_exts.insert(item.ext.clone()) {
                result.push(item);
            }
        }
    }

    for item in builtin_templates() {
        if seen_exts.insert(item.ext.clone()) {
            result.push(item);
        }
    }

    // Keep Text Document first (like quick access), then sort the rest alphabetically by label.
    result.sort_by(|a, b| {
        let a_txt = a.ext == "txt";
        let b_txt = b.ext == "txt";
        b_txt
            .cmp(&a_txt)
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });

    result
}

/// Creates a new file in `dir` from `template` without overwriting existing files.
pub fn create_from_template(
    dir: &Path,
    template: &NewTemplate,
    lang: Lang,
) -> io::Result<PathBuf> {
    let base_name = if template.ext == "txt" && lang == Lang::Id {
        "Dokumen Teks Baru.txt".to_owned()
    } else {
        let clean_label = sanitize_filename(&template.label);
        format!("New {clean_label}.{}", template.ext)
    };
    let dest = unique_destination(dir, &base_name);

    match &template.action {
        NewTemplateAction::NullFile => fs::write(&dest, &[])?,
        NewTemplateAction::Bytes(data) => fs::write(&dest, data)?,
        NewTemplateAction::CopyFile(src) => {
            fs::copy(src, &dest)?;
        }
        NewTemplateAction::Command(cmd_template) => {
            run_shell_new_command(cmd_template, &dest)?;
        }
    }

    Ok(dest)
}

/// Creates a Windows `.lnk` shortcut pointing to `target` inside `dir`.
pub fn create_windows_shortcut(dir: &Path, name: &str, target: &str) -> io::Result<PathBuf> {
    let trimmed_name = sanitize_filename(name);
    let file_name = if trimmed_name.to_ascii_lowercase().ends_with(".lnk") {
        trimmed_name
    } else {
        format!("{trimmed_name}.lnk")
    };
    let dest = unique_destination(dir, &file_name);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:ENDFEX_LNK_PATH); $s.TargetPath = $env:ENDFEX_LNK_TARGET; $s.Save()",
            ])
            .env("ENDFEX_LNK_PATH", &dest)
            .env("ENDFEX_LNK_TARGET", target.trim())
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if !status.success() {
            return Err(io::Error::other("Failed to create shortcut"));
        }
        Ok(dest)
    }

    #[cfg(not(windows))]
    {
        let _ = target;
        fs::write(&dest, &[])?;
        Ok(dest)
    }
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "File".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn run_shell_new_command(cmd_template: &str, dest: &Path) -> io::Result<()> {
    let dest_str = dest.to_string_lossy();
    let expanded = if cmd_template.contains("%1") {
        cmd_template.replace("%1", &dest_str)
    } else {
        format!("{cmd_template} \"{dest_str}\"")
    };

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", &expanded])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = expanded;
        fs::write(dest, &[])
    }
}

pub fn kind_for_ext(ext: &str) -> FileKind {
    classify_path(Path::new(&format!("dummy.{ext}")), false)
}

#[cfg(windows)]
pub fn is_explorer_context_registered() -> bool {
    win_reg::is_explorer_menu_registered()
}

#[cfg(not(windows))]
pub fn is_explorer_context_registered() -> bool {
    false
}

#[cfg(windows)]
pub fn set_explorer_context_registered(enable: bool) -> io::Result<()> {
    win_reg::set_explorer_menu_registered(enable)
}

#[cfg(not(windows))]
pub fn set_explorer_context_registered(_enable: bool) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Windows Explorer context menu registration is Windows-only",
    ))
}

#[cfg(windows)]
pub fn is_startup_registered() -> bool {
    win_reg::is_startup_registered()
}

#[cfg(not(windows))]
pub fn is_startup_registered() -> bool {
    false
}

#[cfg(windows)]
pub fn set_startup_registered(enable: bool) -> io::Result<()> {
    win_reg::set_startup_registered(enable)
}

#[cfg(not(windows))]
pub fn set_startup_registered(_enable: bool) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Windows startup registration is Windows-only",
    ))
}

#[cfg(windows)]
mod win_reg {
    use super::{NewTemplate, NewTemplateAction, kind_for_ext};
    use std::ffi::c_void;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};

    type HKEY = *mut c_void;
    const HKEY_CLASSES_ROOT: HKEY = 0x8000_0000usize as HKEY;
    const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;
    const KEY_READ: u32 = 0x20019;
    const KEY_WRITE: u32 = 0x20006;
    const ERROR_SUCCESS: i32 = 0;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_BINARY: u32 = 3;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            hkey: HKEY,
            sub_key: *const u16,
            options: u32,
            sam_desired: u32,
            result: *mut HKEY,
        ) -> i32;
        fn RegCreateKeyExW(
            hkey: HKEY,
            sub_key: *const u16,
            reserved: u32,
            class: *mut u16,
            options: u32,
            sam_desired: u32,
            sec: *mut c_void,
            result: *mut HKEY,
            disp: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: HKEY,
            value_name: *const u16,
            reserved: u32,
            val_type: u32,
            data: *const u8,
            cb_data: u32,
        ) -> i32;
        fn RegDeleteTreeW(hkey: HKEY, sub_key: *const u16) -> i32;
        fn RegDeleteValueW(hkey: HKEY, value_name: *const u16) -> i32;
        fn RegEnumKeyExW(
            hkey: HKEY,
            index: u32,
            name: *mut u16,
            name_len: *mut u32,
            reserved: *mut u32,
            class: *mut u16,
            class_len: *mut u32,
            last_write: *mut u8,
        ) -> i32;
        fn RegQueryValueExW(
            hkey: HKEY,
            value_name: *const u16,
            reserved: *mut u32,
            val_type: *mut u32,
            data: *mut u8,
            data_len: *mut u32,
        ) -> i32;
        fn RegCloseKey(hkey: HKEY) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ExpandEnvironmentStringsW(src: *const u16, dst: *mut u16, size: u32) -> u32;
    }

    struct RegKey(HKEY);

    impl Drop for RegKey {
        fn drop(&mut self) {
            unsafe {
                RegCloseKey(self.0);
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open_key(root: HKEY, subkey: &str) -> Option<RegKey> {
        let wide = to_wide(subkey);
        let mut handle: HKEY = null_mut();
        let rc = unsafe { RegOpenKeyExW(root, wide.as_ptr(), 0, KEY_READ, &mut handle) };
        if rc == ERROR_SUCCESS && !handle.is_null() {
            Some(RegKey(handle))
        } else {
            None
        }
    }

    fn query_string(key: &RegKey, name: Option<&str>) -> Option<String> {
        let wide_name = name.map(to_wide);
        let name_ptr = wide_name.as_ref().map_or(null(), |w| w.as_ptr());
        let mut val_type = 0u32;
        let mut size = 0u32;
        let rc = unsafe {
            RegQueryValueExW(key.0, name_ptr, null_mut(), &mut val_type, null_mut(), &mut size)
        };
        if rc != ERROR_SUCCESS || size == 0 || (val_type != REG_SZ && val_type != REG_EXPAND_SZ) {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                name_ptr,
                null_mut(),
                &mut val_type,
                buf.as_mut_ptr(),
                &mut size,
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let u16_slice: Vec<u16> = buf[..size as usize]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&ch| ch != 0)
            .collect();
        let s = String::from_utf16_lossy(&u16_slice);
        if val_type == REG_EXPAND_SZ {
            Some(expand_env(&s))
        } else {
            Some(s)
        }
    }

    fn query_bytes(key: &RegKey, name: &str) -> Option<Vec<u8>> {
        let wide_name = to_wide(name);
        let mut val_type = 0u32;
        let mut size = 0u32;
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                wide_name.as_ptr(),
                null_mut(),
                &mut val_type,
                null_mut(),
                &mut size,
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        if size == 0 {
            return Some(Vec::new());
        }
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                wide_name.as_ptr(),
                null_mut(),
                &mut val_type,
                buf.as_mut_ptr(),
                &mut size,
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        if val_type == REG_BINARY {
            buf.truncate(size as usize);
            Some(buf)
        } else if val_type == REG_SZ || val_type == REG_EXPAND_SZ {
            let u16_slice: Vec<u16> = buf[..size as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&ch| ch != 0)
                .collect();
            Some(String::from_utf16_lossy(&u16_slice).into_bytes())
        } else {
            None
        }
    }

    fn value_exists(key: &RegKey, name: &str) -> bool {
        let wide_name = to_wide(name);
        let mut size = 0u32;
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                wide_name.as_ptr(),
                null_mut(),
                null_mut(),
                null_mut(),
                &mut size,
            )
        };
        rc == ERROR_SUCCESS
    }

    fn expand_env(s: &str) -> String {
        let wide = to_wide(s);
        let needed = unsafe { ExpandEnvironmentStringsW(wide.as_ptr(), null_mut(), 0) };
        if needed == 0 {
            return s.to_owned();
        }
        let mut out = vec![0u16; needed as usize];
        let written = unsafe { ExpandEnvironmentStringsW(wide.as_ptr(), out.as_mut_ptr(), needed) };
        if written == 0 {
            return s.to_owned();
        }
        let len = out.iter().position(|&c| c == 0).unwrap_or(out.len());
        String::from_utf16_lossy(&out[..len])
    }

    fn resolve_template_file(raw: &str) -> Option<PathBuf> {
        let expanded = expand_env(raw.trim());
        let p = PathBuf::from(&expanded);
        if p.is_file() {
            return Some(p);
        }
        let file_name = Path::new(&expanded).file_name()?;
        let mut candidates = Vec::new();
        if let Ok(appdata) = std::env::var("APPDATA") {
            candidates.push(
                PathBuf::from(appdata)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Templates")
                    .join(file_name),
            );
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            candidates.push(PathBuf::from(profile).join("Templates").join(file_name));
        }
        if let Ok(win) = std::env::var("SystemRoot") {
            candidates.push(PathBuf::from(win).join("ShellNew").join(file_name));
        }
        candidates.into_iter().find(|c| c.is_file())
    }

    pub fn scan_hkcr_shell_new() -> Vec<NewTemplate> {
        let mut out = Vec::new();
        let mut idx = 0u32;
        let mut name_buf = vec![0u16; 256];

        loop {
            let mut len = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    HKEY_CLASSES_ROOT,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut len,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            idx += 1;

            let key_name = String::from_utf16_lossy(&name_buf[..len as usize]);
            if !key_name.starts_with('.') || key_name.len() < 2 {
                continue;
            }
            let ext = key_name[1..].to_ascii_lowercase();
            // Skip virtual/special Windows shell handlers that don't represent regular files.
            if matches!(ext.as_str(), "lnk" | "library-ms" | "contact" | "search-ms") {
                continue;
            }

            let Some(ext_key) = open_key(HKEY_CLASSES_ROOT, &key_name) else {
                continue;
            };
            let prog_id = query_string(&ext_key, None).unwrap_or_default();

            let shell_new = open_key(HKEY_CLASSES_ROOT, &format!("{key_name}\\ShellNew"))
                .or_else(|| {
                    (!prog_id.is_empty())
                        .then(|| open_key(HKEY_CLASSES_ROOT, &format!("{key_name}\\{prog_id}\\ShellNew")))
                        .flatten()
                });
            let Some(sn_key) = shell_new else {
                continue;
            };

            let label = query_string(&sn_key, Some("MenuText"))
                .filter(|s| !s.trim().is_empty() && !s.trim_start().starts_with('@'))
                .or_else(|| {
                    (!prog_id.is_empty())
                        .then(|| open_key(HKEY_CLASSES_ROOT, &prog_id).and_then(|pk| query_string(&pk, None)))
                        .flatten()
                })
                .map(|s| s.trim().to_owned())
                .unwrap_or_default();

            if label.is_empty() {
                continue;
            }

            let action = if let Some(fname) = query_string(&sn_key, Some("FileName")) {
                match resolve_template_file(&fname) {
                    Some(path) => NewTemplateAction::CopyFile(path),
                    None => continue,
                }
            } else if let Some(bytes) = query_bytes(&sn_key, "Data") {
                NewTemplateAction::Bytes(bytes)
            } else if value_exists(&sn_key, "NullFile") {
                NewTemplateAction::NullFile
            } else if let Some(cmd) = query_string(&sn_key, Some("command")) {
                if cmd.trim().is_empty() {
                    continue;
                }
                NewTemplateAction::Command(cmd)
            } else {
                continue;
            };

            out.push(NewTemplate {
                kind: kind_for_ext(&ext),
                ext,
                label,
                action,
            });
        }

        out
    }

    pub fn is_explorer_menu_registered() -> bool {
        open_key(HKEY_CURRENT_USER, r"Software\Classes\Directory\shell\Endfex").is_some()
    }

    fn set_sz(key: &RegKey, name: Option<&str>, value: &str) -> std::io::Result<()> {
        let wide_val = to_wide(value);
        let wide_name = name.map(to_wide);
        let name_ptr = wide_name.as_ref().map_or(null(), |w| w.as_ptr());
        let rc = unsafe {
            RegSetValueExW(
                key.0,
                name_ptr,
                0,
                REG_SZ,
                wide_val.as_ptr() as *const u8,
                (wide_val.len() * 2) as u32,
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(rc))
        }
    }

    fn create_key(root: HKEY, subkey: &str) -> std::io::Result<RegKey> {
        let wide = to_wide(subkey);
        let mut handle: HKEY = null_mut();
        let rc = unsafe {
            RegCreateKeyExW(
                root,
                wide.as_ptr(),
                0,
                null_mut(),
                0,
                KEY_WRITE,
                null_mut(),
                &mut handle,
                null_mut(),
            )
        };
        if rc == ERROR_SUCCESS && !handle.is_null() {
            Ok(RegKey(handle))
        } else {
            Err(std::io::Error::from_raw_os_error(rc))
        }
    }

    pub fn set_explorer_menu_registered(enable: bool) -> std::io::Result<()> {
        let paths = [
            (r"Software\Classes\Directory\shell\Endfex", "\"%1\""),
            (r"Software\Classes\Directory\Background\shell\Endfex", "\"%V\""),
        ];
        if !enable {
            for (sub, _) in paths {
                let w = to_wide(sub);
                unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, w.as_ptr()) };
            }
            return Ok(());
        }
        let exe = std::env::current_exe()?;
        let exe_str = exe.to_string_lossy();
        for (sub, arg) in paths {
            let k = create_key(HKEY_CURRENT_USER, sub)?;
            set_sz(&k, None, "Open with Endfex")?;
            set_sz(&k, Some("Icon"), &format!("{exe_str},0"))?;
            let cmd_k = create_key(HKEY_CURRENT_USER, &format!("{sub}\\command"))?;
            set_sz(&cmd_k, None, &format!("\"{exe_str}\" {arg}"))?;
        }
        Ok(())
    }

    pub fn is_startup_registered() -> bool {
        let Some(k) = open_key(
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
        ) else {
            return false;
        };
        let name = to_wide("Endfex");
        let mut kind = 0u32;
        let mut size = 0u32;
        unsafe {
            RegQueryValueExW(k.0, name.as_ptr(), null_mut(), &mut kind, null_mut(), &mut size)
                == ERROR_SUCCESS
        }
    }

    pub fn set_startup_registered(enable: bool) -> std::io::Result<()> {
        let sub = r"Software\Microsoft\Windows\CurrentVersion\Run";
        if enable {
            let exe = std::env::current_exe()?;
            let k = create_key(HKEY_CURRENT_USER, sub)?;
            set_sz(&k, Some("Endfex"), &format!("\"{}\"", exe.to_string_lossy()))
        } else {
            let wide = to_wide(sub);
            let mut handle: HKEY = null_mut();
            let rc = unsafe {
                RegOpenKeyExW(HKEY_CURRENT_USER, wide.as_ptr(), 0, KEY_WRITE, &mut handle)
            };
            if rc == ERROR_SUCCESS && !handle.is_null() {
                let k = RegKey(handle);
                let name = to_wide("Endfex");
                unsafe { RegDeleteValueW(k.0, name.as_ptr()) };
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_unique_files_from_templates() {
        let dir = std::env::temp_dir().join(format!(
            "endfex_shell_new_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let txt = NewTemplate {
            ext: "txt".into(),
            label: "Text Document".into(),
            kind: FileKind::Text,
            action: NewTemplateAction::NullFile,
        };
        let p1 = create_from_template(&dir, &txt, Lang::En).unwrap();
        let p2 = create_from_template(&dir, &txt, Lang::En).unwrap();
        assert_eq!(p1.file_name().unwrap(), "New Text Document.txt");
        assert_eq!(p2.file_name().unwrap(), "New Text Document (1).txt");

        let zip = NewTemplate {
            ext: "zip".into(),
            label: "Compressed (zipped) Folder".into(),
            kind: FileKind::Archive,
            action: NewTemplateAction::Bytes(EMPTY_ZIP.to_vec()),
        };
        let pz = create_from_template(&dir, &zip, Lang::En).unwrap();
        assert_eq!(fs::read(&pz).unwrap(), EMPTY_ZIP);

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn discovers_templates_with_fallbacks() {
        let items = discover_templates();
        assert!(items.iter().any(|t| t.ext == "txt"));
        assert!(items.iter().any(|t| t.ext == "bmp"));
        assert!(items.iter().any(|t| t.ext == "zip"));
    }
}
