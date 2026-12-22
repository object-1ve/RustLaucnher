//! OS integration: Shell icons/shortcuts/AppsFolder, launching files, start
//! menu scanning, file operations, autostart task, and window-level Win32
//! helpers. All blocking calls live here so GPUI tasks can run them on the
//! background executor.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{FileInfo, START_MENU, generate_id, is_uninstall_entry};

pub const APPS_FOLDER_PREFIX: &str = "shell:AppsFolder\\";

pub fn apps_folder_app_id(path: &str) -> Option<&str> {
    let path = path.trim();
    let prefix = APPS_FOLDER_PREFIX;
    if path.get(..prefix.len())?.eq_ignore_ascii_case(prefix) {
        let app_id = &path[prefix.len()..];
        if !app_id.is_empty() {
            return Some(app_id);
        }
    }
    None
}

pub fn apps_folder_path(app_id: &str) -> String {
    format!("{APPS_FOLDER_PREFIX}{app_id}")
}

#[cfg(target_os = "windows")]
pub fn ensure_com_ready() {
    use std::cell::Cell;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    thread_local! {
        static COM_READY: Cell<bool> = const { Cell::new(false) };
    }
    COM_READY.with(|ready| {
        if !ready.get() {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            ready.set(true);
        }
    });
}

#[cfg(target_os = "windows")]
pub fn create_apps_folder_item(app_id: &str) -> windows::core::Result<windows::Win32::UI::Shell::IShellItem> {
    use windows::Win32::UI::Shell::{FOLDERID_AppsFolder, SHCreateItemInKnownFolder};
    use windows::core::{HSTRING, PCWSTR};

    let h_app = HSTRING::from(app_id);
    unsafe { SHCreateItemInKnownFolder(&FOLDERID_AppsFolder, 0, PCWSTR(h_app.as_ptr())) }
}

#[cfg(target_os = "windows")]
pub fn apps_folder_item_exists(app_id: &str) -> bool {
    ensure_com_ready();
    create_apps_folder_item(app_id).is_ok()
}

/// Resolve a `.lnk` to `(target, args)` when the target exists; otherwise
/// return the original path and `None`.
pub fn resolve_shortcut(path: &str) -> (String, Option<String>) {
    #[cfg(target_os = "windows")]
    {
        if path.to_lowercase().ends_with(".lnk") {
            use windows::Win32::System::Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM,
            };
            use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
            use windows::core::{ComInterface, HSTRING, PCWSTR};

            ensure_com_ready();
            let result = (|| -> windows::core::Result<(String, Option<String>)> {
                unsafe {
                    let shell_link: IShellLinkW =
                        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                    let persist_file: IPersistFile = shell_link.cast()?;
                    let h_path = HSTRING::from(path);
                    persist_file.Load(PCWSTR(h_path.as_ptr()), STGM(0))?;

                    let mut buffer = [0u16; 1024];
                    shell_link.GetPath(&mut buffer, std::ptr::null_mut(), 0)?;
                    let target = String::from_utf16_lossy(&buffer);
                    let target = target.trim_matches(char::from(0)).to_string();

                    let mut args_buffer = [0u16; 4096];
                    shell_link.GetArguments(&mut args_buffer)?;
                    let args = String::from_utf16_lossy(&args_buffer);
                    let args = args.trim_matches(char::from(0)).to_string();
                    Ok((target, if args.is_empty() { None } else { Some(args) }))
                }
            })();
            if let Ok((target, args)) = result
                && !target.is_empty()
                && Path::new(&target).exists()
            {
                return (target, args);
            }
        }
    }
    (path.to_string(), None)
}

