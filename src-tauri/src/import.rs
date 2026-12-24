use crate::{
    commands::valid_name,
    contract::{AiMode, ImportFailure, ImportReport, ImportedMeme, Meme, MemeMeta},
    scan::{fingerprint, image_format, move_image, relative},
    storage::{message, AppState, Library, DEFAULT_CATEGORY},
};
use image::ImageFormat;
use percent_encoding::percent_decode_str;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

pub struct Incoming {
    pub name: PathBuf,
    pub bytes: Vec<u8>,
}

impl Incoming {
    pub fn file(path: &Path) -> Result<Self, String> {
        if !path.is_absolute() || !path.is_file() {
            return Err("请提供已存在的图片文件绝对路径".into());
        }
        Self::read(
            path.file_name().unwrap().into(),
            BufReader::new(fs::File::open(path).map_err(message)?),
        )
    }

    pub fn read(mut name: PathBuf, mut source: impl BufRead) -> Result<Self, String> {
        let format = image::guess_format(source.fill_buf().map_err(message)?)
            .ok()
            .filter(ImageFormat::reading_enabled)
            .ok_or("无法识别图片，支持 JPG、JPEG、JFIF、PNG、APNG、GIF、WebP 和 BMP")?;
        let mut bytes = Vec::new();
        source.read_to_end(&mut bytes).map_err(message)?;
        image::load_from_memory_with_format(&bytes, format)
            .map_err(|e| format!("图片格式无效：{e}"))?;
        if image_format(&name) != Some(format) {
            name.set_extension(format.extensions_str()[0]);
        }
        Ok(Self { name, bytes })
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

pub enum ImportSource {
    File(PathBuf),
    Bytes(String, Result<Vec<u8>, String>),
}

pub fn import_batch(
    app: &AppHandle,
    state: &AppState,
    sources: impl IntoIterator<Item = ImportSource>,
    category: Option<String>,
) -> Result<ImportReport, String> {
    let mut library = state.lock().unwrap();
    let dir = library.category_dir(category.as_deref().unwrap_or(DEFAULT_CATEGORY))?;
    let mut memes = library.memes.clone();
    let mut report = ImportReport::default();
    for source in sources {
        let (path, incoming) = match source {
            ImportSource::File(path) => (path.display().to_string(), Incoming::file(&path)),
            ImportSource::Bytes(name, bytes) => {
                let incoming =
                    bytes.and_then(|data| Incoming::read(name.as_str().into(), data.as_slice()));
                (name, incoming)
            }
        };
        match incoming.and_then(|image| image.stage(&library, &dir, &mut memes)) {
            Ok(imported) => report.imported.push(imported),
            Err(error) => report.failed.push(ImportFailure { path, error }),
        }
    }
    library.finish_import(app, memes)?;
    Ok(report)
}

#[tauri::command]
pub async fn import_meme_files(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    category: Option<String>,
) -> Result<ImportReport, String> {
    import_batch(
        &app,
        &state,
        paths
            .into_iter()
            .map(|path| ImportSource::File(path.into())),
        category,
    )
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
    import_url(&app, &state, url, category, None, None).await
}

pub async fn import_url(
    app: &AppHandle,
    state: &AppState,
    url: reqwest::Url,
    category: Option<String>,
    referer: Option<&str>,
    user_agent: Option<&str>,
) -> Result<ImportedMeme, String> {
    let mut request = reqwest::Client::new().get(url);
    if let Some(agent) = user_agent {
        request = request.header(reqwest::header::USER_AGENT, agent);
    }
    if let Some(source) = referer {
        request = request.header(reqwest::header::REFERER, source);
    }
    let response = request
        .send()
        .await
        .map_err(message)?
        .error_for_status()
        .map_err(message)?;
    let segment = response.url().path().rsplit('/').next().unwrap();
    let mut name = percent_decode_str(segment).decode_utf8_lossy().into_owned();
    if !valid_name(&name) {
        name = Uuid::new_v4().to_string();
    }
    Incoming::read(
        name.into(),
        response.bytes().await.map_err(message)?.as_ref(),
    )?
    .import(app, state, category)
}
