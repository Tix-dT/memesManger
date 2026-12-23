use crate::contract::{
    AiMode, AiStatus, Category, ChatSendKey, Meme, MemeMeta, Phrase, SearchIndex, Settings,
};
use chrono::Utc;
use pinyin::ToPinyin;
use serde::{de::DeserializeOwned, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const DEFAULT_CATEGORY: &str = "未分类";
pub type AppState = Mutex<Library>;

pub struct Library {
    pub root: PathBuf,
    pub settings: Settings,
    pub shortcuts: Vec<tauri_plugin_global_shortcut::Shortcut>,
    pub categories: Vec<String>,
    pub memes: Vec<Meme>,
    pub meme_order: Vec<usize>,
    pub phrases: Vec<Phrase>,
    pub phrase_order: Vec<usize>,
}

fn usage_order<T>(items: &[T], key: impl Fn(&T) -> (Option<&str>, u32, &str)) -> Vec<usize> {
    let mut order: Vec<_> = (0..items.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(key(&items[i])));
    order
}

pub fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn write_json(path: &Path, data: &impl Serialize) -> io::Result<()> {
    let tmp = path.with_added_extension("tmp");
    let mut file = BufWriter::new(File::create(&tmp)?);
    serde_json::to_writer_pretty(&mut file, data)?;
    file.flush()?;
    file.get_ref().sync_all()?;
    drop(file);
    fs::rename(tmp, path)
}

fn load_json<T: DeserializeOwned + Serialize>(path: &Path, initial: T) -> io::Result<T> {
    match File::open(path) {
        Ok(file) => Ok(serde_json::from_reader(io::BufReader::new(file))?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            write_json(path, &initial)?;
            Ok(initial)
        }
        Err(error) => Err(error),
    }
}

impl Library {
    pub fn open(default_dir: PathBuf) -> io::Result<(Self, Vec<MemeMeta>)> {
        fs::create_dir_all(&default_dir)?;
        let defaults = Settings {
            quick_hotkey: "Alt+Space".into(),
            clipboard_hotkey: "Alt+Shift+C".into(),
            phrase_prefix: "/".into(),
            instant_send_key: "\\".into(),
            chat_send_key: ChatSendKey::Enter,
            auto_paste: true,
            paste_delay_ms: 80,
            send_delay_ms: 100,
            ai_mode: AiMode::Ask,
            float_visible: true,
            float_x: None,
            float_y: None,
            autostart: false,
            data_dir: default_dir.display().to_string(),
            ai_base_url: String::new(),
            ai_api_key: String::new(),
            ai_model: String::new(),
            ai_prompt: String::new(),
        };
        let initial = load_json(&default_dir.join("settings.json"), defaults)?;
        let root = PathBuf::from(&initial.data_dir);
        if !root.is_absolute() {
            return Err(io::Error::other("dataDir 必须为绝对路径"));
        }
        fs::create_dir_all(root.join("memes").join(DEFAULT_CATEGORY))?;
        let settings = match root == default_dir {
            true => initial,
            false => Settings {
                data_dir: root.display().to_string(),
                ..load_json(&root.join("settings.json"), initial)?
            },
        };
        let records = load_json(&root.join("memes.json"), Vec::new())?;
        let mut phrases = load_json(&root.join("phrases.json"), Vec::<Phrase>::new())?;
        for phrase in &mut phrases {
            phrase.reindex();
        }
        let library = Self {
            settings,
            shortcuts: Vec::new(),
            categories: Vec::new(),
            memes: Vec::new(),
            meme_order: Vec::new(),
            phrase_order: usage_order(&phrases, Phrase::rank),
            phrases,
            root,
        };
        Ok((library, records))
    }

    pub fn save_settings(&mut self, settings: Settings) -> io::Result<()> {
        write_json(&self.root.join("settings.json"), &settings)?;
        self.settings = settings;
        Ok(())
    }

    pub fn commit(&mut self, memes: Vec<Meme>) -> io::Result<()> {
        let records: Vec<_> = memes.iter().map(|meme| &meme.meta).collect();
        write_json(&self.root.join("memes.json"), &records)?;
        self.set_memes(memes);
        Ok(())
    }

    pub fn set_memes(&mut self, memes: Vec<Meme>) {
        self.meme_order = usage_order(&memes, |meme| {
            (
                meme.meta.last_used_at.as_deref(),
                meme.meta.use_count,
                &meme.meta.created_at,
            )
        });
        self.memes = memes;
    }

    pub fn save_phrases(&mut self, phrases: Vec<Phrase>) -> io::Result<()> {
        write_json(&self.root.join("phrases.json"), &phrases)?;
        self.phrase_order = usage_order(&phrases, Phrase::rank);
        self.phrases = phrases;
        Ok(())
    }

    pub fn category_list(&self) -> Vec<Category> {
        let mut counts = HashMap::new();
        for meme in &self.memes {
            *counts.entry(&meme.category).or_default() += 1;
        }
        self.categories
            .iter()
            .map(|name| Category {
                name: name.clone(),
                count: counts.get(name).copied().unwrap_or_default(),
            })
            .collect()
    }

    pub fn category_dir(&self, name: &str) -> Result<PathBuf, String> {
        if !self.categories.iter().any(|category| category == name) {
            return Err(format!("分类不存在：{name}"));
        }
        Ok(self.root.join("memes").join(name))
    }

    pub fn index(&self, id: &str) -> Result<usize, String> {
        self.memes
            .iter()
            .position(|meme| meme.meta.id == id)
            .ok_or("找不到该表情".into())
    }
}

impl MemeMeta {
    pub fn new(rel_path: String, sha256: String) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            title: Path::new(&rel_path)
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            rel_path,
            sha256,
            tags: Vec::new(),
            keywords: Vec::new(),
            description: String::new(),
            ai_status: AiStatus::Pending,
            ai_error: None,
            use_count: 0,
            last_used_at: None,
            created_at: now.clone(),
            updated_at: now,
        }
    }

    pub fn indexed(self, root: &Path) -> Meme {
        let path = Path::new(&self.rel_path);
        let category = path
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let search = SearchIndex::new(format!(
            "{} {} {} {} {} {}",
            path.file_name().unwrap().to_string_lossy(),
            self.title,
            category,
            self.tags.join(" "),
            self.keywords.join(" "),
            self.description
        ));
        Meme {
            file_path: root
                .join("memes")
                .join(&category)
                .join(path.file_name().unwrap())
                .display()
                .to_string(),
            meta: self,
            category,
            search,
        }
    }
}

impl SearchIndex {
    pub fn new(text: String) -> Self {
        let text = text.to_lowercase();
        let mut pinyin = String::new();
        let mut initials = String::new();
        for ch in text.chars() {
            match ch.to_pinyin() {
                Some(py) => {
                    pinyin.push_str(py.plain());
                    initials.push_str(py.first_letter());
                }
                None => {
                    pinyin.push(ch);
                    initials.push(ch);
                }
            }
        }
        Self {
            text,
            pinyin,
            initials,
        }
    }

    pub fn matches(&self, terms: &[&str]) -> bool {
        terms.iter().all(|term| {
            self.text.contains(term) || self.pinyin.contains(term) || self.initials.contains(term)
        })
    }
}