pub fn to_abs_path(path: &str) -> Result<String, String> {
    let path = path.trim();
    let p = Path::new(path);
    if path.is_empty() {
        return std::env::current_dir()
            .map(|d| d.to_string_lossy().to_string())
            .map_err(|e| format!("current_dir error: {e}"));
    }
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(p)
    };
    let abs = abs.canonicalize().unwrap_or(abs);
    #[cfg(target_os = "windows")]
    {
        let s = abs.to_string_lossy().to_string();
        Ok(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(abs.to_string_lossy().to_string())
    }
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn system_time_ms(time: std::io::Result<SystemTime>) -> Option<i64> {
    time.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
}

fn strip_common_extension(name: &str) -> String {
    const COMMON: &[&str] = &[
        "exe", "lnk", "js", "ts", "html", "css", "py", "rs", "c", "cpp", "h", "hpp", "go", "sql",
        "yml", "yaml", "toml", "xml", "txt", "md", "json",
    ];
    if let Some(index) = name.rfind('.')
        && index > 0
    {
        let ext = name[index + 1..].to_lowercase();
        if COMMON.contains(&ext.as_str()) {
            return name[..index].to_string();
        }
    }
    name.to_string()
}

fn is_reparse(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        (metadata.file_attributes() & 0x400) != 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// List a directory (or Windows drives for empty/"此电脑"). Directory sizes
/// come from `folder_sizes` later, keeping directory switches fast.
pub fn list_directory(path: &str) -> Result<Vec<FileInfo>, String> {
    let mut results = Vec::new();
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "此电脑" || trimmed == "This PC" {
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::Storage::FileSystem::GetLogicalDrives;
            let drives = unsafe { GetLogicalDrives() };
            if drives == 0 {
                return Err("无法枚举磁盘驱动器".to_string());
            }
            for i in 0..26u32 {
                if (drives >> i) & 1 == 0 {
                    continue;
                }
                let letter = (b'A' + i as u8) as char;
                let drive_path = format!("{letter}:\\");
                results.push(FileInfo {
                    id: format!("drive-{letter}"),
                    name: drive_path.clone(),
                    display_name: format!("本地磁盘 ({letter}:)"),
                    path: drive_path,
                    size: 0,
                    kind: "directory".to_string(),
                    created_at: None,
                    modified_at: None,
                    is_pinned: Some(false),
                    dir_size_calculated: Some(false),
                    is_reparse_point: Some(false),
                    exists: true,
                    ..Default::default()
                });
            }
            return Ok(results);
        }
        #[cfg(not(target_os = "windows"))]
        {
            results.push(FileInfo {
                id: "root".to_string(),
                name: "/".to_string(),
                display_name: "根目录".to_string(),
                path: "/".to_string(),
                kind: "directory".to_string(),
                is_pinned: Some(false),
                dir_size_calculated: Some(false),
                is_reparse_point: Some(false),
                exists: true,
                ..Default::default()
            });
            return Ok(results);
        }
    }

    let abs_path = to_abs_path(trimmed)?;
    let dir = Path::new(&abs_path);
    if !dir.is_dir() {
        return Err(format!("不是目录: {abs_path}"));
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("无法读取目录 {abs_path}: {e}"))?;
    for entry in entries.flatten() {
        let entry_path = entry.path();
        let name = entry_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.starts_with('$') {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let is_dir = metadata.is_dir();
        let kind = if is_dir {
            "directory".to_string()
        } else {
            entry_path
                .extension()
                .map(|e| e.to_string_lossy().to_string())
                .unwrap_or_default()
        };
        results.push(FileInfo {
            id: generate_id(),
            name: name.clone(),
            display_name: name,
            path: entry_path.to_string_lossy().to_string(),
            size: if is_dir { 0 } else { metadata.len() },
            kind,
            created_at: system_time_ms(metadata.created()),
            modified_at: system_time_ms(metadata.modified()),
            is_pinned: Some(false),
            dir_size_calculated: Some(!is_dir),
            is_reparse_point: Some(is_reparse(&metadata)),
            exists: true,
            ..Default::default()
        });
    }
    results.sort_by(|a, b| {
        let a_dir = a.is_dir();
        let b_dir = b.is_dir();
        if a_dir != b_dir {
            return b_dir.cmp(&a_dir);
        }
        a.name.to_lowercase().cmp(&b.name.to_lowercase())
    });
    Ok(results)
}

pub fn get_file_info(path: &str) -> Result<FileInfo, String> {
    #[cfg(target_os = "windows")]
    if let Some(app_id) = apps_folder_app_id(path) {
        ensure_com_ready();
        let item = create_apps_folder_item(app_id)
            .map_err(|e| format!("找不到应用: {app_id} ({e})"))?;
        return Ok(file_info_from_apps_folder_item(&item, app_id));
    }

    let abs_path = to_abs_path(path)?;
    let original = Path::new(&abs_path);
    let original_name = original
        .file_name()
        .ok_or_else(|| "无效的文件名".to_string())?
        .to_string_lossy()
        .to_string();

    let (target_path, shortcut_args) = resolve_shortcut(&abs_path);
    let is_shortcut = target_path != abs_path;
    let target = Path::new(&target_path);
    if !target.exists() {
        return Err(format!("文件不存在: {target_path}"));
    }
    let metadata = fs::metadata(target).map_err(|e| e.to_string())?;
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| original_name.clone());
    let kind = target
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let display_source = if is_shortcut {
        original_name.as_str()
    } else {
        name.as_str()
    };
    let display_name = strip_common_extension(display_source);
    let now = now_unix_ms();
    let modified_at = system_time_ms(metadata.modified()).unwrap_or(now);

    Ok(FileInfo {
        id: String::new(),
        name,
        display_name,
        path: target_path,
        size: metadata.len(),
        kind,
        icon: String::new(),
        content: None,
        args: shortcut_args,
        category: None,
        open_count: None,
        last_opened: None,
        created_at: Some(now),
        modified_at: Some(modified_at),
        notes: None,
        is_pinned: Some(false),
        dir_size_calculated: Some(metadata.is_file()),
        is_reparse_point: Some(is_reparse(&metadata)),
        exists: true,
    })
}

#[cfg(target_os = "windows")]
unsafe fn shell_display_name(
    item: &windows::Win32::UI::Shell::IShellItem,
    sigdn: windows::Win32::UI::Shell::SIGDN,
) -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    unsafe {
        let ptr = item.GetDisplayName(sigdn).ok()?;
        if ptr.is_null() {
            return None;
        }
        let name = ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.0 as *const _));
        name
    }
}

