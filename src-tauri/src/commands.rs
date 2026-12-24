use crate::{
    contract::{Category, Meme, MemeEdit, MemeFilter, Settings, SyncReport},
    scan::{move_image, relative},
    storage::{message, sort_matches, AppState, Library, DEFAULT_CATEGORY},
};
use chrono::Utc;
use std::{fs, path::Path};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

pub fn invalid_name_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !name.ends_with([' ', '.'])
        && !name.contains(invalid_name_char)
        && !reserved_name(name)
}

pub fn reserved_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap()
        .trim_end()
        .to_ascii_uppercase();
    let device = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || device.is_some_and(|suffix| suffix.chars().count() == 1 && "123456789¹²³".contains(suffix))
}

impl Library {
    pub fn categories_changed(&mut self, app: &AppHandle) -> Result<(), String> {
        self.categories[1..].sort();
        app.emit("category:changed", &self.categories)
            .map_err(message)
    }

    pub fn save_meme(&mut self, index: usize, mut meme: Meme) -> Result<Meme, String> {
        meme.meta.updated_at = Utc::now().to_rfc3339();
        let mut memes = self.memes.clone();
        memes[index] = meme.clone();
        self.commit(memes).map_err(message)?;
        Ok(meme)
    }

    pub fn update(&mut self, app: &AppHandle, index: usize, meme: Meme) -> Result<Meme, String> {
        let meme = self.save_meme(index, meme)?;
        app.emit("meme:updated", &meme).map_err(message)?;
        Ok(meme)
    }
}

#[tauri::command]
pub fn list_categories(state: State<AppState>) -> Vec<Category> {
    state.lock().unwrap().category_list()
}

#[tauri::command]
pub fn create_category(
    app: AppHandle,
    state: State<AppState>,
    name: String,
) -> Result<String, String> {
    if !valid_name(&name) {
        return Err("分类名不是有效的 Windows 文件夹名".into());
    }
    let mut library = state.lock().unwrap();
    let dir = library.root.join("memes").join(&name);
    if dir.try_exists().map_err(message)? {
        return Err("分类已存在".into());
    }
    fs::create_dir_all(dir).map_err(message)?;
    library.categories.push(name.clone());
    library.categories_changed(&app)?;
    Ok(name)
}

#[tauri::command]
pub fn rename_category(
    app: AppHandle,
    state: State<AppState>,
    old_name: String,
    new_name: String,
) -> Result<(), String> {
    if old_name == DEFAULT_CATEGORY || new_name == DEFAULT_CATEGORY {
        return Err("不能重命名或覆盖未分类".into());
    }
    if !valid_name(&new_name) {
        return Err("分类名不是有效的 Windows 文件夹名".into());
    }
    let mut library = state.lock().unwrap();
    let source = library.category_dir(&old_name)?;
    let target = library.root.join("memes").join(&new_name);
    fs::rename(source, &target).map_err(message)?;
    let mut memes = library.memes.clone();
    for meme in memes.iter_mut().filter(|meme| meme.category == old_name) {
        let mut meta = meme.meta.clone();
        meta.rel_path = relative(
            &library.root,
            &target.join(Path::new(&meme.file_path).file_name().unwrap()),
        );
        meta.updated_at = Utc::now().to_rfc3339();
        *meme = meta.indexed(&library.root);
    }
    library.commit(memes).map_err(message)?;
    library.categories.retain(|name| name != &old_name);
    library.categories.push(new_name);
    library.categories_changed(&app)
}

#[tauri::command]
pub fn delete_category(app: AppHandle, state: State<AppState>, name: String) -> Result<(), String> {
    if name == DEFAULT_CATEGORY {
        return Err("不能删除未分类".into());
    }
    let mut library = state.lock().unwrap();
    let source = library.category_dir(&name)?;
    let target = library.category_dir(DEFAULT_CATEGORY)?;
    let entries = fs::read_dir(&source)
        .map_err(message)?
        .map(|entry| entry.map(|file| file.path()))
        .collect::<Result<std::collections::HashSet<_>, _>>()
        .map_err(message)?;
    let indexed = library
        .memes
        .iter()
        .filter(|meme| meme.category == name)
        .map(|meme| std::path::PathBuf::from(&meme.file_path))
        .collect();
    if entries != indexed {
        return Err("分类中有未入库的文件或子目录，请刷新并移出其他内容后再删除".into());
    }
    let mut memes = library.memes.clone();
    for meme in memes.iter_mut().filter(|meme| meme.category == name) {
        let path = Path::new(&meme.file_path);
        let moved = move_image(path, &target.join(path.file_name().unwrap())).map_err(message)?;
        let mut meta = meme.meta.clone();
        meta.rel_path = relative(&library.root, &moved);
        meta.updated_at = Utc::now().to_rfc3339();
        *meme = meta.indexed(&library.root);
    }
    fs::remove_dir(source).map_err(message)?;
    library.commit(memes).map_err(message)?;
    library.categories.retain(|category| category != &name);
    library.categories_changed(&app)
}

