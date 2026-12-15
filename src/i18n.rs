/// Supported UI languages, defaulting to the operating system locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Id,
    Ja,
    Ko,
    Zh,
    Es,
    Fr,
    De,
}

impl Lang {
    pub const ALL: [Self; 8] = [
        Self::En,
        Self::Id,
        Self::Ja,
        Self::Ko,
        Self::Zh,
        Self::Es,
        Self::Fr,
        Self::De,
    ];

    /// Detects the OS locale via `sys-locale`.
    pub fn detect_system() -> Self {
        let locale = sys_locale::get_locale().unwrap_or_default().to_ascii_lowercase();
        if locale.starts_with("id") {
            Self::Id
        } else if locale.starts_with("ja") {
            Self::Ja
        } else if locale.starts_with("ko") {
            Self::Ko
        } else if locale.starts_with("zh") {
            Self::Zh
        } else if locale.starts_with("es") {
            Self::Es
        } else if locale.starts_with("fr") {
            Self::Fr
        } else if locale.starts_with("de") {
            Self::De
        } else {
            Self::En
        }
    }

    pub fn toggle(self) -> Self {
        let idx = Self::ALL.iter().position(|&l| l == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn config_key(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Zh => "zh",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::De => "de",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Id => "ID",
            Self::Ja => "JP",
            Self::Ko => "KR",
            Self::Zh => "CN",
            Self::Es => "ES",
            Self::Fr => "FR",
            Self::De => "DE",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Id => "Indonesia",
            Self::Ja => "日本語",
            Self::Ko => "한국어",
            Self::Zh => "中文",
            Self::Es => "Español",
            Self::Fr => "Français",
            Self::De => "Deutsch",
        }
    }

    pub fn this_pc(self) -> &'static str {
        match self {
            Self::En => "This PC",
            Self::Id => "Komputer ini",
            Self::Ja => "PC",
            Self::Ko => "내 PC",
            Self::Zh => "此电脑",
            Self::Es => "Este equipo",
            Self::Fr => "Ce PC",
            Self::De => "Dieser PC",
        }
    }