#[cfg(target_os = "windows")]
fn file_info_from_apps_folder_item(
    item: &windows::Win32::UI::Shell::IShellItem,
    app_id: &str,
) -> FileInfo {
    use windows::Win32::UI::Shell::{SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING};

    let display_name = unsafe { shell_display_name(item, SIGDN_NORMALDISPLAY) }
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| app_id.to_string());
    let resolved_id = unsafe { shell_display_name(item, SIGDN_PARENTRELATIVEPARSING) }
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| app_id.to_string());
    let path = apps_folder_path(&resolved_id);
    let now = now_unix_ms();
    FileInfo {
        id: generate_id(),
        name: display_name.clone(),
        display_name,
        path,
        size: 0,
        kind: "exe".to_string(),
        icon: String::new(),
        created_at: Some(now),
        modified_at: Some(now),
        is_pinned: Some(false),
        dir_size_calculated: Some(true),
        is_reparse_point: Some(false),
        exists: true,
        ..Default::default()
    }
}

/// Scan both Start Menu trees (all users + current user) and packaged apps in
/// AppsFolder. Shortcut arguments are preserved, and dedupe includes args so
/// multi-entry launchers (e.g. Android app shortcuts) survive.
pub fn scan_start_menu_programs() -> Result<Vec<FileInfo>, String> {
    let mut results = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    #[cfg(target_os = "windows")]
    {
        let program_data =
            std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string());
        let mut dirs = vec![
            Path::new(&program_data).join(r"Microsoft\Windows\Start Menu\Programs"),
        ];
        if let Ok(appdata) = std::env::var("APPDATA") {
            dirs.push(Path::new(&appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
        for dir in dirs {
            if dir.is_dir() {
                scan_start_menu_dir(&dir, &mut results, &mut seen);
            }
        }
        if let Err(err) = scan_uwp_apps(&mut results, &mut seen) {
            eprintln!("[start-menu] UWP enum failed: {err}");
        }
    }

    #[cfg(not(target_os = "windows"))]
    let _ = (&mut results, &mut seen);

    results.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    Ok(results)
}

fn scan_start_menu_dir(dir: &Path, results: &mut Vec<FileInfo>, seen: &mut HashSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            scan_start_menu_dir(&path, results, seen);
            continue;
        }
        let Some(ext) = path.extension() else {
            continue;
        };
        if !ext.to_string_lossy().eq_ignore_ascii_case("lnk") {
            continue;
        }
        let path_str = path.to_string_lossy().to_string();
        let lower_path = path_str.to_lowercase();
        if is_uninstall_entry(&lower_path) {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let (target_path, args) = resolve_shortcut(&path_str);
        if target_path.is_empty() || target_path == path_str {
            continue;
        }
        let target = Path::new(&target_path);
        if !target.exists() || !target.is_file() {
            continue;
        }
        let key = format!("{}\u{0}{}", target_path.to_lowercase(), args.as_deref().unwrap_or(""));
        if !seen.insert(key) {
            continue;
        }
        let display_name = name
            .rfind('.')
            .map(|idx| name[..idx].to_string())
            .unwrap_or_else(|| name.clone());
        if is_uninstall_entry(&display_name) {
            continue;
        }
        let metadata = fs::metadata(target).ok();
        results.push(FileInfo {
            id: generate_id(),
            name,
            display_name,
            path: target_path,
            size: metadata.as_ref().map(|m| m.len()).unwrap_or(0),
            kind: "exe".to_string(),
            icon: String::new(),
            args,
            category: Some(START_MENU.to_string()),
            open_count: Some(0),
            last_opened: None,
            created_at: None,
            modified_at: metadata.as_ref().and_then(|m| system_time_ms(m.modified())),
            notes: None,
            is_pinned: Some(false),
            dir_size_calculated: Some(true),
            is_reparse_point: Some(false),
            exists: true,
            ..Default::default()
        });
    }
}

#[cfg(target_os = "windows")]
fn is_package_aumid(app_id: &str) -> bool {
    let Some((family, app)) = app_id.split_once('!') else {
        return false;
    };
    if app.is_empty() {
        return false;
    }
    let Some((_, hash)) = family.rsplit_once('_') else {
        return false;
    };
    hash.len() == 13 && hash.chars().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(target_os = "windows")]
fn scan_uwp_apps(results: &mut Vec<FileInfo>, seen: &mut HashSet<String>) -> Result<(), String> {
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem,
        SHCreateItemInKnownFolder, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };
    use windows::core::PCWSTR;

    ensure_com_ready();
    unsafe {
        let apps_folder: IShellItem = SHCreateItemInKnownFolder(&FOLDERID_AppsFolder, 0, PCWSTR::null())
            .map_err(|e| format!("无法打开开始菜单应用列表: {e}"))?;
        let enumerator: IEnumShellItems = apps_folder
            .BindToHandler(None, &BHID_EnumItems)
            .map_err(|e| format!("无法枚举开始菜单应用: {e}"))?;

        loop {
            let mut items: [Option<IShellItem>; 1] = [None];
            let mut fetched = 0u32;
            if enumerator.Next(&mut items, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(item) = items[0].take() else {
                break;
            };
            let Some(app_id) = shell_display_name(&item, SIGDN_PARENTRELATIVEPARSING) else {
                continue;
            };
            if !is_package_aumid(&app_id) {
                continue;
            }
            let display_name = shell_display_name(&item, SIGDN_NORMALDISPLAY).unwrap_or_default();
            if display_name.is_empty()
                || is_uninstall_entry(&display_name)
                || is_uninstall_entry(&app_id)
            {
                continue;
            }
            let path = apps_folder_path(&app_id);
            if !seen.insert(format!("{}\u{0}", path.to_lowercase())) {
                continue;
            }
            let mut info = file_info_from_apps_folder_item(&item, &app_id);
            info.category = Some(START_MENU.to_string());
            info.open_count = Some(0);
            results.push(info);
        }
    }
    Ok(())
}

pub fn check_path_exists(path: &str) -> bool {
    if let Some(app_id) = apps_folder_app_id(path) {
        #[cfg(target_os = "windows")]
        return apps_folder_item_exists(app_id);
        #[cfg(not(target_os = "windows"))]
        return false;
    }
    let abs = to_abs_path(path).unwrap_or_else(|_| path.to_string());
    Path::new(&abs).exists()
}

#[cfg(target_os = "windows")]
fn launch_exe_elevated(file: &str, dir: Option<&str>, args: Option<&str>) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }
    let verb = to_wide("runas");
    let file_w = to_wide(file);
    let dir_w = dir.map(to_wide);
    let params_w = args.filter(|a| !a.trim().is_empty()).map(to_wide);
    let ret = unsafe {
        ShellExecuteW(
            HWND(0),
            PCWSTR(verb.as_ptr()),
            PCWSTR(file_w.as_ptr()),
            params_w.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
            dir_w.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
            SW_SHOWNORMAL,
        )
    };
    let code = ret.0 as isize;
    if code <= 32 {
        return Err(format!("提权启动失败 (ShellExecute code {code})"));
    }
    Ok(())
}