#[tauri::command]
pub fn list_memes(state: State<AppState>, filter: Option<MemeFilter>) -> Vec<Meme> {
    let category = filter.as_ref().and_then(|f| f.category.as_ref());
    let query = filter
        .as_ref()
        .and_then(|f| f.query.as_deref())
        .unwrap_or_default()
        .to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let library = state.lock().unwrap();
    let matches = library
        .memes
        .iter()
        .filter(|meme| category.is_none_or(|name| &meme.category == name))
        .filter(|meme| meme.search.matches(&terms));
    let sort = filter.as_ref().and_then(|f| f.sort).unwrap_or_default();
    sort_matches(matches, Meme::rank, sort, None)
        .cloned()
        .collect()
}

#[tauri::command]
pub async fn rescan_library(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SyncReport, String> {
    state.lock().unwrap().rescan(&app, None)
}

#[tauri::command]
pub fn update_meme(app: AppHandle, state: State<AppState>, meme: MemeEdit) -> Result<Meme, String> {
    let mut library = state.lock().unwrap();
    let index = library.index(&meme.id)?;
    let current = &library.memes[index];
    let mut meta = current.meta.clone();
    if current.category != meme.category {
        let source = Path::new(&current.file_path);
        let target = library
            .category_dir(&meme.category)?
            .join(source.file_name().unwrap());
        meta.rel_path = relative(
            &library.root,
            &move_image(source, &target).map_err(message)?,
        );
    }
    meta.title = meme.title;
    meta.tags = meme.tags;
    meta.keywords = meme.keywords;
    meta.description = meme.description;
    let updated = meta.indexed(&library.root);
    library.update(&app, index, updated)
}

#[tauri::command]
pub fn delete_meme(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let mut library = state.lock().unwrap();
    let index = library.index(&id)?;
    let mut memes = library.memes.clone();
    fs::remove_file(memes.remove(index).file_path).map_err(message)?;
    library.commit(memes).map_err(message)?;
    app.emit("meme:deleted", serde_json::json!({ "id": id }))
        .map_err(message)
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.lock().unwrap().settings.clone()
}

pub fn set_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    match enabled {
        true => manager.enable(),
        false => manager.disable(),
    }
    .map_err(|error| format!("设置开机自启失败：{error}"))
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let mut library = state.lock().unwrap();
    let saved = Settings {
        data_dir: library.settings.data_dir.clone(),
        float_x: library.settings.float_x,
        float_y: library.settings.float_y,
        ..settings
    };
    let autostart_changed = saved.autostart != library.settings.autostart;
    let visible = saved.float_visible;
    let visibility_changed = visible != library.settings.float_visible;
    if autostart_changed {
        set_autostart(&app, saved.autostart)?;
    }
    let result = match saved.quick_hotkey != library.settings.quick_hotkey
        || saved.clipboard_hotkey != library.settings.clipboard_hotkey
    {
        true => library.apply_shortcuts(&app, saved, true),
        false => library.save_settings(saved).map_err(message),
    };
    if let Err(error) = result {
        if autostart_changed {
            set_autostart(&app, library.settings.autostart)?;
        }
        return Err(error);
    }
    let settings = library.settings.clone();
    drop(library);
    app.emit("settings:changed", &settings).map_err(message)?;
    if visibility_changed {
        let float = app.get_webview_window("float").unwrap();
        match visible {
            true => {
                float.show().map_err(message)?;
                crate::drag_drop::attach_drop_target(float)?;
            }
            false => float.hide().map_err(message)?,
        }
        app.emit_to(
            "float",
            "float:toggle",
            serde_json::json!({ "visible": visible }),
        )
        .map_err(message)?;
    }
    Ok(settings)
}

#[tauri::command]
pub fn save_float_position(
    app: AppHandle,
    state: State<AppState>,
    x: i32,
    y: i32,
) -> Result<(), String> {
    let mut library = state.lock().unwrap();
    let settings = Settings {
        float_x: Some(x),
        float_y: Some(y),
        ..library.settings.clone()
    };
    library.save_settings(settings).map_err(message)?;
    app.emit("settings:changed", &library.settings)
        .map_err(message)
}

#[tauri::command]
pub fn open_data_dir(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let dir = state.lock().unwrap().settings.data_dir.clone();
    app.opener().open_path(dir, None::<&str>).map_err(message)
}