    pub fn onedrive_personal(self) -> &'static str {
        match self {
            Self::En => "OneDrive - Personal",
            Self::Id => "OneDrive - Pribadi",
            Self::Ja => "OneDrive - 個人用",
            Self::Ko => "OneDrive - 개인",
            Self::Zh => "OneDrive - 个人",
            Self::Es => "OneDrive - Personal",
            Self::Fr => "OneDrive - Personnel",
            Self::De => "OneDrive - Persönlich",
        }
    }

    pub fn search_placeholder(self) -> &'static str {
        match self {
            Self::En => "Search in this folder",
            Self::Id => "Cari di folder ini",
            Self::Ja => "このフォルダーを検索",
            Self::Ko => "이 폴더에서 검색",
            Self::Zh => "在此文件夹中搜索",
            Self::Es => "Buscar en esta carpeta",
            Self::Fr => "Rechercher dans ce dossier",
            Self::De => "Diesen Ordner durchsuchen",
        }
    }

    pub fn path_placeholder(self) -> &'static str {
        match self {
            Self::En => "Enter folder path...",
            Self::Id => "Masukkan path folder...",
            Self::Ja => "フォルダーパスを入力...",
            Self::Ko => "폴더 경로 입력...",
            Self::Zh => "输入文件夹路径...",
            Self::Es => "Introduce la ruta...",
            Self::Fr => "Entrer le chemin...",
            Self::De => "Ordnerpfad eingeben...",
        }
    }

    pub fn back_tip(self) -> &'static str {
        match self {
            Self::En => "Back (Alt+Left)",
            Self::Id => "Kembali (Alt+Left)",
            Self::Ja => "戻る (Alt+Left)",
            Self::Ko => "뒤로 (Alt+Left)",
            Self::Zh => "后退 (Alt+Left)",
            Self::Es => "Atrás (Alt+Left)",
            Self::Fr => "Précédent (Alt+Left)",
            Self::De => "Zurück (Alt+Left)",
        }
    }

    pub fn forward_tip(self) -> &'static str {
        match self {
            Self::En => "Forward (Alt+Right)",
            Self::Id => "Maju (Alt+Right)",
            Self::Ja => "進む (Alt+Right)",
            Self::Ko => "앞으로 (Alt+Right)",
            Self::Zh => "前进 (Alt+Right)",
            Self::Es => "Adelante (Alt+Right)",
            Self::Fr => "Suivant (Alt+Right)",
            Self::De => "Vorwärts (Alt+Right)",
        }
    }

    pub fn up_tip(self) -> &'static str {
        match self {
            Self::En => "Up one level (Backspace)",
            Self::Id => "Naik folder (Backspace)",
            Self::Ja => "上の階層へ (Backspace)",
            Self::Ko => "상위 폴더 (Backspace)",
            Self::Zh => "上一级 (Backspace)",
            Self::Es => "Subir un nivel (Backspace)",
            Self::Fr => "Dossier parent (Backspace)",
            Self::De => "Eine Ebene höher (Backspace)",
        }
    }

    pub fn new_tab_tip(self) -> &'static str {
        match self {
            Self::En => "New tab (Ctrl+T)",
            Self::Id => "Tab baru (Ctrl+T)",
            Self::Ja => "新しいタブ (Ctrl+T)",
            Self::Ko => "새 탭 (Ctrl+T)",
            Self::Zh => "新建标签页 (Ctrl+T)",
            Self::Es => "Nueva pestaña (Ctrl+T)",
            Self::Fr => "Nouvel onglet (Ctrl+T)",
            Self::De => "Neuer Tab (Ctrl+T)",
        }
    }

    pub fn col_name(self) -> &'static str {
        match self {
            Self::En => "Name",
            Self::Id => "Nama",
            Self::Ja => "名前",
            Self::Ko => "이름",
            Self::Zh => "名称",
            Self::Es => "Nombre",
            Self::Fr => "Nom",
            Self::De => "Name",
        }
    }

    pub fn col_modified(self) -> &'static str {
        match self {
            Self::En => "Date modified",
            Self::Id => "Diubah",
            Self::Ja => "更新日時",
            Self::Ko => "수정한 날짜",
            Self::Zh => "修改日期",
            Self::Es => "Fecha",
            Self::Fr => "Modifié le",
            Self::De => "Änderungsdatum",
        }
    }

    pub fn col_size(self) -> &'static str {
        match self {
            Self::En => "Size",
            Self::Id => "Ukuran",
            Self::Ja => "サイズ",
            Self::Ko => "크기",
            Self::Zh => "大小",
            Self::Es => "Tamaño",
            Self::Fr => "Taille",
            Self::De => "Größe",
        }
    }

    pub fn col_kind(self) -> &'static str {
        match self {
            Self::En => "Type",
            Self::Id => "Jenis",
            Self::Ja => "種類",
            Self::Ko => "유형",
            Self::Zh => "类型",
            Self::Es => "Tipo",
            Self::Fr => "Type",
            Self::De => "Typ",
        }
    }

    pub fn loading_folder(self) -> &'static str {
        match self {
            Self::En => "Loading folder contents...",
            Self::Id => "Memuat isi folder...",
            Self::Ja => "フォルダーを読み込み中...",
            Self::Ko => "폴더 내용을 불러오는 중...",
            Self::Zh => "正在加载文件夹内容...",
            Self::Es => "Cargando carpeta...",
            Self::Fr => "Chargement du dossier...",
            Self::De => "Ordner wird geladen...",
        }
    }

    pub fn empty_folder(self) -> &'static str {
        match self {
            Self::En => "No matching items in this folder",
            Self::Id => "Tidak ada item yang cocok di folder ini",
            Self::Ja => "一致する項目がありません",
            Self::Ko => "일치하는 항목이 없습니다",
            Self::Zh => "此文件夹中没有匹配项",
            Self::Es => "No hay elementos coincidentes",
            Self::Fr => "Aucun élément correspondant",
            Self::De => "Keine passenden Elemente",
        }
    }

    pub fn reload(self) -> &'static str {
        match self {
            Self::En => "Reload",
            Self::Id => "Muat Ulang",
            Self::Ja => "再読み込み",
            Self::Ko => "새로고침",
            Self::Zh => "重新加载",
            Self::Es => "Recargar",
            Self::Fr => "Recharger",
            Self::De => "Neu laden",
        }
    }

    pub fn select_hint(self) -> &'static str {
        match self {
            Self::En => "Select a file or folder\nto view details",
            Self::Id => "Pilih file atau folder\nuntuk melihat detail",
            Self::Ja => "ファイルまたはフォルダーを選択して\n詳細を表示",
            Self::Ko => "파일 또는 폴더를 선택하여\n세부 정보 보기",
            Self::Zh => "选择文件或文件夹\n以查看详细信息",
            Self::Es => "Selecciona un archivo o carpeta\npara ver detalles",
            Self::Fr => "Sélectionnez un fichier ou dossier\npour voir les détails",
            Self::De => "Datei oder Ordner wählen,\num Details anzuzeigen",
        }
    }

    pub fn open(self) -> &'static str {
        match self {
            Self::En => "Open",
            Self::Id => "Buka",
            Self::Ja => "開く",
            Self::Ko => "열기",
            Self::Zh => "打开",
            Self::Es => "Abrir",
            Self::Fr => "Ouvrir",
            Self::De => "Öffnen",
        }
    }

    pub fn share(self) -> &'static str {
        match self {
            Self::En => "Share",
            Self::Id => "Bagikan",
            Self::Ja => "共有",
            Self::Ko => "공유",
            Self::Zh => "分享",
            Self::Es => "Compartir",
            Self::Fr => "Partager",
            Self::De => "Teilen",
        }
    }

    pub fn copy_path(self) -> &'static str {
        match self {
            Self::En => "Copy Path",
            Self::Id => "Salin Path",
            Self::Ja => "パスをコピー",
            Self::Ko => "경로 복사",
            Self::Zh => "复制路径",
            Self::Es => "Copiar ruta",
            Self::Fr => "Copier le chemin",
            Self::De => "Pfad kopieren",
        }
    }

    pub fn reveal_in_explorer(self) -> &'static str {
        match self {
            Self::En => "Show in Explorer",
            Self::Id => "Tampilkan di Explorer",
            Self::Ja => "エクスプローラーで表示",
            Self::Ko => "탐색기에서 보기",
            Self::Zh => "在资源管理器中显示",
            Self::Es => "Mostrar en el Explorador",
            Self::Fr => "Afficher dans l'Explorateur",
            Self::De => "Im Explorer anzeigen",
        }
    }

    pub fn open_in_new_tab(self) -> &'static str {
        match self {
            Self::En => "Open in new tab",
            Self::Id => "Buka di tab baru",
            Self::Ja => "新しいタブで開く",
            Self::Ko => "새 탭에서 열기",
            Self::Zh => "在新标签页中打开",
            Self::Es => "Abrir en nueva pestaña",
            Self::Fr => "Ouvrir dans un nouvel onglet",
            Self::De => "In neuem Tab öffnen",
        }
    }

    pub fn copy_ctx(self) -> &'static str {
        match self {
            Self::En => "Copy (Ctrl+C)",
            Self::Id => "Salin (Ctrl+C)",
            Self::Ja => "コピー (Ctrl+C)",
            Self::Ko => "복사 (Ctrl+C)",
            Self::Zh => "复制 (Ctrl+C)",
            Self::Es => "Copiar (Ctrl+C)",
            Self::Fr => "Copier (Ctrl+C)",
            Self::De => "Kopieren (Ctrl+C)",
        }
    }

    pub fn cut_ctx(self) -> &'static str {
        match self {
            Self::En => "Cut (Ctrl+X)",
            Self::Id => "Potong (Ctrl+X)",
            Self::Ja => "切り取り (Ctrl+X)",
            Self::Ko => "잘라내기 (Ctrl+X)",
            Self::Zh => "剪切 (Ctrl+X)",
            Self::Es => "Cortar (Ctrl+X)",
            Self::Fr => "Couper (Ctrl+X)",
            Self::De => "Ausschneiden (Ctrl+X)",
        }
    }

    pub fn paste_ctx(self) -> &'static str {
        match self {
            Self::En => "Paste here (Ctrl+V)",
            Self::Id => "Tempel di sini (Ctrl+V)",
            Self::Ja => "ここに貼り付け (Ctrl+V)",
            Self::Ko => "여기에 붙여넣기 (Ctrl+V)",
            Self::Zh => "粘贴到此处 (Ctrl+V)",
            Self::Es => "Pegar aquí (Ctrl+V)",
            Self::Fr => "Coller ici (Ctrl+V)",
            Self::De => "Hier einfügen (Ctrl+V)",
        }
    }

    pub fn rename_ctx(self) -> &'static str {
        match self {
            Self::En => "Rename (F2)",
            Self::Id => "Ganti Nama (F2)",
            Self::Ja => "名前の変更 (F2)",
            Self::Ko => "이름 바꾸기 (F2)",
            Self::Zh => "重命名 (F2)",
            Self::Es => "Renombrar (F2)",
            Self::Fr => "Renommer (F2)",
            Self::De => "Umbenennen (F2)",
        }
    }

    pub fn new_folder_ctx(self) -> &'static str {
        match self {
            Self::En => "New Folder",
            Self::Id => "Folder Baru",
            Self::Ja => "新しいフォルダー",
            Self::Ko => "새 폴더",
            Self::Zh => "新建文件夹",
            Self::Es => "Nueva carpeta",
            Self::Fr => "Nouveau dossier",
            Self::De => "Neuer Ordner",
        }
    }

    pub fn delete_ctx(self) -> &'static str {
        match self {
            Self::En => "Move to Recycle Bin (Del)",
            Self::Id => "Hapus ke Recycle Bin (Del)",
            Self::Ja => "ごみ箱へ移動 (Del)",
            Self::Ko => "휴지통으로 이동 (Del)",
            Self::Zh => "移至回收站 (Del)",
            Self::Es => "Mover a la Papelera (Del)",
            Self::Fr => "Mettre à la Corbeille (Del)",
            Self::De => "In Papierkorb verschieben (Del)",
        }
    }

    pub fn dark_mode(self) -> &'static str {
        match self {
            Self::En => "Dark Mode",
            Self::Id => "Mode Gelap",
            Self::Ja => "ダークモード",
            Self::Ko => "다크 모드",
            Self::Zh => "深色模式",
            Self::Es => "Modo oscuro",
            Self::Fr => "Mode sombre",
            Self::De => "Dunkelmodus",
        }
    }

    pub fn light_mode(self) -> &'static str {
        match self {
            Self::En => "Light Mode",
            Self::Id => "Mode Terang",
            Self::Ja => "ライトモード",
            Self::Ko => "라이트 모드",
            Self::Zh => "浅色模式",
            Self::Es => "Modo claro",
            Self::Fr => "Mode clair",
            Self::De => "Hellmodus",
        }
    }

    pub fn hide_details(self) -> &'static str {
        match self {
            Self::En => "Hide Details",
            Self::Id => "Sembunyikan Detail",
            Self::Ja => "詳細を隠す",
            Self::Ko => "세부 정보 숨기기",
            Self::Zh => "隐藏详情",
            Self::Es => "Ocultar detalles",
            Self::Fr => "Masquer les détails",
            Self::De => "Details ausblenden",
        }
    }

    pub fn show_details(self) -> &'static str {
        match self {
            Self::En => "Show Details",
            Self::Id => "Tampilkan Detail",
            Self::Ja => "詳細を表示",
            Self::Ko => "세부 정보 표시",
            Self::Zh => "显示详情",
            Self::Es => "Mostrar detalles",
            Self::Fr => "Afficher les détails",
            Self::De => "Details anzeigen",
        }
    }

    pub fn status_summary(self, total: usize, selected: usize) -> String {
        match self {
            Self::En => {
                let unit = if total == 1 { "item" } else { "items" };
                format!("{total} {unit} · {selected} selected")
            }
            Self::Id => format!("{total} item · {selected} dipilih"),
            Self::Ja => format!("{total} 項目 · {selected} 個選択中"),
            Self::Ko => format!("{total}개 항목 · {selected}개 선택됨"),
            Self::Zh => format!("{total} 项 · 已选 {selected} 项"),
            Self::Es => format!("{total} elementos · {selected} seleccionados"),
            Self::Fr => format!("{total} éléments · {selected} sélectionné(s)"),
            Self::De => format!("{total} Elemente · {selected} ausgewählt"),
        }
    }

    pub fn storage_summary(self, used: &str, total: &str) -> String {
        match self {
            Self::En => format!("{used} of {total} used"),
            Self::Id => format!("{used} dari {total} terpakai"),
            Self::Ja => format!("{total} 中 {used} 使用済み"),
            Self::Ko => format!("{total} 중 {used} 사용"),
            Self::Zh => format!("已用 {used} / 共 {total}"),
            Self::Es => format!("{used} de {total} usado"),
            Self::Fr => format!("{used} sur {total} utilisés"),
            Self::De => format!("{used} von {total} belegt"),
        }
    }

    pub fn rename_title(self) -> &'static str {
        match self {
            Self::En => "Rename",
            Self::Id => "Ganti Nama",
            Self::Ja => "名前の変更",
            Self::Ko => "이름 바꾸기",
            Self::Zh => "重命名",
            Self::Es => "Renombrar",
            Self::Fr => "Renommer",
            Self::De => "Umbenennen",
        }
    }

    pub fn new_folder_title(self) -> &'static str {
        match self {
            Self::En => "Create New Folder",
            Self::Id => "Buat Folder Baru",
            Self::Ja => "新しいフォルダーを作成",
            Self::Ko => "새 폴더 만들기",
            Self::Zh => "创建新文件夹",
            Self::Es => "Crear nueva carpeta",
            Self::Fr => "Créer un nouveau dossier",
            Self::De => "Neuen Ordner erstellen",
        }
    }

    pub fn default_new_folder(self) -> &'static str {
        match self {
            Self::En => "New Folder",
            Self::Id => "Folder Baru",
            Self::Ja => "新しいフォルダー",
            Self::Ko => "새 폴더",
            Self::Zh => "新建文件夹",
            Self::Es => "Nueva carpeta",
            Self::Fr => "Nouveau dossier",
            Self::De => "Neuer Ordner",
        }
    }

    pub fn new_custom_file_menu(self) -> &'static str {
        match self {
            Self::En => "Custom File...",
            Self::Id => "File Kustom...",
            Self::Ja => "カスタムファイル...",
            Self::Ko => "사용자 지정 파일...",
            Self::Zh => "自定义文件...",
            Self::Es => "Archivo personalizado...",
            Self::Fr => "Fichier personnalisé...",
            Self::De => "Benutzerdefinierte Datei...",
        }
    }

    pub fn new_custom_file_title(self) -> &'static str {
        match self {
            Self::En => "Create New File",
            Self::Id => "Buat File Baru",
            Self::Ja => "新しいファイルを作成",
            Self::Ko => "새 파일 만들기",
            Self::Zh => "创建新文件",
            Self::Es => "Crear nuevo archivo",
            Self::Fr => "Créer un nouveau fichier",
            Self::De => "Neue Datei erstellen",
        }
    }

    pub fn default_new_custom_file(self) -> &'static str {
        match self {
            Self::Id => "file_baru.txt",
            _ => "untitled.txt",
        }
    }

    pub fn created_toast(self, name: &str) -> String {
        match self {
            Self::En => format!("Created: {name}"),
            Self::Id => format!("Dibuat: {name}"),
            Self::Ja => format!("作成しました: {name}"),
            Self::Ko => format!("생성됨: {name}"),
            Self::Zh => format!("已创建: {name}"),
            Self::Es => format!("Creado: {name}"),
            Self::Fr => format!("Créé : {name}"),
            Self::De => format!("Erstellt: {name}"),
        }
    }

    pub fn auto_sort_downloads_label(self, enabled: bool) -> &'static str {
        match (self, enabled) {
            (Self::En, true) => "Auto-Sort Downloads: ON",
            (Self::En, false) => "Auto-Sort Downloads: OFF",
            (Self::Id, true) => "Saring Otomatis Downloads: AKTIF",
            (Self::Id, false) => "Saring Otomatis Downloads: NONAKTIF",
            (Self::Ja, true) => "ダウンロード自動整理: オン",
            (Self::Ja, false) => "ダウンロード自動整理: オフ",
            (Self::Ko, true) => "다운로드 자동 정리: 켜짐",
            (Self::Ko, false) => "다운로드 자동 정리: 꺼짐",
            (Self::Zh, true) => "下载自动分类: 开启",
            (Self::Zh, false) => "下载自动分类: 关闭",
            (Self::Es, true) => "Auto-ordenar Descargas: SÍ",
            (Self::Es, false) => "Auto-ordenar Descargas: NO",
            (Self::Fr, true) => "Tri auto Téléchargements : OUI",
            (Self::Fr, false) => "Tri auto Téléchargements : NON",
            (Self::De, true) => "Downloads auto-sortieren: AN",
            (Self::De, false) => "Downloads auto-sortieren: AUS",
        }
    }

    pub fn sort_downloads_now(self) -> &'static str {
        match self {
            Self::En => "Sort Downloads Now",
            Self::Id => "Rapikan Downloads Sekarang",
            Self::Ja => "今すぐダウンロードを整理",
            Self::Ko => "지금 다운로드 정리",
            Self::Zh => "立即整理下载文件夹",
            Self::Es => "Ordenar Descargas ahora",
            Self::Fr => "Trier les téléchargements",
            Self::De => "Downloads jetzt sortieren",
        }
    }

    pub fn download_sorted_toast(self, file_name: &str, bucket: &str) -> String {
        format!("Downloads: {file_name} -> {bucket}")
    }

    pub fn downloads_sorted_count_toast(self, count: usize) -> String {
        match self {
            Self::En => format!("Sorted {count} item(s) in Downloads"),
            Self::Id => format!("{count} file di Downloads dirapikan"),
            Self::Ja => format!("ダウンロード内の {count} 件を整理しました"),
            Self::Ko => format!("다운로드 {count}개 항목 정리 완료"),
            Self::Zh => format!("已整理下载中的 {count} 项"),
            Self::Es => format!("{count} archivo(s) ordenados en Descargas"),
            Self::Fr => format!("{count} élément(s) triés"),
            Self::De => format!("{count} Element(e) in Downloads sortiert"),
        }
    }

    pub fn new_shortcut_menu(self) -> &'static str {
        match self {
            Self::En => "Shortcut",
            Self::Id => "Pintasan",
            Self::Ja => "ショートカット",
            Self::Ko => "바로 가기",
            Self::Zh => "快捷方式",
            Self::Es => "Acceso directo",
            Self::Fr => "Raccourci",
            Self::De => "Verknüpfung",
        }
    }

    pub fn new_shortcut_title(self) -> &'static str {
        match self {
            Self::En => "Create Shortcut",
            Self::Id => "Buat Pintasan",
            Self::Ja => "ショートカットを作成",
            Self::Ko => "바로 가기 만들기",
            Self::Zh => "创建快捷方式",
            Self::Es => "Crear acceso directo",
            Self::Fr => "Créer un raccourci",
            Self::De => "Verknüpfung erstellen",
        }
    }

    pub fn download_rules_menu(self) -> &'static str {
        match self {
            Self::En => "Custom Sort Rules...",
            Self::Id => "Aturan Saring Kustom...",
            Self::Ja => "カスタム整理ルール...",
            Self::Ko => "사용자 지정 정리 규칙...",
            Self::Zh => "自定义分类规则...",
            Self::Es => "Reglas personalizadas...",
            Self::Fr => "Règles personnalisées...",
            Self::De => "Eigene Sortierregeln...",
        }
    }

    pub fn pinned_folders_section(self) -> &'static str {
        match self {
            Self::En => "Pinned Folders",
            Self::Id => "Folder Tersemat",
            Self::Ja => "ピン留めフォルダー",
            Self::Ko => "고정된 폴더",
            Self::Zh => "已固定文件夹",
            Self::Es => "Carpetas fijadas",
            Self::Fr => "Dossiers épinglés",
            Self::De => "Angeheftete Ordner",
        }
    }

    pub fn open_with(self) -> &'static str {
        match self {
            Self::En => "Open With...",
            Self::Id => "Buka Dengan...",
            Self::Ja => "プログラムから開く...",
            Self::Ko => "연결 프로그램...",
            Self::Zh => "打开方式...",
            Self::Es => "Abrir con...",
            Self::Fr => "Ouvrir avec...",
            Self::De => "Öffnen mit...",
        }
    }

    pub fn save(self) -> &'static str {
        match self {
            Self::En => "Save",
            Self::Id => "Simpan",
            Self::Ja => "保存",
            Self::Ko => "저장",
            Self::Zh => "保存",
            Self::Es => "Guardar",
            Self::Fr => "Enregistrer",
            Self::De => "Speichern",
        }
    }

    pub fn cancel(self) -> &'static str {
        match self {
            Self::En => "Cancel",
            Self::Id => "Batal",
            Self::Ja => "キャンセル",
            Self::Ko => "취소",
            Self::Zh => "取消",
            Self::Es => "Cancelar",
            Self::Fr => "Annuler",
            Self::De => "Abbrechen",
        }
    }

    pub fn copied_toast(self, name: &str) -> String {
        match self {
            Self::En => format!("Copied: {name}"),
            Self::Id => format!("Disalin: {name}"),
            Self::Ja => format!("コピーしました: {name}"),
            Self::Ko => format!("복사됨: {name}"),
            Self::Zh => format!("已复制: {name}"),
            Self::Es => format!("Copiado: {name}"),
            Self::Fr => format!("Copié : {name}"),
            Self::De => format!("Kopiert: {name}"),
        }
    }

    pub fn cut_toast(self, name: &str) -> String {
        match self {
            Self::En => format!("Ready to move: {name}"),
            Self::Id => format!("Siap dipindah: {name}"),
            Self::Ja => format!("移動の準備完了: {name}"),
            Self::Ko => format!("이동 준비됨: {name}"),
            Self::Zh => format!("准备移动: {name}"),
            Self::Es => format!("Listo para mover: {name}"),
            Self::Fr => format!("Prêt à déplacer : {name}"),
            Self::De => format!("Bereit zum Verschieben: {name}"),
        }
    }

    pub fn path_copied_toast(self) -> &'static str {
        match self {
            Self::En => "Path copied to clipboard",
            Self::Id => "Path disalin ke clipboard",
            Self::Ja => "パスをクリップボードにコピーしました",
            Self::Ko => "경로가 클립보드에 복사되었습니다",
            Self::Zh => "路径已复制到剪贴板",
            Self::Es => "Ruta copiada al portapapeles",
            Self::Fr => "Chemin copié dans le presse-papiers",
            Self::De => "Pfad in Zwischenablage kopiert",
        }
    }

    pub fn folder_not_found(self, path: &std::path::Path) -> String {
        match self {
            Self::En => format!("Folder not found: {}", path.display()),
            Self::Id => format!("Folder tidak ditemukan: {}", path.display()),
            Self::Ja => format!("フォルダーが見つかりません: {}", path.display()),
            Self::Ko => format!("폴더를 찾을 수 없습니다: {}", path.display()),
            Self::Zh => format!("找不到文件夹: {}", path.display()),
            Self::Es => format!("Carpeta no encontrada: {}", path.display()),
            Self::Fr => format!("Dossier introuvable : {}", path.display()),
            Self::De => format!("Ordner nicht gefunden: {}", path.display()),
        }
    }

    pub fn split_view(self) -> &'static str {
        match self {
            Self::En => "Split View",
            Self::Id => "Panel Ganda",
            Self::Ja => "分割表示",
            Self::Ko => "분할 보기",
            Self::Zh => "分栏视图",
            Self::Es => "Vista dividida",
            Self::Fr => "Vue partagée",
            Self::De => "Geteilte Ansicht",
        }
    }

    pub fn grid_view(self) -> &'static str {
        match self {
            Self::Ja => "グリッド",
            Self::Ko => "그리드",
            Self::Zh => "网格",
            Self::Es => "Cuadrícula",
            Self::Fr => "Grille",
            Self::De => "Raster",
            _ => "Grid",
        }
    }

    pub fn list_view(self) -> &'static str {
        match self {
            Self::En => "List",
            Self::Id => "Daftar",
            Self::Ja => "リスト",
            Self::Ko => "목록",
            Self::Zh => "列表",
            Self::Es => "Lista",
            Self::Fr => "Liste",
            Self::De => "Liste",
        }
    }

    pub fn hidden_label(self) -> &'static str {
        match self {
            Self::En => "Hidden",
            Self::Id => "Tersembunyi",
            Self::Ja => "隠しファイル",
            Self::Ko => "숨김 항목",
            Self::Zh => "隐藏项目",
            Self::Es => "Ocultos",
            Self::Fr => "Masqués",
            Self::De => "Ausgeblendet",
        }
    }

    pub fn open_in_terminal(self) -> &'static str {
        match self {
            Self::En => "Open in Terminal",
            Self::Id => "Buka di Terminal",
            Self::Ja => "ターミナルで開く",
            Self::Ko => "터미널에서 열기",
            Self::Zh => "在终端中打开",
            Self::Es => "Abrir en Terminal",
            Self::Fr => "Ouvrir dans le Terminal",
            Self::De => "Im Terminal öffnen",
        }
    }

    pub fn pin_to_sidebar(self) -> &'static str {
        match self {
            Self::En => "Pin to Sidebar",
            Self::Id => "Sematkan ke Sidebar",
            Self::Ja => "サイドバーに固定",
            Self::Ko => "사이드바에 고정",
            Self::Zh => "固定到侧边栏",
            Self::Es => "Fijar a la barra",
            Self::Fr => "Épingler à la barre",
            Self::De => "An Seitenleiste anheften",
        }
    }

    pub fn unpin_from_sidebar(self) -> &'static str {
        match self {
            Self::En => "Unpin from Sidebar",
            Self::Id => "Lepas dari Sidebar",
            Self::Ja => "ピン留めを解除",
            Self::Ko => "사이드바에서 고정 해제",
            Self::Zh => "从侧边栏取消固定",
            Self::Es => "Desfijar de la barra",
            Self::Fr => "Désépingler",
            Self::De => "Von Seitenleiste lösen",
        }
    }

    pub fn compress_zip(self) -> &'static str {
        match self {
            Self::En => "Compress to ZIP",
            Self::Id => "Kompres ke ZIP",
            Self::Ja => "ZIP に圧縮",
            Self::Ko => "ZIP으로 압축",
            Self::Zh => "压缩为 ZIP",
            Self::Es => "Comprimir en ZIP",
            Self::Fr => "Compresser en ZIP",
            Self::De => "Als ZIP komprimieren",
        }
    }

    pub fn extract_here(self) -> &'static str {
        match self {
            Self::En => "Extract Here",
            Self::Id => "Ekstrak di Sini",
            Self::Ja => "ここに展開",
            Self::Ko => "여기에 압축 풀기",
            Self::Zh => "解压到此处",
            Self::Es => "Extraer aquí",
            Self::Fr => "Extraire ici",
            Self::De => "Hier entpacken",
        }
    }

    pub fn bulk_rename_title(self) -> &'static str {
        match self {
            Self::En => "Bulk Rename",
            Self::Id => "Ganti Nama Massal",
            Self::Ja => "一括リネーム",
            Self::Ko => "일괄 이름 바꾸기",
            Self::Zh => "批量重命名",
            Self::Es => "Renombrado masivo",
            Self::Fr => "Renommage par lot",
            Self::De => "Massenumbenennung",
        }
    }

    pub fn command_palette_hint(self) -> &'static str {
        match self {
            Self::En => "Type a command or jump to folder...",
            Self::Id => "Ketik perintah atau lompat ke folder...",
            Self::Ja => "コマンドまたはフォルダーを入力...",
            Self::Ko => "명령어 또는 폴더 경로 입력...",
            Self::Zh => "输入命令或跳转到文件夹...",
            Self::Es => "Escribe un comando o ruta...",
            Self::Fr => "Tapez une commande ou un dossier...",
            Self::De => "Befehl oder Ordner eingeben...",
        }
    }

    pub fn drop_files_overlay(self) -> &'static str {
        match self {
            Self::En => "Drop files to copy into this folder",
            Self::Id => "Lepaskan file untuk menyalin ke folder ini",
            Self::Ja => "ドロップしてこのフォルダーにコピー",
            Self::Ko => "여기에 파일을 놓아 복사",
            Self::Zh => "拖放文件以复制到此文件夹",
            Self::Es => "Suelta archivos para copiar aquí",
            Self::Fr => "Déposez les fichiers pour copier ici",
            Self::De => "Dateien zum Kopieren hier ablegen",
        }
    }

    pub fn deep_search_done(self, count: usize) -> String {
        match self {
            Self::En => format!("Subfolder search: {count} matches"),
            Self::Id => format!("Pencarian subfolder: {count} hasil"),
            Self::Ja => format!("サブフォルダー検索: {count} 件"),
            Self::Ko => format!("하위 폴더 검색: {count}개 결과"),
            Self::Zh => format!("子文件夹搜索: {count} 个匹配"),
            Self::Es => format!("Búsqueda en subcarpetas: {count}"),
            Self::Fr => format!("Recherche sous-dossiers : {count}"),
            Self::De => format!("Unterordnersuche: {count} Treffer"),
        }
    }

    pub fn nothing_to_undo(self) -> &'static str {
        match self {
            Self::En => "Nothing to undo",
            Self::Id => "Tidak ada aksi untuk dibatalkan",
            Self::Ja => "元に戻す操作がありません",
            Self::Ko => "실행 취소할 작업이 없습니다",
            Self::Zh => "没有可撤销的操作",
            Self::Es => "Nada que deshacer",
            Self::Fr => "Rien à annuler",
            Self::De => "Nichts rückgängig zu machen",
        }
    }

    pub fn close_label(self) -> &'static str {
        match self {
            Self::En => "Close",
            Self::Id => "Tutup",
            Self::Ja => "閉じる",
            Self::Ko => "닫기",
            Self::Zh => "关闭",
            Self::Es => "Cerrar",
            Self::Fr => "Fermer",
            Self::De => "Schließen",
        }
    }

    pub fn disk_usage(self) -> &'static str {
        match self {
            Self::En => "Folder Sizes",
            Self::Id => "Ukuran Folder",
            Self::Ja => "フォルダーサイズ",
            Self::Ko => "폴더 크기",
            Self::Zh => "文件夹大小",
            Self::Es => "Tamaño de carpetas",
            Self::Fr => "Taille des dossiers",
            Self::De => "Ordnergrößen",
        }
    }

    pub fn properties_label(self) -> &'static str {
        match self {
            Self::En => "Properties (Alt+Enter)",
            Self::Id => "Properti (Alt+Enter)",
            Self::Ja => "プロパティ (Alt+Enter)",
            Self::Ko => "속성 (Alt+Enter)",
            Self::Zh => "属性 (Alt+Enter)",
            Self::Es => "Propiedades (Alt+Enter)",
            Self::Fr => "Propriétés (Alt+Enter)",
            Self::De => "Eigenschaften (Alt+Enter)",
        }
    }

    pub fn created_label(self) -> &'static str {
        match self {
            Self::En => "Created",
            Self::Id => "Dibuat",
            Self::Ja => "作成日時",
            Self::Ko => "만든 날짜",
            Self::Zh => "创建时间",
            Self::Es => "Creado",
            Self::Fr => "Créé",
            Self::De => "Erstellt",
        }
    }

    pub fn accessed_label(self) -> &'static str {
        match self {
            Self::En => "Accessed",
            Self::Id => "Diakses",
            Self::Ja => "アクセス日時",
            Self::Ko => "액세스한 날짜",
            Self::Zh => "访问时间",
            Self::Es => "Accedido",
            Self::Fr => "Accédé",
            Self::De => "Zugriff",
        }
    }

    pub fn readonly_label(self) -> &'static str {
        match self {
            Self::En => "Read-only",
            Self::Id => "Hanya-baca",
            Self::Ja => "読み取り専用",
            Self::Ko => "읽기 전용",
            Self::Zh => "只读",
            Self::Es => "Solo lectura",
            Self::Fr => "Lecture seule",
            Self::De => "Schreibgeschützt",
        }
    }

    pub fn working_label(self) -> &'static str {
        match self {
            Self::En => "Working...",
            Self::Id => "Memproses...",
            Self::Ja => "処理中...",
            Self::Ko => "작업 중...",
            Self::Zh => "正在处理...",
            Self::Es => "Procesando...",
            Self::Fr => "En cours...",
            Self::De => "Wird ausgeführt...",
        }
    }

    pub fn smart_cleanup(self) -> &'static str {
        match self {
            Self::En => "Smart Cleanup",
            Self::Id => "Rapikan Folder",
            Self::Ja => "スマート整理",
            Self::Ko => "스마트 정리",
            Self::Zh => "智能整理",
            Self::Es => "Limpieza inteligente",
            Self::Fr => "Nettoyage intelligent",
            Self::De => "Intelligente Bereinigung",
        }
    }

    pub fn find_duplicates(self) -> &'static str {
        match self {
            Self::En => "Find Duplicates",
            Self::Id => "Cari Duplikat",
            Self::Ja => "重複ファイルを検索",
            Self::Ko => "중복 파일 찾기",
            Self::Zh => "查找重复文件",
            Self::Es => "Buscar duplicados",
            Self::Fr => "Trouver les doublons",
            Self::De => "Duplikate finden",
        }
    }

    pub fn global_search(self) -> &'static str {
        match self {
            Self::En => "Global Search",
            Self::Id => "Cari Global",
            Self::Ja => "全体検索",
            Self::Ko => "전체 검색",
            Self::Zh => "全局搜索",
            Self::Es => "Búsqueda global",
            Self::Fr => "Recherche globale",
            Self::De => "Globale Suche",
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
            (Self::Ja, true) => "コンパクト",
            (Self::Ja, false) => "標準",
            (Self::Ko, true) => "좁게",
            (Self::Ko, false) => "여유롭게",
            (Self::Zh, true) => "紧凑",
            (Self::Zh, false) => "舒适",
            (Self::Es, true) => "Compacto",
            (Self::Es, false) => "Cómodo",
            (Self::Fr, true) => "Compact",
            (Self::Fr, false) => "Confortable",
            (Self::De, true) => "Kompakt",
            (Self::De, false) => "Komfortabel",
        }
    }

    pub fn tags_section(self) -> &'static str {
        match self {
            Self::En | Self::Id => "Tags",
            Self::Ja => "タグ",
            Self::Ko => "태그",
            Self::Zh => "标签",
            Self::Es => "Etiquetas",
            Self::Fr => "Étiquettes",
            Self::De => "Tags",
        }
    }

    pub fn tag_label(self, key: &str) -> &'static str {
        match (key, self) {
            ("important", Lang::En) => "Important",
            ("important", Lang::Id) => "Penting",
            ("important", Lang::Ja) => "重要",
            ("important", Lang::Ko) => "중요",
            ("important", Lang::Zh) => "重要",
            ("important", Lang::Es) => "Importante",
            ("important", Lang::Fr) => "Important",
            ("important", Lang::De) => "Wichtig",
            ("work", Lang::En) => "Work",
            ("work", Lang::Id) => "Kerja",
            ("work", Lang::Ja) => "仕事",
            ("work", Lang::Ko) => "업무",
            ("work", Lang::Zh) => "工作",
            ("work", Lang::Es) => "Trabajo",
            ("work", Lang::Fr) => "Travail",
            ("work", Lang::De) => "Arbeit",
            ("review", Lang::En) => "Review",
            ("review", Lang::Id) => "Revisi",
            ("review", Lang::Ja) => "確認",
            ("review", Lang::Ko) => "검토",
            ("review", Lang::Zh) => "待审",
            ("review", Lang::Es) => "Revisar",
            ("review", Lang::Fr) => "À revoir",
            ("review", Lang::De) => "Prüfen",
            ("done", Lang::En) => "Done",
            ("done", Lang::Id) => "Selesai",
            ("done", Lang::Ja) => "完了",
            ("done", Lang::Ko) => "완료",
            ("done", Lang::Zh) => "完成",
            ("done", Lang::Es) => "Hecho",
            ("done", Lang::Fr) => "Terminé",
            ("done", Lang::De) => "Erledigt",
            _ => "Tag",
        }
    }

    #[allow(dead_code)]
    pub fn clear_tag(self) -> &'static str {
        match self {
            Self::En => "Clear Tag",
            Self::Id => "Hapus Tag",
            Self::Ja => "タグを解除",
            Self::Ko => "태그 지우기",
            Self::Zh => "清除标签",
            Self::Es => "Quitar etiqueta",
            Self::Fr => "Effacer l'étiquette",
            Self::De => "Tag entfernen",
        }
    }

    pub fn dimensions_label(self) -> &'static str {
        match self {
            Self::En => "Dimensions",
            Self::Id => "Dimensi",
            Self::Ja => "サイズ",
            Self::Ko => "크기(px)",
            Self::Zh => "尺寸",
            Self::Es => "Dimensiones",
            Self::Fr => "Dimensions",
            Self::De => "Abmessungen",
        }
    }

    pub fn archive_contents(self) -> &'static str {
        match self {
            Self::En => "Archive contents",
            Self::Id => "Isi arsip",
            Self::Ja => "アーカイブの内容",
            Self::Ko => "압축 파일 내용",
            Self::Zh => "压缩包内容",
            Self::Es => "Contenido del archivo",
            Self::Fr => "Contenu de l'archive",
            Self::De => "Archivinhalt",
        }
    }

    pub fn apply_label(self) -> &'static str {
        match self {
            Self::En => "Apply",
            Self::Id => "Terapkan",
            Self::Ja => "適用",
            Self::Ko => "적용",
            Self::Zh => "应用",
            Self::Es => "Aplicar",
            Self::Fr => "Appliquer",
            Self::De => "Anwenden",
        }
    }

    pub fn welcome_back(self, user: &str) -> String {
        match self {
            Self::En => format!("Welcome back, {user}"),
            Self::Id => format!("Selamat datang, {user}"),
            Self::Ja => format!("おかえりなさい、{user}"),
            Self::Ko => format!("환영합니다, {user}"),
            Self::Zh => format!("欢迎回来，{user}"),
            Self::Es => format!("Bienvenido, {user}"),
            Self::Fr => format!("Bon retour, {user}"),
            Self::De => format!("Willkommen zurück, {user}"),
        }
    }

    pub fn quick_access(self) -> &'static str {
        match self {
            Self::En => "Quick access",
            Self::Id => "Akses cepat",
            Self::Ja => "クイックアクセス",
            Self::Ko => "빠른 액세스",
            Self::Zh => "快速访问",
            Self::Es => "Acceso rápido",
            Self::Fr => "Accès rapide",
            Self::De => "Schnellzugriff",
        }
    }

    pub fn drives_section(self) -> &'static str {
        match self {
            Self::En => "Drives",
            Self::Id => "Drive",
            Self::Ja => "ドライブ",
            Self::Ko => "드라이브",
            Self::Zh => "驱动器",
            Self::Es => "Unidades",
            Self::Fr => "Lecteurs",
            Self::De => "Laufwerke",
        }
    }

    pub fn recently_modified(self) -> &'static str {
        match self {
            Self::En => "Recently modified",
            Self::Id => "Baru diubah",
            Self::Ja => "最近の更新",
            Self::Ko => "최근 수정됨",
            Self::Zh => "最近修改",
            Self::Es => "Modificados recientemente",
            Self::Fr => "Modifiés récemment",
            Self::De => "Zuletzt geändert",
        }
    }

    pub fn pinned_label(self) -> &'static str {
        match self {
            Self::En => "Pinned",
            Self::Id => "Disematkan",
            Self::Ja => "ピン留め",
            Self::Ko => "고정됨",
            Self::Zh => "已固定",
            Self::Es => "Fijado",
            Self::Fr => "Épinglé",
            Self::De => "Angeheftet",
        }
    }

    pub fn drive_free_summary(self, used: &str, total: &str, free: &str) -> String {
        match self {
            Self::En => format!("{used} of {total} used · {free} free"),
            Self::Id => format!("{used} dari {total} terpakai · {free} bebas"),
            Self::Ja => format!("{used} / {total} 使用済み · 空き {free}"),
            Self::Ko => format!("{used} / {total} 사용 · {free} 여유"),
            Self::Zh => format!("已用 {used} / {total} · 可用 {free}"),
            Self::Es => format!("{used} de {total} usado · {free} libre"),
            Self::Fr => format!("{used} / {total} utilisés · {free} libre"),
            Self::De => format!("{used} von {total} belegt · {free} frei"),
        }
    }

    pub fn properties_title(self) -> &'static str {
        match self {
            Self::En => "Properties",
            Self::Id => "Properti",
            Self::Ja => "プロパティ",
            Self::Ko => "속성",
            Self::Zh => "属性",
            Self::Es => "Propiedades",
            Self::Fr => "Propriétés",
            Self::De => "Eigenschaften",
        }
    }

    pub fn folder_size_computing(self) -> &'static str {
        match self {
            Self::En => "Calculating...",
            Self::Id => "Menghitung...",
            Self::Ja => "計算中...",
            Self::Ko => "계산 중...",
            Self::Zh => "计算中...",
            Self::Es => "Calculando...",
            Self::Fr => "Calcul en cours...",
            Self::De => "Wird berechnet...",
        }
    }

    pub fn conflict_title(self, count: usize) -> String {
        match self {
            Self::En => if count == 1 { "Replace this file?".to_owned() } else { format!("Replace {count} files?") },
            Self::Id => if count == 1 { "Timpa file ini?".to_owned() } else { format!("Timpa {count} file?") },
            Self::Ja => if count == 1 { "このファイルを置き換えますか？".to_owned() } else { format!("{count} 個のファイルを置き換えますか？") },
            Self::Ko => if count == 1 { "이 파일을 바꾸시겠습니까?".to_owned() } else { format!("{count}개 파일을 바꾸시겠습니까?") },
            Self::Zh => if count == 1 { "替换此文件？".to_owned() } else { format!("替换 {count} 个文件？") },
            Self::Es => if count == 1 { "¿Reemplazar este archivo?".to_owned() } else { format!("¿Reemplazar {count} archivos?") },
            Self::Fr => if count == 1 { "Remplacer ce fichier ?".to_owned() } else { format!("Remplacer {count} fichiers ?") },
            Self::De => if count == 1 { "Diese Datei ersetzen?".to_owned() } else { format!("{count} Dateien ersetzen?") },
        }
    }

    pub fn conflict_same_desc(self, size: &str, dt: &str) -> String {
        match self {
            Self::En => format!(" already exists in this folder. Both copies are {size} and dated {dt}."),
            Self::Id => format!(" sudah ada di folder ini. Kedua salinan berukuran {size} dan bertanggal {dt}."),
            Self::Ja => format!(" はこのフォルダーに既に存在します。両方とも {size} ({dt}) です。"),
            Self::Ko => format!(" 항목이 이 폴더에 이미 있습니다. 두 파일 모두 {size} ({dt})입니다."),
            Self::Zh => format!(" 已在此文件夹中存在。两份副本均为 {size} ({dt})。"),
            Self::Es => format!(" ya existe en esta carpeta. Ambas copias son de {size} ({dt})."),
            Self::Fr => format!(" existe déjà dans ce dossier. Les deux font {size} ({dt})."),
            Self::De => format!(" existiert bereits in diesem Ordner. Beide sind {size} ({dt})."),
        }
    }

    pub fn conflict_diff_desc(self, src_sz: &str, src_dt: &str, dst_sz: &str, dst_dt: &str) -> String {
        match self {
            Self::En => format!(" already exists in this folder. Incoming is {src_sz} ({src_dt}); existing is {dst_sz} ({dst_dt})."),
            Self::Id => format!(" sudah ada di folder ini. File baru {src_sz} ({src_dt}); file lama {dst_sz} ({dst_dt})."),
            Self::Ja => format!(" は既に存在します。新しいファイル: {src_sz} ({src_dt})、既存: {dst_sz} ({dst_dt})。"),
            Self::Ko => format!(" 항목이 이미 있습니다. 새 파일: {src_sz} ({src_dt}), 기존: {dst_sz} ({dst_dt})."),
            Self::Zh => format!(" 已存在。传入: {src_sz} ({src_dt})；现有: {dst_sz} ({dst_dt})。"),
            Self::Es => format!(" ya existe. Nuevo: {src_sz} ({src_dt}); existente: {dst_sz} ({dst_dt})."),
            Self::Fr => format!(" existe déjà. Nouveau : {src_sz} ({src_dt}) ; existant : {dst_sz} ({dst_dt})."),
            Self::De => format!(" existiert bereits. Neu: {src_sz} ({src_dt}); vorhanden: {dst_sz} ({dst_dt})."),
        }
    }

    pub fn conflict_multi_desc(self, count: usize) -> String {
        match self {
            Self::En => format!("{count} items already exist in this folder:"),
            Self::Id => format!("{count} item sudah ada di folder ini:"),
            Self::Ja => format!("{count} 個の項目が既に存在します:"),
            Self::Ko => format!("{count}개 항목이 이미 있습니다:"),
            Self::Zh => format!("此文件夹中已存在 {count} 个项目:"),
            Self::Es => format!("{count} elementos ya existen en esta carpeta:"),
            Self::Fr => format!("{count} éléments existent déjà dans ce dossier :"),
            Self::De => format!("{count} Elemente existieren bereits in diesem Ordner:"),
        }
    }

    pub fn conflict_skip(self) -> &'static str {
        match self {
            Self::En => "Skip",
            Self::Id => "Lewati",
            Self::Ja => "スキップ",
            Self::Ko => "건너뛰기",
            Self::Zh => "跳过",
            Self::Es => "Omitir",
            Self::Fr => "Ignorer",
            Self::De => "Überspringen",
        }
    }

    pub fn conflict_if_newer(self) -> &'static str {
        match self {
            Self::En => "If newer",
            Self::Id => "Jika terbaru",
            Self::Ja => "新しければ上書き",
            Self::Ko => "더 최신인 경우",
            Self::Zh => "若较新则覆盖",
            Self::Es => "Si es más nuevo",
            Self::Fr => "Si plus récent",
            Self::De => "Falls neuer",
        }
    }

    pub fn conflict_overwrite(self) -> &'static str {
        match self {
            Self::En => "Overwrite",
            Self::Id => "Timpa",
            Self::Ja => "上書き",
            Self::Ko => "덮어쓰기",
            Self::Zh => "覆盖",
            Self::Es => "Sobrescribir",
            Self::Fr => "Écraser",
            Self::De => "Überschreiben",
        }
    }

    pub fn conflict_keep_both(self) -> &'static str {
        match self {
            Self::En => "Keep both",
            Self::Id => "Simpan keduanya",
            Self::Ja => "両方残す",
            Self::Ko => "둘 다 유지",
            Self::Zh => "保留两者",
            Self::Es => "Conservar ambos",
            Self::Fr => "Garder les deux",
            Self::De => "Beide behalten",
        }
    }

    pub fn confirm_delete_title(self, count: usize) -> String {
        match self {
            Self::En => if count == 1 { "Move to Recycle Bin?".to_owned() } else { format!("Move {count} items to Recycle Bin?") },
            Self::Id => if count == 1 { "Pindahkan ke Recycle Bin?".to_owned() } else { format!("Pindahkan {count} item ke Recycle Bin?") },
            Self::Ja => if count == 1 { "ごみ箱に移動しますか？".to_owned() } else { format!("{count} 個の項目をごみ箱に移動しますか？") },
            Self::Ko => if count == 1 { "휴지통으로 이동할까요?".to_owned() } else { format!("{count}개 항목을 휴지통으로 이동할까요?") },
            Self::Zh => if count == 1 { "移到回收站？".to_owned() } else { format!("将 {count} 个项目移到回收站？") },
            Self::Es => if count == 1 { "¿Mover a la Papelera?".to_owned() } else { format!("¿Mover {count} elementos a la Papelera?") },
            Self::Fr => if count == 1 { "Déplacer vers la Corbeille ?".to_owned() } else { format!("Déplacer {count} éléments vers la Corbeille ?") },
            Self::De => if count == 1 { "In den Papierkorb verschieben?".to_owned() } else { format!("{count} Elemente in den Papierkorb?") },
        }
    }

    pub fn confirm_delete_desc(self, name: &str, count: usize) -> String {
        match self {
            Self::En => if count == 1 { format!("Move \"{name}\" to the Recycle Bin. You can restore it later from there.") } else { format!("{count} selected items will be sent to the Recycle Bin.") },
            Self::Id => if count == 1 { format!("Pindahkan \"{name}\" ke Recycle Bin. Anda masih dapat memulihkannya nanti.") } else { format!("{count} item terpilih akan dipindahkan ke Recycle Bin.") },
            Self::Ja => if count == 1 { format!("「{name}」をごみ箱に移動します。") } else { format!("選択した {count} 個の項目をごみ箱に移動します。") },
            Self::Ko => if count == 1 { format!("\"{name}\" 항목을 휴지통으로 보냅니다.") } else { format!("선택한 {count}개 항목을 휴지통으로 보냅니다.") },
            Self::Zh => if count == 1 { format!("将 \"{name}\" 移到回收站。") } else { format!("将所选 {count} 个项目移到回收站。") },
            Self::Es => if count == 1 { format!("Mover \"{name}\" a la Papelera de reciclaje.") } else { format!("Se moverán {count} elementos a la Papelera.") },
            Self::Fr => if count == 1 { format!("Déplacer « {name} » vers la Corbeille.") } else { format!("{count} éléments seront déplacés vers la Corbeille.") },
            Self::De => if count == 1 { format!("„{name}“ in den Papierkorb verschieben.") } else { format!("{count} Elemente werden in den Papierkorb verschoben.") },
        }
    }

    pub fn delete_label(self) -> &'static str {
        match self {
            Self::En => "Delete",
            Self::Id => "Hapus",
            Self::Ja => "削除",
            Self::Ko => "삭제",
            Self::Zh => "删除",
            Self::Es => "Eliminar",
            Self::Fr => "Supprimer",
            Self::De => "Löschen",
        }
    }

    pub fn search_settings_hint(self) -> &'static str {
        match self {
            Self::En => "Search settings...",
            Self::Id => "Cari pengaturan...",
            Self::Ja => "設定を検索...",
            Self::Ko => "설정 검색...",
            Self::Zh => "搜索设置...",
            Self::Es => "Buscar ajustes...",
            Self::Fr => "Rechercher...",
            Self::De => "Einstellungen suchen...",
        }
    }

    pub fn search_results_title(self) -> &'static str {
        match self {
            Self::En => "Search Results",
            Self::Id => "Hasil Pencarian",
            Self::Ja => "検索結果",
            Self::Ko => "검색 결과",
            Self::Zh => "搜索结果",
            Self::Es => "Resultados",
            Self::Fr => "Résultats",
            Self::De => "Suchergebnisse",
        }
    }

    pub fn search_results_subtitle(self, query: &str) -> String {
        match self {
            Self::En => format!("Showing settings matching \"{query}\""),
            Self::Id => format!("Menampilkan pengaturan untuk \"{query}\""),
            Self::Ja => format!("「{query}」に一致する設定"),
            Self::Ko => format!("\"{query}\" 검색 결과"),
            Self::Zh => format!("匹配 \"{query}\" 的设置"),
            Self::Es => format!("Ajustes que coinciden con \"{query}\""),
            Self::Fr => format!("Paramètres pour « {query} »"),
            Self::De => format!("Einstellungen für „{query}“"),
        }
    }

    pub fn settings_group_options(self) -> &'static str {
        match self {
            Self::En => "OPTIONS",
            Self::Id => "OPSI",
            Self::Ja => "オプション",
            Self::Ko => "옵션",
            Self::Zh => "选项",
            Self::Es => "OPCIONES",
            Self::Fr => "OPTIONS",
            Self::De => "OPTIONEN",
        }
    }

    pub fn settings_group_system(self) -> &'static str {
        match self {
            Self::En => "ADMIN & SYSTEM",
            Self::Id => "ADMIN & SISTEM",
            Self::Ja => "管理・システム",
            Self::Ko => "관리 및 시스템",
            Self::Zh => "管理与系统",
            Self::Es => "SISTEMA",
            Self::Fr => "SYSTÈME",
            Self::De => "SYSTEM",
        }
    }

    pub fn reset_defaults_label(self) -> &'static str {
        match self {
            Self::En => "Reset all to default",
            Self::Id => "Reset ke bawaan",
            Self::Ja => "既定値に戻す",
            Self::Ko => "기본값으로 재설정",
            Self::Zh => "恢复默认设置",
            Self::Es => "Restablecer valores",
            Self::Fr => "Réinitialiser",
            Self::De => "Zurücksetzen",
        }
    }

    pub fn tab_general(self) -> &'static str {
        match self {
            Self::En => "General",
            Self::Id => "Umum",
            Self::Ja => "一般",
            Self::Ko => "일반",
            Self::Zh => "常规",
            Self::Es => "General",
            Self::Fr => "Général",
            Self::De => "Allgemein",
        }
    }

    pub fn tab_appearance(self) -> &'static str {
        match self {
            Self::En => "Appearance",
            Self::Id => "Tampilan",
            Self::Ja => "外観",
            Self::Ko => "모양",
            Self::Zh => "外观",
            Self::Es => "Apariencia",
            Self::Fr => "Apparence",
            Self::De => "Darstellung",
        }
    }

    pub fn tab_behavior(self) -> &'static str {
        match self {
            Self::En => "Behavior",
            Self::Id => "Perilaku",
            Self::Ja => "動作",
            Self::Ko => "동작",
            Self::Zh => "行为",
            Self::Es => "Comportamiento",
            Self::Fr => "Comportement",
            Self::De => "Verhalten",
        }
    }

    pub fn tab_downloads(self) -> &'static str {
        match self {
            Self::En => "Downloads",
            Self::Id => "Unduhan",
            Self::Ja => "ダウンロード",
            Self::Ko => "다운로드",
            Self::Zh => "下载",
            Self::Es => "Descargas",
            Self::Fr => "Téléchargements",
            Self::De => "Downloads",
        }
    }

    pub fn tab_system(self) -> &'static str {
        match self {
            Self::En => "System & Tools",
            Self::Id => "Sistem & Alat",
            Self::Ja => "システムとツール",
            Self::Ko => "시스템 및 도구",
            Self::Zh => "系统与工具",
            Self::Es => "Sistema",
            Self::Fr => "Système",
            Self::De => "System",
        }
    }

    pub fn tab_subtitle(self, idx: u8) -> &'static str {
        match (self, idx) {
            (Self::Id, 0) => "Atur bahasa tampilan, mode tampilan default, kerapatan layout, dan panel.",
            (Self::Id, 1) => "Sesuaikan preset tema, warna aksen, dan gaya visual Endfex.",
            (Self::Id, 2) => "Atur navigasi klik/keyboard, konfirmasi hapus, grup Unduhan, dan konflik file.",
            (Self::Id, 3) => "Kelola pengelompokan otomatis folder Downloads dan aturan ekstensi kustom.",
            (Self::Id, _) => "Lihat versi aplikasi, integrasi Windows Explorer, hak admin, dan cache lokal.",
            (Self::Ja, 0) => "表示言語、既定のレイアウト、行間隔、パネル表示を設定します。",
            (Self::Ja, 1) => "テーマプリセットとアクセントカラーをカスタマイズします。",
            (Self::Ja, 2) => "クリック操作、削除確認、ダウンロード整理、ファイル競合を設定します。",
            (Self::Ja, 3) => "Downloads 自動仕分けと拡張子ルールを管理します。",
            (Self::Ja, _) => "バージョン、エクスプローラー連携、管理者権限、キャッシュを管理します。",
            (Self::Ko, 0) => "표시 언어, 기본 보기 모드, 밀도 및 패널 표시를 설정합니다.",
            (Self::Ko, 1) => "테마 프리셋 및 강조 색상을 사용자 지정합니다.",
            (Self::Ko, 2) => "클릭 열기, 삭제 확인, 다운로드 그룹화 및 충돌 처리를 제어합니다.",
            (Self::Ko, 3) => "자동 다운로드 정리 및 확장자 규칙을 관리합니다.",
            (Self::Ko, _) => "앱 버전, 탐색기 통합, 관리자 권한 및 캐시를 확인합니다.",
            (Self::Zh, 0) => "配置显示语言、默认视图、布局密度和面板显示。",
            (Self::Zh, 1) => "自定义主题预设和强调色。",
            (Self::Zh, 2) => "控制单击打开、删除确认、下载分组和文件冲突处理。",
            (Self::Zh, 3) => "管理下载文件夹自动分类和自定义扩展名规则。",
            (Self::Zh, _) => "查看应用版本、资源管理器集成、管理员权限和本地缓存。",
            (Self::Es, 0) => "Configura el idioma, vista predeterminada, densidad y paneles.",
            (Self::Es, 1) => "Personaliza los temas y el color de acento en Endfex.",
            (Self::Es, 2) => "Controla clic único, confirmación de borrado, descargas y conflictos.",
            (Self::Es, 3) => "Gestiona la organización automática de Descargas y reglas de extensión.",
            (Self::Es, _) => "Versión, integración con el Explorador, permisos y caché local.",
            (Self::Fr, 0) => "Configurez la langue, la vue par défaut, la densité et les panneaux.",
            (Self::Fr, 1) => "Personnalisez le thème et la couleur d'accentuation d'Endfex.",
            (Self::Fr, 2) => "Contrôlez le simple clic, la confirmation de suppression et les conflits.",
            (Self::Fr, 3) => "Gérez le tri automatique des Téléchargements et les règles par extension.",
            (Self::Fr, _) => "Version, intégration Explorateur, élévation et caches locaux.",
            (Self::De, 0) => "Sprache, Standardansicht, Dichte und sichtbare Bereiche festlegen.",
            (Self::De, 1) => "Theme-Presets und Akzentfarben für Endfex anpassen.",
            (Self::De, 2) => "Einfachklick, Löschbestätigung, Downloads und Konfliktlösung steuern.",
            (Self::De, 3) => "Automatische Download-Sortierung und Dateityp-Regeln verwalten.",
            (Self::De, _) => "App-Version, Explorer-Integration, Admin-Modus und Cache.",
            (_, 0) => "Configure display language, default view mode, layout density, and panel visibility.",
            (_, 1) => "Customize theme presets, accent colors, and visual styling across Endfex.",
            (_, 2) => "Control click/keyboard navigation, delete prompts, Downloads grouping, and conflicts.",
            (_, 3) => "Manage automatic Downloads organization and custom extension routing rules.",
            _ => "View app version, Windows Explorer integration, elevation, and local caches.",
        }
    }

    pub fn language_title(self) -> &'static str {
        match self {
            Self::En => "Language",
            Self::Id => "Bahasa",
            Self::Ja => "言語",
            Self::Ko => "언어",
            Self::Zh => "语言",
            Self::Es => "Idioma",
            Self::Fr => "Langue",
            Self::De => "Sprache",
        }
    }

    pub fn single_click_title(self) -> &'static str {
        match self {
            Self::En => "Single-click to open",
            Self::Id => "Klik sekali untuk membuka",
            Self::Ja => "シングルクリックで開く",
            Self::Ko => "한 번 클릭으로 열기",
            Self::Zh => "单击打开项目",
            Self::Es => "Abrir con un solo clic",
            Self::Fr => "Ouvrir d'un simple clic",
            Self::De => "Mit Einfachklick öffnen",
        }
    }

    pub fn single_click_desc(self) -> &'static str {
        match self {
            Self::En => "Open folders and files on single click (use Ctrl+Click to select without opening).",
            Self::Id => "Buka folder dan file dengan sekali klik (pakai Ctrl+Klik untuk memilih saja).",
            Self::Ja => "シングルクリックでフォルダーやファイルを開きます（選択のみは Ctrl+クリック）。",
            Self::Ko => "한 번 클릭하여 폴더와 파일을 엽니다 (선택만 하려면 Ctrl+클릭).",
            Self::Zh => "单击即可打开文件夹或文件（仅选中请按住 Ctrl+单击）。",
            Self::Es => "Abre carpetas y archivos con un clic (Ctrl+Clic para seleccionar).",
            Self::Fr => "Ouvre dossiers et fichiers au simple clic (Ctrl+Clic pour sélectionner).",
            Self::De => "Ordner und Dateien per Einfachklick öffnen (Strg+Klick zum Markieren).",
        }
    }

    pub fn confirm_delete_setting_title(self) -> &'static str {
        match self {
            Self::En => "Confirm before deleting",
            Self::Id => "Konfirmasi sebelum menghapus",
            Self::Ja => "削除前に確認する",
            Self::Ko => "삭제 전 확인",
            Self::Zh => "删除前确认",
            Self::Es => "Confirmar antes de eliminar",
            Self::Fr => "Confirmer avant de supprimer",
            Self::De => "Vor dem Löschen bestätigen",
        }
    }

    pub fn confirm_delete_setting_desc(self) -> &'static str {
        match self {
            Self::En => "Show a confirmation dialog before moving files or folders to the Recycle Bin.",
            Self::Id => "Tampilkan dialog konfirmasi sebelum memindahkan file atau folder ke Recycle Bin.",
            Self::Ja => "ごみ箱に移動する前に確認ダイアログを表示します。",
            Self::Ko => "파일이나 폴더를 휴지통으로 보내기 전에 확인 창을 표시합니다.",
            Self::Zh => "将文件或文件夹移至回收站前显示确认对话框。",
            Self::Es => "Mostrar confirmación antes de enviar archivos a la Papelera.",
            Self::Fr => "Afficher une confirmation avant de déplacer vers la Corbeille.",
            Self::De => "Bestätigung vor dem Verschieben in den Papierkorb anzeigen.",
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
        assert_eq!(Lang::Ja.code(), "JP");
        assert_eq!(Lang::Ko.code(), "KR");
        assert_eq!(Lang::Zh.code(), "CN");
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