pub fn open_path(path: &str, args: Option<&str>) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("路径为空".to_string());
    }

    #[cfg(target_os = "windows")]
    if let Some(app_id) = apps_folder_app_id(path) {
        Command::new("explorer.exe")
            .arg(apps_folder_path(app_id))
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    let abs = to_abs_path(path)?;
    let p = Path::new(&abs);
    if !p.exists() {
        return Err(format!("路径不存在: {abs}"));
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if p.is_file()
            && p.extension()
                .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("exe"))
        {
            if let Some(parent) = p.parent() {
                let parent_str = parent.to_string_lossy().to_string();
                let args = args.filter(|a| !a.trim().is_empty());
                let mut command = Command::new(&abs);
                command.current_dir(parent);
                if let Some(args) = args {
                    command.raw_arg(args);
                }
                match command.spawn() {
                    Ok(_) => return Ok(()),
                    Err(e) if e.raw_os_error() == Some(740) => {
                        return launch_exe_elevated(&abs, Some(&parent_str), args);
                    }
                    Err(e) => return Err(format!("启动程序失败: {e}")),
                }
            }
        }
        Command::new("explorer.exe")
            .arg(&abs)
            .spawn()
            .map_err(|e| format!("打开失败: {e}"))?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        let _ = args;
        Command::new("open").arg(&abs).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = args;
        Command::new("xdg-open").arg(&abs).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn open_file_location(path: &str) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("路径为空".to_string());
    }
    #[cfg(target_os = "windows")]
    if apps_folder_app_id(path).is_some() {
        Command::new("explorer.exe")
            .arg("shell:AppsFolder")
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    let abs = to_abs_path(path)?;
    if !Path::new(&abs).exists() {
        return Err(format!("路径不存在: {abs}"));
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .args(["/select,", &abs])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").args(["-R", &abs]).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let parent = Path::new(&abs).parent().unwrap_or(Path::new(&abs));
        Command::new("xdg-open").arg(parent).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn open_with_dialog(path: &str) -> Result<(), String> {
    let abs = to_abs_path(path)?;
    if !Path::new(&abs).exists() {
        return Err(format!("路径不存在: {abs}"));
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32.exe")
            .args(["shell32.dll,OpenAs_RunDLL", &abs])
            .spawn()
            .map_err(|e| format!("打开方式失败: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("当前平台暂不支持打开方式对话框".to_string())
    }
}

pub fn open_terminal(path: &str) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("路径为空".to_string());
    }
    let abs = to_abs_path(path)?;
    let (resolved, _) = resolve_shortcut(&abs);
    let p = Path::new(&resolved);
    if !p.exists() {
        return Err(format!("路径不存在: {resolved}"));
    }
    let target_dir = if p.is_dir() {
        p.to_path_buf()
    } else {
        p.parent()
            .ok_or_else(|| format!("无法解析父目录: {resolved}"))?
            .to_path_buf()
    };
    #[cfg(target_os = "windows")]
    {
        let escaped = target_dir.to_string_lossy().replace('\'', "''");
        let ps_command = format!("Set-Location -LiteralPath '{escaped}'");
        Command::new("cmd")
            .args(["/c", "start", "powershell", "-NoExit", "-Command", &ps_command])
            .current_dir(&target_dir)
            .spawn()
            .map_err(|e| format!("无法启动终端窗口: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Terminal", target_dir.to_string_lossy().as_ref()])
            .current_dir(&target_dir)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = target_dir.to_string_lossy().to_string();
        for (cmd, args) in [
            ("x-terminal-emulator", vec!["--working-directory", &dir]),
            ("gnome-terminal", vec!["--working-directory", &dir]),
            ("konsole", vec!["--workdir", &dir]),
        ] {
            if Command::new(cmd)
                .args(args)
                .current_dir(&target_dir)
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }
        Err("未找到可用终端程序".to_string())
    }
}

pub fn delete_to_trash(path: &str) -> Result<(), String> {
    let abs = to_abs_path(path)?;
    trash::delete(&abs).map_err(|e| format!("移到回收站失败: {e}"))
}

pub fn copy_file_or_dir(src: &str, dst_dir: &str) -> Result<(), String> {
    let src_path = Path::new(src);
    let dst_parent = Path::new(dst_dir);
    if !src_path.exists() {
        return Err(format!("源路径不存在: {src}"));
    }
    if src_path.is_dir() {
        let mut options = fs_extra::dir::CopyOptions::new();
        options.overwrite = true;
        options.copy_inside = true;
        fs_extra::dir::copy(src_path, dst_parent, &options)
            .map_err(|e| format!("复制文件夹失败: {e}"))?;
    } else {
        let file_name = src_path
            .file_name()
            .ok_or_else(|| "无效的源文件名".to_string())?;
        let dest = dst_parent.join(file_name);
        if dest == src_path {
            return Err("源文件和目标文件相同".to_string());
        }
        fs::copy(src_path, dest).map_err(|e| format!("复制文件失败: {e}"))?;
    }
    Ok(())
}

pub fn move_file_or_dir(src: &str, dst_dir: &str) -> Result<(), String> {
    let src_path = Path::new(src);
    let dst_parent = Path::new(dst_dir);
    if !src_path.exists() {
        return Err(format!("源路径不存在: {src}"));
    }
    let file_name = src_path
        .file_name()
        .ok_or_else(|| "无效的源名称".to_string())?;
    let dest = dst_parent.join(file_name);
    if dest == src_path {
        return Err("源文件和目标文件相同".to_string());
    }
    if fs::rename(src_path, &dest).is_ok() {
        return Ok(());
    }
    if src_path.is_dir() {
        let mut options = fs_extra::dir::CopyOptions::new();
        options.overwrite = true;
        options.copy_inside = true;
        fs_extra::dir::move_dir(src_path, dst_parent, &options)
            .map_err(|e| format!("移动文件夹失败: {e}"))?;
    } else {
        let mut options = fs_extra::file::CopyOptions::new();
        options.overwrite = true;
        fs_extra::file::move_file(src_path, dest, &options)
            .map_err(|e| format!("移动文件失败: {e}"))?;
    }
    Ok(())
}

pub fn get_dir_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            total = total.saturating_add(get_dir_size(&entry.path()));
        } else {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

pub fn create_file(parent_dir: &str, file_name: &str) -> Result<String, String> {
    validate_new_name(file_name)?;
    let parent = Path::new(parent_dir);
    if !parent.is_dir() {
        return Err(format!("父目录不存在: {parent_dir}"));
    }
    let path = parent.join(file_name);
    if path.exists() {
        return Err(format!("「{file_name}」已存在"));
    }
    fs::File::create(&path).map_err(|e| format!("创建文件失败: {e}"))?;
    Ok(path.to_string_lossy().to_string())
}

pub fn create_folder(parent_dir: &str, folder_name: &str) -> Result<String, String> {
    validate_new_name(folder_name)?;
    let parent = Path::new(parent_dir);
    if !parent.is_dir() {
        return Err(format!("父目录不存在: {parent_dir}"));
    }
    let path = parent.join(folder_name);
    if path.exists() {
        return Err(format!("「{folder_name}」已存在"));
    }
    fs::create_dir(&path).map_err(|e| format!("创建文件夹失败: {e}"))?;
    Ok(path.to_string_lossy().to_string())
}

const INVALID_NAME_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const RESERVED_DEVICE_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn validate_new_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("名称不能为空".to_string());
    }
    if let Some(bad) = name
        .chars()
        .find(|c| INVALID_NAME_CHARS.contains(c) || (*c as u32) < 32)
    {
        return Err(format!("名称不能包含字符「{bad}」"));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("名称不能以点或空格结尾".to_string());
    }
    let stem = name.split('.').next().unwrap_or(name).to_uppercase();
    if RESERVED_DEVICE_NAMES.contains(&stem.as_str()) {
        return Err(format!("「{stem}」是系统保留名称"));
    }
    Ok(())
}

