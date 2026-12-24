use crate::{
    commands::valid_name,
    contract::{AiMode, ImportFailure, ImportReport, ImportedMeme, Meme, MemeMeta},
    scan::{fingerprint, image_format, move_image, relative},
    storage::{message, AppState, Library, DEFAULT_CATEGORY},
};
use image::ImageFormat;
use percent_encoding::percent_decode_str;
use std::{fs, path::Path};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

pub struct Incoming {
    pub name: String,
    pub bytes: Vec<u8>,
}

impl Incoming {
    pub fn file(path: &Path) -> Result<Self, String> {
        if !path.is_absolute() || !path.is_file() {
            return Err("请提供已存在的图片文件绝对路径".into());
        }
        let format = image_format(path).ok_or("仅支持 JPG、JPEG、PNG、GIF 和 WebP")?;
        let bytes = fs::read(path).map_err(message)?;
        image::load_from_memory_with_format(&bytes, format)
            .map_err(|e| format!("图片格式无效：{e}"))?;
        Ok(Self {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            bytes,
        })
    }

    fn stage(
        self,
        library: &Library,
        dir: &Path,
        memes: &mut Vec<Meme>,
    ) -> Result<ImportedMeme, String> {
        let hash = fingerprint(&self.bytes);
        if let Some(existing) = memes.iter().find(|meme| meme.meta.sha256 == hash) {
            return Ok(ImportedMeme {
                meme: existing.clone(),
                deduplicated: true,
            });
        }
        let tmp = dir.join(format!("{}.tmp", Uuid::new_v4()));
        fs::write(&tmp, self.bytes).map_err(message)?;
        let file = move_image(&tmp, &dir.join(self.name)).map_err(message)?;
        let meme = MemeMeta::new(relative(&library.root, &file), hash).indexed(&library.root);
        memes.push(meme.clone());
        Ok(ImportedMeme {
            meme,
            deduplicated: false,
        })
    }

    pub fn import(
        self,
        app: &AppHandle,
        state: &AppState,
        category: Option<String>,
    ) -> Result<ImportedMeme, String> {
        let mut library = state.lock().unwrap();
        let dir = library.category_dir(category.as_deref().unwrap_or(DEFAULT_CATEGORY))?;
        let mut memes = library.memes.clone();
        let result = self.stage(&library, &dir, &mut memes)?;
        library.finish_import(app, memes)?;
        Ok(result)
    }
}

impl Library {
    fn finish_import(&mut self, app: &AppHandle, memes: Vec<Meme>) -> Result<(), String> {
        let previous = self.memes.len();
        if previous == memes.len() {
            return Ok(());
        }
        self.commit(memes).map_err(message)?;
        for meme in &self.memes[previous..] {
            app.emit("meme:imported", meme).map_err(message)?;
        }
        if !matches!(self.settings.ai_mode, AiMode::Auto) {
            return Ok(());
        }
        let connection = match self.settings.ai_connection() {
            Ok(connection) => connection,
            Err(_) => return Ok(()),
        };
        let app = app.clone();
        let ids: Vec<_> = self.memes[previous..]
            .iter()
            .map(|meme| meme.meta.id.clone())
            .collect();
        tauri::async_runtime::spawn(async move {
            for id in ids {
                if let Err(error) = crate::ai::classify(&app, &id, &connection).await {
                    eprintln!("自动分类失败：{error}");
                }
            }
        });
        Ok(())
    }
}

#[tauri::command]
pub async fn import_meme_files(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    category: Option<String>,
) -> Result<ImportReport, String> {
    let mut library = state.lock().unwrap();
    let dir = library.category_dir(category.as_deref().unwrap_or(DEFAULT_CATEGORY))?;
    let mut memes = library.memes.clone();
    let mut report = ImportReport::default();
    for path in paths {
        match Incoming::file(Path::new(&path))
            .and_then(|image| image.stage(&library, &dir, &mut memes))
        {
            Ok(imported) => report.imported.push(imported),
            Err(error) => report.failed.push(ImportFailure { path, error }),
        }
    }
    library.finish_import(&app, memes)?;
    Ok(report)
}

#[tauri::command]
pub async fn import_meme_url(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    category: Option<String>,
) -> Result<ImportedMeme, String> {
    let url = reqwest::Url::parse(url.trim()).map_err(|_| "请提供有效的 HTTP 或 HTTPS 图片链接")?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("仅支持 HTTP 或 HTTPS 图片链接".into());
    }
    let response = reqwest::get(url)
        .await
        .map_err(message)?
        .error_for_status()
        .map_err(message)?;
    let segment = response.url().path().rsplit('/').next().unwrap();
    let mut name = percent_decode_str(segment).decode_utf8_lossy().into_owned();
    let bytes = response.bytes().await.map_err(message)?;
    let format = image::guess_format(&bytes).map_err(|_| "链接未返回有效图片")?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::Gif | ImageFormat::WebP
    ) {
        return Err("仅支持 JPG、JPEG、PNG、GIF 和 WebP".into());
    }
    image::load_from_memory_with_format(&bytes, format).map_err(message)?;
    if !valid_name(&name) {
        name = Uuid::new_v4().to_string();
    }
    if image_format(Path::new(&name)) != Some(format) {
        name = Path::new(&name)
            .with_extension(format.extensions_str()[0])
            .display()
            .to_string();
    }
    Incoming {
        name,
        bytes: bytes.into(),
    }
    .import(&app, &state, category)
}
