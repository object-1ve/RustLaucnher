//! Persistence compatible with the original OopsLauncher (Tauri) data
//! directory: `%APPDATA%\com.oopslauncher.app`.
//!
//! * `oopslauncher.db` — files, categories, favorites, folder sizes (SQLite/WAL)
//! * `settings.json` — general / appearance / shortcuts
//! * `launcher_state.json` — last category, sort, classify, explorer path

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

use crate::model::{
    ALL_FILES, Category, Favorite, FileInfo, LauncherState, Settings, generate_id,
    is_uninstall_entry, normalize_path_key,
};

const APP_IDENTIFIER: &str = "com.oopslauncher.app";
const DB_FILE: &str = "oopslauncher.db";
const SETTINGS_FILE: &str = "settings.json";
const STATE_FILE: &str = "launcher_state.json";

#[derive(Debug, Clone)]
pub struct Storage {
    data_dir: PathBuf,
}

impl Storage {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    /// Resolve the data directory. `OOPSLAUNCHER_DATA_DIR` overrides it for
    /// isolated runs; otherwise reuse the Tauri launcher's directory so existing
    /// users keep their files, categories, favorites and settings.
    pub fn discover() -> Self {
        if let Ok(dir) = std::env::var("OOPSLAUNCHER_DATA_DIR") {
            let dir = dir.trim();
            if !dir.is_empty() {
                return Self::new(PathBuf::from(dir));
            }
        }
        #[cfg(windows)]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                let appdata = appdata.trim();
                if !appdata.is_empty() {
                    return Self::new(Path::new(appdata).join(APP_IDENTIFIER));
                }
            }
        }
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let xdg = xdg.trim();
            if !xdg.is_empty() {
                return Self::new(Path::new(xdg).join(APP_IDENTIFIER));
            }
        }
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            let home = home.trim();
            if !home.is_empty() {
                return Self::new(Path::new(home).join(".config").join(APP_IDENTIFIER));
            }
        }
        Self::new(Path::new(".").join(APP_IDENTIFIER))
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join(DB_FILE)
    }

    fn connect(&self) -> Result<Connection, String> {
        fs::create_dir_all(&self.data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
        let conn = Connection::open(self.db_path()).map_err(|e| format!("打开数据库失败: {e}"))?;
        conn.busy_timeout(Duration::from_secs(3))
            .map_err(|e| e.to_string())?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )
        .map_err(|e| format!("初始化数据库失败: {e}"))?;
        Ok(conn)
    }

    /// Create tables / run column and unique-index migrations. Idempotent.
    pub fn init(&self) -> Result<(), String> {
        let conn = self.connect()?;
        init_schema(&conn)?;
        Ok(())
    }

    pub fn load_files(&self) -> Result<Vec<FileInfo>, String> {
        let conn = self.connect()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, COALESCE(display_name, ''), path, COALESCE(size, 0),
                        COALESCE(type, ''), COALESCE(icon, ''), content, args, category,
                        open_count, last_opened, created_at, modified_at, notes, is_pinned
                 FROM files ORDER BY open_count DESC, rowid ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let kind: String = row.get(5)?;
                let dir_size_calculated = !kind.eq_ignore_ascii_case("directory");
                Ok(FileInfo {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    display_name: row.get(2)?,
                    path: row.get(3)?,
                    size: row.get::<_, i64>(4).unwrap_or(0).max(0) as u64,
                    kind,
                    icon: row.get(6)?,
                    content: row.get(7)?,
                    args: row
                        .get::<_, Option<String>>(8)?
                        .filter(|args| !args.is_empty()),
                    category: row
                        .get::<_, Option<String>>(9)?
                        .filter(|cat| !cat.is_empty()),
                    open_count: Some(row.get::<_, i64>(10).unwrap_or(0).max(0) as u64),
                    last_opened: row.get(11)?,
                    created_at: row.get(12)?,
                    modified_at: row.get(13)?,
                    notes: row.get(14)?,
                    is_pinned: Some(row.get::<_, i64>(15).unwrap_or(0) != 0),
                    dir_size_calculated: Some(dir_size_calculated),
                    is_reparse_point: Some(false),
                    exists: true,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut files = Vec::new();
        for row in rows {
            let mut file = row.map_err(|e| e.to_string())?;
            if file.display_name.is_empty() {
                file.display_name = file.name.clone();
            }
            if file.created_at.is_none() {
                file.created_at = Some(file.modified_at.unwrap_or_else(now_ms));
            }
            if file.modified_at.is_none() {
                file.modified_at = file.created_at;
            }
            files.push(file);
        }
        Ok(files)
    }

    /// Persist the complete launcher item list inside one transaction, matching
    /// the original launcher's save semantics.
    pub fn save_files(&self, files: &[FileInfo]) -> Result<(), String> {
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM files", [])
            .map_err(|e| e.to_string())?;
        let now = now_ms();
        let mut stmt = tx
            .prepare(
                "INSERT OR REPLACE INTO files (
                    id, name, display_name, path, size, type, icon, content, args,
                    category, open_count, last_opened, created_at, modified_at, notes, is_pinned
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .map_err(|e| e.to_string())?;

        let mut seen = std::collections::HashSet::new();
        for file in files {
            let path = file.path.trim();
            if path.is_empty() {
                continue;
            }
            let category = if file.category_id().trim().is_empty() {
                "main"
            } else {
                file.category_id()
            };
            let args = file.args.as_deref().unwrap_or("");
            if category == crate::model::START_MENU {
                let lower_name = file.title().to_lowercase();
                let lower_path = path.to_lowercase();
                if is_uninstall_entry(&lower_name)
                    || is_uninstall_entry(&lower_path)
                    || is_uninstall_entry(&file.name.to_lowercase())
                {
                    continue;
                }
            }
            let dedupe_key = format!(
                "{category}\u{0}{}\u{0}{args}",
                normalize_path_key(path)
            );
            if !seen.insert(dedupe_key) {
                continue;
            }
            let id = if file.id.trim().is_empty() {
                generate_id()
            } else {
                file.id.clone()
            };
            let display_name = if file.display_name.trim().is_empty() {
                if file.name.trim().is_empty() {
                    Path::new(path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.to_string())
                } else {
                    file.name.clone()
                }
            } else {
                file.display_name.clone()
            };
            let created_at = file.created_at.unwrap_or(now);
            let modified_at = file.modified_at.unwrap_or(created_at);
            stmt.execute(params![
                id,
                file.name,
                display_name,
                path,
                file.size as i64,
                file.kind,
                file.icon,
                file.content,
                args,
                category,
                file.open_count() as i64,
                file.last_opened,
                created_at,
                modified_at,
                file.notes,
                i64::from(file.is_pinned()),
            ])
            .map_err(|e| format!("保存启动项失败: {e}"))?;
        }
        drop(stmt);
        tx.commit().map_err(|e| e.to_string())?;
        conn.execute("PRAGMA wal_checkpoint(TRUNCATE)", [])
            .ok();
        conn.execute(
            "UPDATE favorites SET open_count = COALESCE((
                SELECT open_count FROM files WHERE files.path = favorites.path LIMIT 1
             ), open_count)",
            [],
        )
        .ok();
        Ok(())
    }

    pub fn load_categories(&self) -> Result<Vec<Category>, String> {
        let conn = self.connect()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, COALESCE(sort_order, 0), parent_id, icon
                 FROM categories ORDER BY sort_order ASC, rowid ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Category {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    sort_order: row.get(2)?,
                    parent_id: row.get(3)?,
                    icon: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut categories = Vec::new();
        for row in rows {
            categories.push(row.map_err(|e| e.to_string())?);
        }
        Ok(categories)
    }

    pub fn save_categories(&self, categories: &[Category]) -> Result<(), String> {
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM categories", [])
            .map_err(|e| e.to_string())?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO categories (id, name, sort_order, parent_id, icon)
                     VALUES (?, ?, ?, ?, ?)",
                )
                .map_err(|e| e.to_string())?;
            for (index, category) in categories.iter().enumerate() {
                stmt.execute(params![
                    category.id,
                    category.name,
                    index as i32,
                    category.parent_id,
                    category.icon,
                ])
                .map_err(|e| format!("保存分类失败: {e}"))?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn rename_category(&self, id: &str, new_name: &str) -> Result<(), String> {
        let conn = self.connect()?;
        conn.execute(
            "UPDATE categories SET name = ?1 WHERE id = ?2",
            params![new_name, id],
        )
        .map_err(|e| format!("重命名分类失败: {e}"))?;
        Ok(())
    }

    pub fn delete_category(&self, id: &str) -> Result<(), String> {
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM categories WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM files WHERE category = ?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_state(&self) -> LauncherState {
        let path = self.data_dir.join(STATE_FILE);
        if let Ok(content) = fs::read_to_string(&path)
            && let Ok(state) = serde_json::from_str::<LauncherState>(&content)
        {
            return state.sanitized();
        }
        // Migration fallback: the Tauri launcher used to store state in SQLite.
        if let Ok(conn) = self.connect()
            && let Ok(content) = conn.query_row(
                "SELECT value FROM settings WHERE key = 'launcher_state' LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            && let Ok(state) = serde_json::from_str::<LauncherState>(&content)
        {
            return state.sanitized();
        }
        LauncherState::default().sanitized()
    }

    pub fn save_state(&self, state: &LauncherState) -> Result<(), String> {
        fs::create_dir_all(&self.data_dir).map_err(|e| e.to_string())?;
        let content =
            serde_json::to_string_pretty(&state.clone().sanitized()).map_err(|e| e.to_string())?;
        fs::write(self.data_dir.join(STATE_FILE), content).map_err(|e| e.to_string())
    }

    pub fn load_settings(&self) -> Settings {
        let path = self.data_dir.join(SETTINGS_FILE);
        fs::read_to_string(path)
            .ok()
            .and_then(|content| serde_json::from_str::<Settings>(&content).ok())
            .unwrap_or_default()
            .sanitize()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), String> {
        fs::create_dir_all(&self.data_dir).map_err(|e| e.to_string())?;
        let content =
            serde_json::to_string_pretty(&settings.clone().sanitize()).map_err(|e| e.to_string())?;
        fs::write(self.data_dir.join(SETTINGS_FILE), content).map_err(|e| e.to_string())
    }

    pub fn load_favorites(&self) -> Result<Vec<Favorite>, String> {
        let conn = self.connect()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, path, sort_order, open_count
                 FROM favorites ORDER BY sort_order ASC, rowid ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Favorite {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    path: row.get(2)?,
                    sort_order: row.get(3)?,
                    open_count: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut favorites = Vec::new();
        for row in rows {
            favorites.push(row.map_err(|e| e.to_string())?);
        }
        Ok(favorites)
    }

    pub fn add_favorite(&self, path: &str, name: &str) -> Result<(), String> {
        let conn = self.connect()?;
        let fallback_name = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());
        let name = if name.trim().is_empty() {
            fallback_name
        } else {
            name.trim().to_string()
        };
        let max_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) FROM favorites",
                [],
                |row| row.get(0),
            )
            .unwrap_or(-1);
        conn.execute(
            "INSERT OR IGNORE INTO favorites (name, path, sort_order, open_count)
             VALUES (?1, ?2, ?3, 0)",
            params![name, path, max_order + 1],
        )
        .map_err(|e| format!("添加收藏失败: {e}"))?;
        Ok(())
    }

    pub fn remove_favorite(&self, path: &str) -> Result<(), String> {
        let conn = self.connect()?;
        conn.execute("DELETE FROM favorites WHERE path = ?1", params![path])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_folder_sizes(&self) -> HashMap<String, u64> {
        let mut sizes = HashMap::new();
        let Ok(conn) = self.connect() else {
            return sizes;
        };
        let Ok(mut stmt) = conn.prepare("SELECT path, size FROM folder_sizes") else {
            return sizes;
        };
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1).unwrap_or(0).max(0) as u64))
        }) {
            for row in rows.flatten() {
                sizes.insert(row.0, row.1);
            }
        }
        sizes
    }

    pub fn save_folder_size(&self, path: &str, size: u64) -> Result<(), String> {
        let conn = self.connect()?;
        conn.execute(
            "INSERT OR REPLACE INTO folder_sizes (path, size, last_updated)
             VALUES (?1, ?2, ?3)",
            params![path, size as i64, now_ms()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

fn unique_index_columns(conn: &Connection) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut out = Vec::new();
    let mut stmt = conn
        .prepare("PRAGMA index_list(files)")
        .map_err(|e| e.to_string())?;
    let indexes: Vec<(String, bool)> = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(1)?, row.get::<_, i64>(2)? != 0))
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    for (name, unique) in indexes {
        if !unique {
            continue;
        }
        let Ok(mut info) = conn.prepare(&format!("PRAGMA index_info(\"{}\")", name.replace('"', "\"\"")))
        else {
            continue;
        };
        let cols: Vec<String> = info
            .query_map([], |row| row.get::<_, String>(2))
            .ok()
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default();
        out.push((name, cols));
    }
    Ok(out)
}

fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS folder_sizes (
            path TEXT PRIMARY KEY,
            size INTEGER NOT NULL,
            last_updated INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS files (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            display_name TEXT NOT NULL DEFAULT '',
            path TEXT NOT NULL,
            size INTEGER DEFAULT 0,
            type TEXT DEFAULT '',
            icon TEXT DEFAULT '',
            content TEXT,
            args TEXT NOT NULL DEFAULT '',
            category TEXT NOT NULL DEFAULT 'main',
            open_count INTEGER DEFAULT 0,
            last_opened INTEGER,
            created_at INTEGER,
            modified_at INTEGER,
            notes TEXT,
            is_pinned INTEGER DEFAULT 0,
            UNIQUE(category, path, args)
        );
        CREATE TABLE IF NOT EXISTS categories (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            sort_order INTEGER NOT NULL DEFAULT 0,
            parent_id TEXT,
            icon TEXT
        );
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS favorites (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            path TEXT NOT NULL UNIQUE,
            sort_order INTEGER NOT NULL DEFAULT 0,
            open_count INTEGER NOT NULL DEFAULT 0,
            last_opened INTEGER
        );
        ",
    )
    .map_err(|e| format!("创建数据表失败: {e}"))?;

    // Add columns missing from pre-0.4 databases.
    let file_columns = table_columns(conn, "files")?;
    for (col, def) in [
        ("display_name", "TEXT NOT NULL DEFAULT ''"),
        ("size", "INTEGER DEFAULT 0"),
        ("type", "TEXT DEFAULT ''"),
        ("icon", "TEXT DEFAULT ''"),
        ("content", "TEXT"),
        ("args", "TEXT NOT NULL DEFAULT ''"),
        ("category", "TEXT NOT NULL DEFAULT 'main'"),
        ("open_count", "INTEGER DEFAULT 0"),
        ("last_opened", "INTEGER"),
        ("created_at", "INTEGER"),
        ("modified_at", "INTEGER"),
        ("notes", "TEXT"),
        ("is_pinned", "INTEGER DEFAULT 0"),
    ] {
        if !file_columns.iter().any(|c| c == col) {
            conn.execute(&format!("ALTER TABLE files ADD COLUMN {col} {def}"), [])
                .map_err(|e| format!("升级 files 表失败 ({col}): {e}"))?;
        }
    }
    conn.execute(
        "UPDATE files SET display_name = name WHERE display_name IS NULL OR display_name = ''",
        [],
    )
    .ok();

    // Old unique constraints did not include `args`, so two shortcuts pointing
    // to the same exe with different arguments collided. Rebuild when needed.
    let indexes = unique_index_columns(conn)?;
    let needs_rebuild = indexes.iter().any(|(_, cols)| {
        cols == &vec!["path".to_string()]
            || cols == &vec!["category".to_string(), "path".to_string()]
    });
    if needs_rebuild {
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        tx.execute("ALTER TABLE files RENAME TO files_old", [])
            .map_err(|e| e.to_string())?;
        tx.execute_batch(
            "CREATE TABLE files (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                display_name TEXT NOT NULL DEFAULT '',
                path TEXT NOT NULL,
                size INTEGER DEFAULT 0,
                type TEXT DEFAULT '',
                icon TEXT DEFAULT '',
                content TEXT,
                args TEXT NOT NULL DEFAULT '',
                category TEXT NOT NULL DEFAULT 'main',
                open_count INTEGER DEFAULT 0,
                last_opened INTEGER,
                created_at INTEGER,
                modified_at INTEGER,
                notes TEXT,
                is_pinned INTEGER DEFAULT 0,
                UNIQUE(category, path, args)
            );
            INSERT OR IGNORE INTO files (
                id, name, display_name, path, size, type, icon, content, args, category,
                open_count, last_opened, created_at, modified_at, notes, is_pinned
            )
            SELECT
                id,
                name,
                COALESCE(NULLIF(display_name, ''), name),
                path,
                COALESCE(size, 0),
                COALESCE(type, ''),
                COALESCE(icon, ''),
                content,
                COALESCE(args, ''),
                COALESCE(category, 'main'),
                COALESCE(open_count, 0),
                last_opened,
                created_at,
                modified_at,
                notes,
                COALESCE(is_pinned, 0)
            FROM files_old;
            DROP TABLE files_old;",
        )
        .map_err(|e| format!("重建 files 表失败: {e}"))?;
        tx.commit().map_err(|e| e.to_string())?;
    }

    let cat_columns = table_columns(conn, "categories")?;
    for (col, def) in [
        ("name", "TEXT NOT NULL DEFAULT ''"),
        ("sort_order", "INTEGER NOT NULL DEFAULT 0"),
        ("parent_id", "TEXT"),
        ("icon", "TEXT"),
    ] {
        if !cat_columns.iter().any(|c| c == col) {
            conn.execute(
                &format!("ALTER TABLE categories ADD COLUMN {col} {def}"),
                [],
            )
            .map_err(|e| format!("升级 categories 表失败 ({col}): {e}"))?;
        }
    }

    let fav_columns = table_columns(conn, "favorites")?;
    for (col, def) in [
        ("sort_order", "INTEGER NOT NULL DEFAULT 0"),
        ("open_count", "INTEGER NOT NULL DEFAULT 0"),
        ("last_opened", "INTEGER"),
    ] {
        if !fav_columns.iter().any(|c| c == col) {
            conn.execute(
                &format!("ALTER TABLE favorites ADD COLUMN {col} {def}"),
                [],
            )
            .map_err(|e| format!("升级 favorites 表失败 ({col}): {e}"))?;
        }
    }

    // Keep the original default category id `main` so old data and the Tauri
    // build can read the same database.
    let category_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM categories", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if category_count == 0 {
        conn.execute(
            "INSERT INTO categories (id, name, sort_order, parent_id, icon)
             VALUES ('main', '常用', 0, NULL, NULL)",
            [],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// Keep the default category when a persisted category list is empty.
pub fn ensure_default_category(categories: &mut Vec<Category>) {
    if categories.is_empty() {
        categories.push(Category {
            id: "main".to_string(),
            name: "常用".to_string(),
            parent_id: None,
            icon: None,
            sort_order: 0,
        });
    }
}

/// Resolve the category a newly added item should go into: custom categories
/// only; aggregate/special views fall back to the first custom category.
pub fn default_target_category(current: &str, categories: &[Category]) -> Option<String> {
    if !matches!(current, ALL_FILES | crate::model::FILE_EXPLORER | crate::model::START_MENU)
        && categories.iter().any(|c| c.id == current)
    {
        return Some(current.to_string());
    }
    categories.first().map(|c| c.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::START_MENU;

    fn temp_storage(tag: &str) -> Storage {
        let dir = std::env::temp_dir().join(format!(
            "rustlauncher_storage_{tag}_{}_{}",
            std::process::id(),
            now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        let storage = Storage::new(dir);
        storage.init().unwrap();
        storage
    }

    fn sample_file(id: &str, path: &str, category: &str) -> FileInfo {
        FileInfo {
            id: id.into(),
            name: "app.exe".into(),
            display_name: "App".into(),
            path: path.into(),
            size: 42,
            kind: "exe".into(),
            category: Some(category.into()),
            open_count: Some(2),
            is_pinned: Some(true),
            created_at: Some(100),
            modified_at: Some(200),
            notes: Some("note".into()),
            args: Some("--flag".into()),
            exists: true,
            ..Default::default()
        }
    }

    #[test]
    fn fresh_database_has_default_category() {
        let storage = temp_storage("default_cat");
        let cats = storage.load_categories().unwrap();
        assert_eq!(cats.len(), 1);
        assert_eq!(cats[0].id, "main");
        let _ = fs::remove_dir_all(storage.data_dir());
    }

    #[test]
    fn roundtrip_files_preserves_metadata_and_args_uniqueness() {
        let storage = temp_storage("roundtrip");
        let files = vec![
            sample_file("a", r"C:\Apps\Androws.exe", "main"),
            FileInfo {
                args: Some("--launch-pkg-name kuaishou".into()),
                ..sample_file("b", r"C:\Apps\Androws.exe", "main")
            },
            sample_file("c", r"C:\Apps\Androws.exe", "start_menu"),
        ];
        storage.save_files(&files).unwrap();
        let loaded = storage.load_files().unwrap();
        assert_eq!(loaded.len(), 3, "same exe with different args must coexist");
        let a = loaded.iter().find(|f| f.id == "a").unwrap();
        assert_eq!(a.display_name, "App");
        assert_eq!(a.open_count(), 2);
        assert!(a.is_pinned());
        assert_eq!(a.args.as_deref(), Some("--flag"));
        assert_eq!(a.notes.as_deref(), Some("note"));
        let _ = fs::remove_dir_all(storage.data_dir());
    }

    #[test]
    fn save_filters_uninstall_entries_in_start_menu() {
        let storage = temp_storage("uninstall");
        let files = vec![
            FileInfo {
                name: "Uninstall Foo.lnk".into(),
                display_name: "Uninstall Foo".into(),
                ..sample_file("u", r"C:\Apps\foo.exe", START_MENU)
            },
            sample_file("ok", r"C:\Apps\foo.exe", START_MENU),
        ];
        storage.save_files(&files).unwrap();
        let loaded = storage.load_files().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "ok");
        let _ = fs::remove_dir_all(storage.data_dir());
    }

    #[test]
    fn migrate_legacy_unique_path_constraint() {
        let dir = std::env::temp_dir().join(format!(
            "rustlauncher_storage_migrate_{}_{}",
            std::process::id(),
            now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        {
            let conn = Connection::open(dir.join(DB_FILE)).unwrap();
            conn.execute_batch(
                "CREATE TABLE files (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    display_name TEXT NOT NULL DEFAULT '',
                    path TEXT NOT NULL,
                    size INTEGER,
                    type TEXT,
                    icon TEXT,
                    content TEXT,
                    args TEXT NOT NULL DEFAULT '',
                    category TEXT NOT NULL DEFAULT 'main',
                    open_count INTEGER DEFAULT 0,
                    last_opened INTEGER,
                    created_at INTEGER,
                    modified_at INTEGER,
                    notes TEXT,
                    is_pinned INTEGER DEFAULT 0,
                    UNIQUE(category, path)
                );
                INSERT INTO files (id, name, display_name, path, category, args)
                VALUES ('old', '旧快捷方式', '旧快捷方式', 'C:\\Androws.exe', 'start_menu', '--old');
                CREATE TABLE categories (id TEXT, name TEXT NOT NULL, sort_order INTEGER DEFAULT 0, PRIMARY KEY(id), UNIQUE(name));",
            )
            .unwrap();
        }
        let storage = Storage::new(&dir);
        storage.init().unwrap();
        let mut files = storage.load_files().unwrap();
        assert_eq!(files.len(), 1);
        files.push(FileInfo {
            id: "new".into(),
            name: "new.lnk".into(),
            display_name: "新快捷方式".into(),
            path: r"C:\Androws.exe".into(),
            kind: "exe".into(),
            category: Some(START_MENU.into()),
            args: Some("--new".into()),
            ..Default::default()
        });
        storage.save_files(&files).unwrap();
        assert_eq!(storage.load_files().unwrap().len(), 2);
        // Old categories table gets the missing columns added.
        let cats = storage.load_categories().unwrap();
        assert!(!cats.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_and_settings_roundtrip() {
        let storage = temp_storage("config");
        let state = LauncherState {
            current_category: "work".into(),
            sort_method: "name".into(),
            sort_order: "asc".into(),
            classify_method: "type".into(),
            explorer_path: Some(r"C:\Windows".into()),
        };
        storage.save_state(&state).unwrap();
        assert_eq!(storage.load_state(), state);

        let mut settings = Settings::default();
        settings.general.recent_count = 25;
        settings.appearance.theme = "dark".into();
        settings.shortcuts.copy_time = "Alt+Shift+T".into();
        storage.save_settings(&settings).unwrap();
        let loaded = storage.load_settings();
        assert_eq!(loaded.general.recent_count, 25);
        assert_eq!(loaded.appearance.theme, "dark");
        assert_eq!(loaded.shortcuts.copy_time, "Alt+Shift+T");
        let _ = fs::remove_dir_all(storage.data_dir());
    }

    #[test]
    fn categories_crud_and_cascade_delete() {
        let storage = temp_storage("categories");
        let cats = vec![
            Category {
                id: "main".into(),
                name: "常用".into(),
                parent_id: None,
                icon: None,
                sort_order: 0,
            },
            Category {
                id: "work".into(),
                name: "工作".into(),
                parent_id: None,
                icon: None,
                sort_order: 1,
            },
        ];
        storage.save_categories(&cats).unwrap();
        storage.rename_category("work", "办公").unwrap();
        assert_eq!(storage.load_categories().unwrap()[1].name, "办公");
        storage
            .save_files(&[sample_file("x", r"C:\x.exe", "work")])
            .unwrap();
        storage.delete_category("work").unwrap();
        assert_eq!(storage.load_categories().unwrap().len(), 1);
        assert!(storage.load_files().unwrap().is_empty());
        let _ = fs::remove_dir_all(storage.data_dir());
    }

    #[test]
    fn favorites_roundtrip() {
        let storage = temp_storage("favorites");
        storage.add_favorite(r"C:\Windows", "Windows").unwrap();
        storage.add_favorite(r"C:\Windows", "Windows").unwrap();
        let favs = storage.load_favorites().unwrap();
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].name, "Windows");
        storage.remove_favorite(r"C:\Windows").unwrap();
        assert!(storage.load_favorites().unwrap().is_empty());
        let _ = fs::remove_dir_all(storage.data_dir());
    }

    #[test]
    fn default_target_category_avoids_special_views() {
        let cats = vec![Category {
            id: "main".into(),
            name: "常用".into(),
            parent_id: None,
            icon: None,
            sort_order: 0,
        }];
        assert_eq!(
            default_target_category(ALL_FILES, &cats).as_deref(),
            Some("main")
        );
        assert_eq!(
            default_target_category(r"C:\", &cats).as_deref(),
            Some("main")
        );
        assert_eq!(
            default_target_category("custom", &cats).as_deref(),
            Some("main")
        );
    }
}