pub fn rename_path(path: &str, new_name: &str) -> Result<String, String> {
    let new_name = new_name.trim();
    validate_new_name(new_name)?;
    let src = Path::new(path);
    if !src.exists() {
        return Err(format!("路径不存在: {path}"));
    }
    let parent = src
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "无法重命名该位置".to_string())?;
    let dest = parent.join(new_name);
    let same_path = src
        .to_string_lossy()
        .eq_ignore_ascii_case(&dest.to_string_lossy());
    if dest.exists() && !same_path {
        return Err(format!("「{new_name}」已存在"));
    }
    fs::rename(src, &dest).map_err(|e| format!("重命名失败: {e}"))?;
    Ok(dest.to_string_lossy().to_string())
}

// ---------------------------------------------------------------------------
// Autostart: logon scheduled task (same task name as the Tauri launcher).
// ---------------------------------------------------------------------------

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const AUTOSTART_TASK: &str = "OopsLauncher";
const LEGACY_RUN_VALUE: &str = "OopsLauncher";
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn output_message(out: &std::process::Output) -> String {
    let raw = if out.stderr.is_empty() {
        &out.stdout
    } else {
        &out.stderr
    };
    String::from_utf8_lossy(raw).trim().to_string()
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn current_user() -> String {
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let user = std::env::var("USERNAME").unwrap_or_default();
    if domain.is_empty() {
        user
    } else {
        format!("{domain}\\{user}")
    }
}

fn task_xml(exe: &str, args: &[String], user: &str) -> String {
    let arguments = if args.is_empty() {
        String::new()
    } else {
        format!("\n      <Arguments>{}</Arguments>", xml_escape(&args.join(" ")))
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>OopsLauncher 登录自启动</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>{arguments}
    </Exec>
  </Actions>
</Task>
"#,
        user = xml_escape(user),
        command = xml_escape(exe),
        arguments = arguments,
    )
}

fn write_task_xml(xml: &str) -> Result<PathBuf, String> {
    let path = std::env::temp_dir().join(format!("oopslauncher-autostart-{}.xml", std::process::id()));
    let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    fs::write(&path, bytes).map_err(|e| format!("写入任务定义失败: {e}"))?;
    Ok(path)
}

fn remove_legacy_run_value() {
    let _ = hidden_command("reg")
        .args(["delete", RUN_KEY, "/v", LEGACY_RUN_VALUE, "/f"])
        .output();
}

pub fn autostart_is_enabled() -> bool {
    hidden_command("schtasks")
        .args(["/Query", "/TN", AUTOSTART_TASK])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

pub fn autostart_enable(args: &[String]) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("获取程序路径失败: {e}"))?
        .to_string_lossy()
        .to_string();
    let xml = task_xml(&exe, args, &current_user());
    let xml_path = write_task_xml(&xml)?;
    let out = hidden_command("schtasks")
        .args(["/Create", "/TN", AUTOSTART_TASK, "/XML"])
        .arg(&xml_path)
        .arg("/F")
        .output()
        .map_err(|e| format!("执行 schtasks 失败: {e}"));
    let _ = fs::remove_file(&xml_path);
    let out = out?;
    if !out.status.success() {
        return Err(format!("注册登录计划任务失败: {}", output_message(&out)));
    }
    remove_legacy_run_value();
    Ok(())
}

