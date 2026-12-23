use crate::{
    contract::{MemeMeta, SyncReport},
    storage::{message, Library, DEFAULT_CATEGORY},
};
use chrono::Utc;
use image::ImageFormat;
use notify_debouncer_mini::DebouncedEventBatch;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
use windows::{core::HSTRING, Win32::Storage::FileSystem::MoveFileW};

pub fn image_format(path: &Path) -> Option<ImageFormat> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "png" => Some(ImageFormat::Png),
        "gif" => Some(ImageFormat::Gif),
        "webp" => Some(ImageFormat::WebP),
        _ => None,
    }
}

pub fn fingerprint(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn move_image(source: &Path, target: &Path) -> io::Result<PathBuf> {
    let source = HSTRING::from(source);
    let mut path = target.to_owned();
    for number in 2.. {
        // MoveFileW 在目标已存在时失败，避免检查重名与移动之间覆盖其他文件。
        match unsafe { MoveFileW(&source, &HSTRING::from(path.as_path())) } {
            Ok(()) => return Ok(path),
            Err(error)
                if [
                    ERROR_ALREADY_EXISTS.to_hresult(),
                    ERROR_FILE_EXISTS.to_hresult(),
                ]
                .contains(&error.code()) =>
            {
                path.set_file_name(format!(
                    "{}_{}.{}",
                    target.file_stem().unwrap().to_string_lossy(),
                    number,
                    target.extension().unwrap().to_string_lossy()
                ));
            }
            Err(error) => return Err(io::Error::other(error)),
        }
    }
    unreachable!()
}

pub fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}

impl Library {
    pub fn rescan(
        &mut self,
        app: &AppHandle,
        batch: Option<DebouncedEventBatch>,
    ) -> Result<SyncReport, String> {
        let categories = self.categories.clone();
        let manual = batch.is_none();
        let changed = match batch {
            Some(DebouncedEventBatch::Events(events)) => {
                Some(events.into_iter().map(|event| event.path).collect())
            }
            _ => None,
        };
        let report = self
            .scan(
                self.memes.iter().map(|meme| meme.meta.clone()).collect(),
                changed,
            )
            .map_err(message)?;
        if manual || report != SyncReport::default() || self.categories != categories {
            app.emit("library:synced", &report).map_err(message)?;
        }
        Ok(report)
    }

    pub fn scan(
        &mut self,
        previous: Vec<MemeMeta>,
        changed: Option<HashSet<PathBuf>>,
    ) -> io::Result<SyncReport> {
        let base = self.root.join("memes");
        let default = base.join(DEFAULT_CATEGORY);
        fs::create_dir_all(&default)?;
        let mut categories = Vec::new();
        for entry in fs::read_dir(&base)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                categories.push(entry.file_name().to_string_lossy().into_owned());
            }
            if kind.is_file() && image_format(&entry.path()).is_some() {
                move_image(&entry.path(), &default.join(entry.file_name()))?;
            }
        }
        categories.sort_by(|a, b| (a != DEFAULT_CATEGORY, a).cmp(&(b != DEFAULT_CATEGORY, b)));
        let cached: HashMap<_, _> = self
            .memes
            .iter()
            .map(|meme| (Path::new(&meme.file_path), &meme.meta.sha256))
            .collect();
        let mut files = BTreeMap::new();
        for category in &categories {
            let dir = base.join(category);
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let path = entry.path();
                let format = image_format(&path);
                if format.is_none() || !entry.file_type()?.is_file() {
                    continue;
                }
                let unchanged = changed
                    .as_ref()
                    .is_some_and(|paths| !paths.contains(&dir) && !paths.contains(&path));
                if let Some(hash) = cached.get(path.as_path()).filter(|_| unchanged) {
                    files.insert(relative(&self.root, &path), (*hash).clone());
                    continue;
                }
                let bytes = fs::read(&path)?;
                if image::guess_format(&bytes).ok() == format {
                    files.insert(relative(&self.root, &path), fingerprint(&bytes));
                }
            }
        }

        let mut report = SyncReport::default();
        let mut records = Vec::with_capacity(files.len());
        let mut unmatched = HashMap::new();
        let mut by_hash = HashMap::<String, Vec<String>>::new();
        for meta in previous {
            if files.get(&meta.rel_path) == Some(&meta.sha256) {
                files.remove(&meta.rel_path);
                records.push(meta);
                continue;
            }
            by_hash
                .entry(meta.sha256.clone())
                .or_default()
                .push(meta.rel_path.clone());
            unmatched.insert(meta.rel_path.clone(), meta);
        }

        // 先认领内容唯一的移动项，再处理同路径替换，支持两张图片交换文件名。
        let mut counts = HashMap::new();
        for hash in files.values() {
            *counts.entry(hash.clone()).or_insert(0) += 1;
        }
        files.retain(|path, hash| match by_hash.get(hash).map(Vec::as_slice) {
            Some([old]) if counts[hash] == 1 => {
                let mut meta = unmatched.remove(old).unwrap();
                meta.rel_path.clone_from(path);
                meta.updated_at = Utc::now().to_rfc3339();
                records.push(meta);
                report.updated += 1;
                false
            }
            _ => true,
        });
        for (path, hash) in files {
            match unmatched.remove(&path) {
                Some(mut meta) => {
                    meta.sha256 = hash;
                    meta.updated_at = Utc::now().to_rfc3339();
                    records.push(meta);
                    report.updated += 1;
                }
                None => {
                    records.push(MemeMeta::new(path, hash));
                    report.added += 1;
                }
            }
        }
        report.removed = unmatched.len();
        if self.memes.is_empty() || report != SyncReport::default() {
            let memes = records
                .into_iter()
                .map(|meta| meta.indexed(&self.root))
                .collect();
            match report == SyncReport::default() {
                true => self.set_memes(memes),
                false => self.commit(memes)?,
            }
        }
        self.categories = categories;
        Ok(report)
    }
}
