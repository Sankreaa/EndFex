/// Supported UI languages, defaulting to the operating system locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Id,
}

impl Lang {
    /// Detects the OS locale via `sys-locale`; uses Indonesian for `id*` locales and English otherwise.
    pub fn detect_system() -> Self {
        let locale = sys_locale::get_locale().unwrap_or_default().to_ascii_lowercase();
        if locale.starts_with("id") {
            Self::Id
        } else {
            Self::En
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::En => Self::Id,
            Self::Id => Self::En,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Id => "ID",
        }
    }

    pub fn this_pc(self) -> &'static str {
        match self {
            Self::En => "This PC",
            Self::Id => "Komputer ini",
        }
    }

    pub fn onedrive_personal(self) -> &'static str {
        match self {
            Self::En => "OneDrive - Personal",
            Self::Id => "OneDrive - Pribadi",
        }
    }

    pub fn search_placeholder(self) -> &'static str {
        match self {
            Self::En => "Search in this folder",
            Self::Id => "Cari di folder ini",
        }
    }

    pub fn path_placeholder(self) -> &'static str {
        match self {
            Self::En => "Enter folder path...",
            Self::Id => "Masukkan path folder...",
        }
    }

    pub fn back_tip(self) -> &'static str {
        match self {
            Self::En => "Back (Alt+Left)",
            Self::Id => "Kembali (Alt+Left)",
        }
    }

    pub fn forward_tip(self) -> &'static str {
        match self {
            Self::En => "Forward (Alt+Right)",
            Self::Id => "Maju (Alt+Right)",
        }
    }

    pub fn up_tip(self) -> &'static str {
        match self {
            Self::En => "Up one level (Backspace)",
            Self::Id => "Naik folder (Backspace)",
        }
    }

    pub fn new_tab_tip(self) -> &'static str {
        match self {
            Self::En => "New tab (Ctrl+T)",
            Self::Id => "Tab baru (Ctrl+T)",
        }
    }

    pub fn col_name(self) -> &'static str {
        match self {
            Self::En => "Name",
            Self::Id => "Nama",
        }
    }

    pub fn col_modified(self) -> &'static str {
        match self {
            Self::En => "Date modified",
            Self::Id => "Diubah",
        }
    }

    pub fn col_size(self) -> &'static str {
        match self {
            Self::En => "Size",
            Self::Id => "Ukuran",
        }
    }

    pub fn col_kind(self) -> &'static str {
        match self {
            Self::En => "Type",
            Self::Id => "Jenis",
        }
    }

    pub fn loading_folder(self) -> &'static str {
        match self {
            Self::En => "Loading folder contents...",
            Self::Id => "Memuat isi folder...",
        }
    }

    pub fn empty_folder(self) -> &'static str {
        match self {
            Self::En => "No matching items in this folder",
            Self::Id => "Tidak ada item yang cocok di folder ini",
        }
    }

    pub fn reload(self) -> &'static str {
        match self {
            Self::En => "Reload",
            Self::Id => "Muat Ulang",
        }
    }

    pub fn select_hint(self) -> &'static str {
        match self {
            Self::En => "Select a file or folder\nto view details",
            Self::Id => "Pilih file atau folder\nuntuk melihat detail",
        }
    }

    pub fn open(self) -> &'static str {
        match self {
            Self::En => "Open",
            Self::Id => "Buka",
        }
    }

    pub fn share(self) -> &'static str {
        match self {
            Self::En => "Share",
            Self::Id => "Bagikan",
        }
    }

    pub fn copy_path(self) -> &'static str {
        match self {
            Self::En => "Copy Path",
            Self::Id => "Salin Path",
        }
    }

    pub fn reveal_in_explorer(self) -> &'static str {
        match self {
            Self::En => "Show in Explorer",
            Self::Id => "Tampilkan di Explorer",
        }
    }

    pub fn open_in_new_tab(self) -> &'static str {
        match self {
            Self::En => "Open in new tab",
            Self::Id => "Buka di tab baru",
        }
    }

    pub fn copy_ctx(self) -> &'static str {
        match self {
            Self::En => "Copy (Ctrl+C)",
            Self::Id => "Salin (Ctrl+C)",
        }
    }

    pub fn cut_ctx(self) -> &'static str {
        match self {
            Self::En => "Cut (Ctrl+X)",
            Self::Id => "Potong (Ctrl+X)",
        }
    }

    pub fn paste_ctx(self) -> &'static str {
        match self {
            Self::En => "Paste here (Ctrl+V)",
            Self::Id => "Tempel di sini (Ctrl+V)",
        }
    }

    pub fn rename_ctx(self) -> &'static str {
        match self {
            Self::En => "Rename (F2)",
            Self::Id => "Ganti Nama (F2)",
        }
    }

    pub fn new_folder_ctx(self) -> &'static str {
        match self {
            Self::En => "New Folder",
            Self::Id => "Folder Baru",
        }
    }

    pub fn delete_ctx(self) -> &'static str {
        match self {
            Self::En => "Move to Recycle Bin (Del)",
            Self::Id => "Hapus ke Recycle Bin (Del)",
        }
    }

    pub fn dark_mode(self) -> &'static str {
        match self {
            Self::En => "Dark Mode",
            Self::Id => "Mode Gelap",
        }
    }

    pub fn light_mode(self) -> &'static str {
        match self {
            Self::En => "Light Mode",
            Self::Id => "Mode Terang",
        }
    }

    pub fn hide_details(self) -> &'static str {
        match self {
            Self::En => "Hide Details",
            Self::Id => "Sembunyikan Detail",
        }
    }

    pub fn show_details(self) -> &'static str {
        match self {
            Self::En => "Show Details",
            Self::Id => "Tampilkan Detail",
        }
    }

    pub fn status_summary(self, total: usize, selected: usize) -> String {
        match self {
            Self::En => {
                let unit = if total == 1 { "item" } else { "items" };
                format!("{total} {unit} · {selected} selected")
            }
            Self::Id => format!("{total} item · {selected} dipilih"),
        }
    }

    pub fn storage_summary(self, used: &str, total: &str) -> String {
        match self {
            Self::En => format!("{used} of {total} used"),
            Self::Id => format!("{used} dari {total} terpakai"),
        }
    }

    pub fn rename_title(self) -> &'static str {
        match self {
            Self::En => "Rename",
            Self::Id => "Ganti Nama",
        }
    }

    pub fn new_folder_title(self) -> &'static str {
        match self {
            Self::En => "Create New Folder",
            Self::Id => "Buat Folder Baru",
        }
    }

    pub fn default_new_folder(self) -> &'static str {
        match self {
            Self::En => "New Folder",
            Self::Id => "Folder Baru",
        }
    }

    pub fn new_custom_file_menu(self) -> &'static str {
        match self {
            Self::En => "Custom File...",
            Self::Id => "File Kustom...",
        }
    }

    pub fn new_custom_file_title(self) -> &'static str {
        match self {
            Self::En => "Create New File",
            Self::Id => "Buat File Baru",
        }
    }

    pub fn default_new_custom_file(self) -> &'static str {
        match self {
            Self::En => "untitled.txt",
            Self::Id => "file_baru.txt",
        }
    }

    pub fn created_toast(self, name: &str) -> String {
        match self {
            Self::En => format!("Created: {name}"),
            Self::Id => format!("Dibuat: {name}"),
        }
    }

    pub fn auto_sort_downloads_label(self, enabled: bool) -> &'static str {
        match (self, enabled) {
            (Self::En, true) => "Auto-Sort Downloads: ON",
            (Self::En, false) => "Auto-Sort Downloads: OFF",
            (Self::Id, true) => "Saring Otomatis Downloads: AKTIF",
            (Self::Id, false) => "Saring Otomatis Downloads: NONAKTIF",
        }
    }

    pub fn sort_downloads_now(self) -> &'static str {
        match self {
            Self::En => "Sort Downloads Now",
            Self::Id => "Rapikan Downloads Sekarang",
        }
    }

    pub fn download_sorted_toast(self, file_name: &str, bucket: &str) -> String {
        match self {
            Self::En => format!("Downloads: {file_name} -> {bucket}"),
            Self::Id => format!("Downloads: {file_name} -> {bucket}"),
        }
    }

    pub fn downloads_sorted_count_toast(self, count: usize) -> String {
        match self {
            Self::En => format!("Sorted {count} item(s) in Downloads"),
            Self::Id => format!("{count} file di Downloads dirapikan"),
        }
    }

    pub fn new_shortcut_menu(self) -> &'static str {
        match self {
            Self::En => "Shortcut",
            Self::Id => "Pintasan",
        }
    }

    pub fn new_shortcut_title(self) -> &'static str {
        match self {
            Self::En => "Create Shortcut",
            Self::Id => "Buat Pintasan",
        }
    }

    pub fn download_rules_menu(self) -> &'static str {
        match self {
            Self::En => "Custom Sort Rules...",
            Self::Id => "Aturan Saring Kustom...",
        }
    }

    pub fn pinned_folders_section(self) -> &'static str {
        match self {
            Self::En => "Pinned Folders",
            Self::Id => "Folder Tersemat",
        }
    }

    pub fn open_with(self) -> &'static str {
        match self {
            Self::En => "Open With...",
            Self::Id => "Buka Dengan...",
        }
    }

    pub fn save(self) -> &'static str {
        match self {
            Self::En => "Save",
            Self::Id => "Simpan",
        }
    }

    pub fn cancel(self) -> &'static str {
        match self {
            Self::En => "Cancel",
            Self::Id => "Batal",
        }
    }

    pub fn copied_toast(self, name: &str) -> String {
        match self {
            Self::En => format!("Copied: {name}"),
            Self::Id => format!("Disalin: {name}"),
        }
    }

    pub fn cut_toast(self, name: &str) -> String {
        match self {
            Self::En => format!("Ready to move: {name}"),
            Self::Id => format!("Siap dipindah: {name}"),
        }
    }

    pub fn path_copied_toast(self) -> &'static str {
        match self {
            Self::En => "Path copied to clipboard",
            Self::Id => "Path disalin ke clipboard",
        }
    }

    pub fn folder_not_found(self, path: &std::path::Path) -> String {
        match self {
            Self::En => format!("Folder not found: {}", path.display()),
            Self::Id => format!("Folder tidak ditemukan: {}", path.display()),
        }
    }

    pub fn split_view(self) -> &'static str {
        match self {
            Self::En => "Split View",
            Self::Id => "Panel Ganda",
        }
    }

    pub fn grid_view(self) -> &'static str {
        match self {
            Self::En => "Grid",
            Self::Id => "Grid",
        }
    }

    pub fn list_view(self) -> &'static str {
        match self {
            Self::En => "List",
            Self::Id => "Daftar",
        }
    }

    pub fn hidden_label(self) -> &'static str {
        match self {
            Self::En => "Hidden",
            Self::Id => "Tersembunyi",
        }
    }

    pub fn open_in_terminal(self) -> &'static str {
        match self {
            Self::En => "Open in Terminal",
            Self::Id => "Buka di Terminal",
        }
    }

    pub fn pin_to_sidebar(self) -> &'static str {
        match self {
            Self::En => "Pin to Sidebar",
            Self::Id => "Sematkan ke Sidebar",
        }
    }

    pub fn unpin_from_sidebar(self) -> &'static str {
        match self {
            Self::En => "Unpin from Sidebar",
            Self::Id => "Lepas dari Sidebar",
        }
    }

    pub fn compress_zip(self) -> &'static str {
        match self {
            Self::En => "Compress to ZIP",
            Self::Id => "Kompres ke ZIP",
        }
    }

    pub fn extract_here(self) -> &'static str {
        match self {
            Self::En => "Extract Here",
            Self::Id => "Ekstrak di Sini",
        }
    }

    pub fn bulk_rename_title(self) -> &'static str {
        match self {
            Self::En => "Bulk Rename",
            Self::Id => "Ganti Nama Massal",
        }
    }

    pub fn command_palette_hint(self) -> &'static str {
        match self {
            Self::En => "Type a command or jump to folder...",
            Self::Id => "Ketik perintah atau lompat ke folder...",
        }
    }

    pub fn drop_files_overlay(self) -> &'static str {
        match self {
            Self::En => "Drop files to copy into this folder",
            Self::Id => "Lepaskan file untuk menyalin ke folder ini",
        }
    }

    pub fn deep_search_done(self, count: usize) -> String {
        match self {
            Self::En => format!("Subfolder search: {count} matches"),
            Self::Id => format!("Pencarian subfolder: {count} hasil"),
        }
    }

    pub fn nothing_to_undo(self) -> &'static str {
        match self {
            Self::En => "Nothing to undo",
            Self::Id => "Tidak ada aksi untuk dibatalkan",
        }
    }

    pub fn close_label(self) -> &'static str {
        match self {
            Self::En => "Close",
            Self::Id => "Tutup",
        }
    }

    pub fn disk_usage(self) -> &'static str {
        match self {
            Self::En => "Folder Sizes",
            Self::Id => "Ukuran Folder",
        }
    }

    pub fn properties_label(self) -> &'static str {
        match self {
            Self::En => "Properties (Alt+Enter)",
            Self::Id => "Properti (Alt+Enter)",
        }
    }

    pub fn created_label(self) -> &'static str {
        match self {
            Self::En => "Created",
            Self::Id => "Dibuat",
        }
    }

    pub fn accessed_label(self) -> &'static str {
        match self {
            Self::En => "Accessed",
            Self::Id => "Diakses",
        }
    }

    pub fn readonly_label(self) -> &'static str {
        match self {
            Self::En => "Read-only",
            Self::Id => "Hanya-baca",
        }
    }

    pub fn working_label(self) -> &'static str {
        match self {
            Self::En => "Working...",
            Self::Id => "Memproses...",
        }
    }

    pub fn smart_cleanup(self) -> &'static str {
        match self {
            Self::En => "Smart Cleanup",
            Self::Id => "Rapikan Folder",
        }
    }

    pub fn find_duplicates(self) -> &'static str {
        match self {
            Self::En => "Find Duplicates",
            Self::Id => "Cari Duplikat",
        }
    }

    pub fn global_search(self) -> &'static str {
        match self {
            Self::En => "Global Search",
            Self::Id => "Cari Global",
        }
    }

    pub fn treemap_view(self) -> &'static str {
        "Treemap"
    }

    pub fn density_label(self, compact: bool) -> &'static str {
        match (self, compact) {
            (Self::En, true) => "Compact",
            (Self::En, false) => "Comfy",
            (Self::Id, true) => "Rapat",
            (Self::Id, false) => "Lega",
        }
    }

    pub fn tags_section(self) -> &'static str {
        match self {
            Self::En => "Tags",
            Self::Id => "Tag",
        }
    }

    pub fn tag_label(self, key: &str) -> &'static str {
        match (key, self) {
            ("important", Lang::En) => "Important",
            ("important", Lang::Id) => "Penting",
            ("work", Lang::En) => "Work",
            ("work", Lang::Id) => "Kerja",
            ("review", Lang::En) => "Review",
            ("review", Lang::Id) => "Revisi",
            ("done", Lang::En) => "Done",
            ("done", Lang::Id) => "Selesai",
            _ => "Tag",
        }
    }

    #[allow(dead_code)]
    pub fn clear_tag(self) -> &'static str {
        match self {
            Self::En => "Clear Tag",
            Self::Id => "Hapus Tag",
        }
    }

    pub fn dimensions_label(self) -> &'static str {
        match self {
            Self::En => "Dimensions",
            Self::Id => "Dimensi",
        }
    }

    pub fn archive_contents(self) -> &'static str {
        match self {
            Self::En => "Archive contents",
            Self::Id => "Isi arsip",
        }
    }

    pub fn apply_label(self) -> &'static str {
        match self {
            Self::En => "Apply",
            Self::Id => "Terapkan",
        }
    }

    pub fn welcome_back(self, user: &str) -> String {
        match self {
            Self::En => format!("Welcome back, {user}"),
            Self::Id => format!("Selamat datang, {user}"),
        }
    }

    pub fn quick_access(self) -> &'static str {
        match self {
            Self::En => "Quick access",
            Self::Id => "Akses cepat",
        }
    }

    pub fn drives_section(self) -> &'static str {
        match self {
            Self::En => "Drives",
            Self::Id => "Drive",
        }
    }

    pub fn recently_modified(self) -> &'static str {
        match self {
            Self::En => "Recently modified",
            Self::Id => "Baru diubah",
        }
    }

    pub fn pinned_label(self) -> &'static str {
        match self {
            Self::En => "Pinned",
            Self::Id => "Disematkan",
        }
    }

    pub fn drive_free_summary(self, used: &str, total: &str, free: &str) -> String {
        match self {
            Self::En => format!("{used} of {total} used · {free} free"),
            Self::Id => format!("{used} dari {total} terpakai · {free} bebas"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_status_and_storage_in_both_languages() {
        assert_eq!(Lang::En.status_summary(9, 1), "9 items · 1 selected");
        assert_eq!(Lang::Id.status_summary(9, 1), "9 item · 1 dipilih");
        assert_eq!(
            Lang::En.storage_summary("318 GB", "512 GB"),
            "318 GB of 512 GB used"
        );
        assert_eq!(
            Lang::Id.storage_summary("318 GB", "512 GB"),
            "318 GB dari 512 GB terpakai"
        );
    }
}