pub fn autostart_disable() -> Result<(), String> {
    let out = hidden_command("schtasks")
        .args(["/Delete", "/TN", AUTOSTART_TASK, "/F"])
        .output()
        .map_err(|e| format!("执行 schtasks 失败: {e}"))?;
    if !out.status.success() && autostart_is_enabled() {
        return Err(format!("删除登录计划任务失败: {}", output_message(&out)));
    }
    remove_legacy_run_value();
    Ok(())
}

// ---------------------------------------------------------------------------
// Window-level Win32 helpers (frameless titlebar, hide/show, taskbar, opacity)
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
pub fn hide_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindowAsync};
    if hwnd != 0 {
        unsafe {
            let _ = ShowWindowAsync(HWND(hwnd), SW_HIDE);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn hide_hwnd(_hwnd: isize) {}

#[cfg(target_os = "windows")]
pub fn show_and_focus_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindowAsync,
    };
    if hwnd == 0 {
        return;
    }
    unsafe {
        let _ = ShowWindowAsync(HWND(hwnd), SW_SHOW);
        let _ = ShowWindowAsync(HWND(hwnd), SW_RESTORE);
        let _ = SetForegroundWindow(HWND(hwnd));
    }
}

#[cfg(not(target_os = "windows"))]
pub fn show_and_focus_hwnd(_hwnd: isize) {}

#[cfg(target_os = "windows")]
pub fn is_hwnd_visible(hwnd: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    if hwnd == 0 {
        return false;
    }
    unsafe { IsWindowVisible(HWND(hwnd)).as_bool() }
}

#[cfg(not(target_os = "windows"))]
pub fn is_hwnd_visible(_hwnd: isize) -> bool {
    false
}

#[cfg(target_os = "windows")]
pub fn is_hwnd_minimized(hwnd: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::IsIconic;
    if hwnd == 0 {
        return false;
    }
    unsafe { IsIconic(HWND(hwnd)).as_bool() }
}

#[cfg(not(target_os = "windows"))]
pub fn is_hwnd_minimized(_hwnd: isize) -> bool {
    false
}

/// Visible on screen and not minimized. A minimized window still reports
/// `IsWindowVisible() == true`, so show/hide toggles must check both.
pub fn is_hwnd_shown(hwnd: isize) -> bool {
    is_hwnd_visible(hwnd) && !is_hwnd_minimized(hwnd)
}

#[cfg(target_os = "windows")]
pub fn set_skip_taskbar(hwnd: isize, skip: bool) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, SW_HIDE, SW_SHOW, GetWindowLongPtrW, SetWindowLongPtrW, ShowWindowAsync,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };
    if hwnd == 0 {
        return Err("窗口句柄不可用".to_string());
    }
    unsafe {
        let hwnd = HWND(hwnd);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let skip_bits = WS_EX_TOOLWINDOW.0 as isize;
        let app_bits = WS_EX_APPWINDOW.0 as isize;
        let new_style = if skip {
            (style | skip_bits) & !app_bits
        } else {
            (style & !skip_bits) | app_bits
        };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
        // Toggling WS_EX_TOOLWINDOW only updates the taskbar button after a
        // hide/show cycle; preserve the current visibility.
        let visible = windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool();
        if visible {
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
            let _ = ShowWindowAsync(hwnd, SW_SHOW);
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_skip_taskbar(_hwnd: isize, _skip: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn set_window_opacity(hwnd: isize, opacity: f64) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW,
        WS_EX_LAYERED,
    };
    if hwnd == 0 {
        return;
    }
    unsafe {
        let hwnd = HWND(hwnd);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let layered = WS_EX_LAYERED.0 as isize;
        let alpha = (opacity.clamp(0.1, 1.0) * 255.0).round() as u8;
        if opacity < 0.999 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | layered);
            let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), alpha, LWA_ALPHA);
        } else if (style & layered) != 0 {
            let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style & !layered);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_window_opacity(_hwnd: isize, _opacity: f64) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_folder_prefix_parses_case_insensitively() {
        assert_eq!(
            apps_folder_app_id("shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
            Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")
        );
        assert_eq!(
            apps_folder_app_id("  SHELL:APPSFOLDER\\Foo_1234567890abc!Bar  "),
            Some("Foo_1234567890abc!Bar")
        );
        assert_eq!(apps_folder_app_id("shell:AppsFolder\\"), None);
        assert_eq!(apps_folder_app_id(r"C:\Windows\notepad.exe"), None);
    }

    #[test]
    fn name_validation_rejects_windows_reserved_and_illegal_names() {
        assert!(validate_new_name("normal.txt").is_ok());
        assert!(validate_new_name("普通 文件.txt").is_ok());
        assert!(validate_new_name("").is_err());
        assert!(validate_new_name("a/b").is_err());
        assert!(validate_new_name("a?").is_err());
        assert!(validate_new_name("bad.").is_err());
        assert!(validate_new_name("bad ").is_err());
        assert!(validate_new_name("CON").is_err());
        assert!(validate_new_name("con.txt").is_err());
        assert!(validate_new_name("LPT1.log").is_err());
    }

    #[test]
    fn create_and_rename_real_file() {
        let dir = std::env::temp_dir().join(format!(
            "rustlauncher_platform_test_{}_{}",
            std::process::id(),
            now_unix_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let dir_str = dir.to_string_lossy().to_string();
        let file = create_file(&dir_str, "hello.txt").unwrap();
        assert!(Path::new(&file).is_file());
        assert!(create_file(&dir_str, "hello.txt").is_err());
        let renamed = rename_path(&file, "world.txt").unwrap();
        assert!(Path::new(&renamed).is_file());
        assert!(!Path::new(&file).exists());
        assert!(rename_path(&renamed, "bad/name").is_err());

        let folder = create_folder(&dir_str, "sub").unwrap();
        assert!(Path::new(&folder).is_dir());
        let entries = list_directory(&dir_str).unwrap();
        assert!(entries[0].is_dir(), "directories sort before files");
        assert_eq!(entries.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dir_size_sums_nested_files() {
        let dir = std::env::temp_dir().join(format!(
            "rustlauncher_size_test_{}_{}",
            std::process::id(),
            now_unix_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("nested")).unwrap();
        fs::write(dir.join("a.bin"), vec![0u8; 100]).unwrap();
        fs::write(dir.join("nested").join("b.bin"), vec![0u8; 250]).unwrap();
        assert_eq!(get_dir_size(&dir), 350);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn task_xml_contains_command_and_arguments() {
        let xml = task_xml(
            r"C:\Program Files\OopsLauncher\OopsLauncher.exe",
            &["--minimized".to_string()],
            "PC\\user",
        );
        assert!(xml.contains("<Command>C:\\Program Files\\OopsLauncher\\OopsLauncher.exe</Command>"));
        assert!(xml.contains("<Arguments>--minimized</Arguments>"));
        assert!(xml.contains("<LogonTrigger>"));
        assert!(xml.contains("<LogonType>InteractiveToken</LogonType>"));
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        let empty = task_xml(r"C:\app.exe", &[], "PC\\user");
        assert!(!empty.contains("<Arguments>"));
    }

    #[test]
    fn copy_move_and_directory_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "rustlauncher_copy_test_{}_{}",
            std::process::id(),
            now_unix_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        let src_dir = dir.join("src");
        let dst_dir = dir.join("dst");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();
        let src_file = src_dir.join("x.txt");
        fs::write(&src_file, b"hello").unwrap();
        copy_file_or_dir(
            src_file.to_string_lossy().as_ref(),
            dst_dir.to_string_lossy().as_ref(),
        )
        .unwrap();
        assert!(dst_dir.join("x.txt").is_file());
        move_file_or_dir(
            src_file.to_string_lossy().as_ref(),
            dst_dir.to_string_lossy().as_ref(),
        )
        .unwrap();
        assert!(!src_file.exists());
        assert_eq!(fs::read(dst_dir.join("x.txt")).unwrap(), b"hello");
        let _ = fs::remove_dir_all(&dir);
    }
}
