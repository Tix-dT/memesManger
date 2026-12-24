use crate::contract::{
    AiMode, AiStatus, Category, ChatSendKey, Meme, MemeMeta, MemeSort, Phrase, SearchIndex,
    Settings,
};
use chrono::{DateTime, Utc};
use pinyin::ToPinyin;
use serde::{de::DeserializeOwned, Serialize};
use std::{
    cmp::Ordering,
    collections::HashMap,
    f64::consts::LN_2,
    fs::{self, File},
    io::{self, BufWriter, Write},
    num::NonZeroUsize,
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
    pub phrases: Vec<Phrase>,
}

pub fn effective_frequency(
    use_count: u32,
    use_frequency: f64,
    last_used_at: Option<&str>,
    now: DateTime<Utc>,
) -> f64 {
    let last = match last_used_at.and_then(|s| DateTime::parse_from_rfc3339(s).ok()) {
        Some(last) => last,
        None => return 0.0,
    };
    let base = match use_frequency > 0.0 {
        true => use_frequency,
        false => f64::from(use_count),
    };
    let days = now.signed_duration_since(last).as_seconds_f64().max(0.0) / 86_400.0;
    base * (-LN_2 * days / 14.0).exp()
}

pub fn record_usage(
    use_count: &mut u32,
    use_frequency: &mut f64,
    last_used_at: &mut Option<String>,
    now: DateTime<Utc>,
) {
    *use_frequency =
        effective_frequency(*use_count, *use_frequency, last_used_at.as_deref(), now) + 1.0;
    *use_count += 1;
    *last_used_at = Some(now.to_rfc3339());
}

pub struct Rank<'a> {
    id: &'a str,
    created_at: &'a str,
    last_used_at: Option<&'a str>,
    count: u32,
    frequency: f64,
}

impl Meme {
    pub fn rank(&self, now: DateTime<Utc>) -> Rank<'_> {
        let meta = &self.meta;
        let last_used_at = meta.last_used_at.as_deref();
        Rank {
            id: &meta.id,
            created_at: &meta.created_at,
            last_used_at,
            count: meta.use_count,
            frequency: effective_frequency(meta.use_count, meta.use_frequency, last_used_at, now),
        }
    }
}

impl Phrase {
    pub fn rank(&self, now: DateTime<Utc>) -> Rank<'_> {
        let last_used_at = self.last_used_at.as_deref();
        Rank {
            id: &self.id,
            created_at: &self.created_at,
            last_used_at,
            count: self.use_count,
            frequency: effective_frequency(self.use_count, self.use_frequency, last_used_at, now),
        }
    }
}

impl Rank<'_> {
    fn compare(&self, other: &Self, sort: MemeSort) -> Ordering {
        let recent = || other.last_used_at.cmp(&self.last_used_at);
        let frequency = || other.frequency.total_cmp(&self.frequency);
        let count = || other.count.cmp(&self.count);
        match sort {
            MemeSort::Smart | MemeSort::Recent => recent().then_with(frequency).then_with(count),
            MemeSort::Frequency => frequency().then_with(count).then_with(recent),
            MemeSort::Count => count().then_with(frequency).then_with(recent),
            MemeSort::Newest => Ordering::Equal,
        }
        .then_with(|| other.created_at.cmp(self.created_at))
        .then_with(|| self.id.cmp(other.id))
    }
}

pub fn sort_matches<'a, T: 'a>(
    items: impl Iterator<Item = &'a T>,
    rank: impl Fn(&'a T, DateTime<Utc>) -> Rank<'a>,
    sort: MemeSort,
    limit: Option<NonZeroUsize>,
) -> impl Iterator<Item = &'a T> {
    let now = Utc::now();
    let mut ranked: Vec<_> = items.map(|item| (item, rank(item, now))).collect();
    match sort {
        MemeSort::Smart => {
            let recent_count = ranked
                .iter()
                .filter(|(_, key)| key.last_used_at.is_some())
                .take(9)
                .count();
            if recent_count < ranked.len() {
                ranked.select_nth_unstable_by(recent_count, |a, b| {
                    a.1.compare(&b.1, MemeSort::Recent)
                });
            }
            let (recent, remaining) = ranked.split_at_mut(recent_count);
            recent.sort_unstable_by(|a, b| a.1.compare(&b.1, MemeSort::Recent));
            if limit.is_none_or(|n| n.get() > recent_count) {
                remaining.sort_unstable_by(|a, b| a.1.compare(&b.1, MemeSort::Frequency));
            }
        }
        _ => ranked.sort_unstable_by(|a, b| a.1.compare(&b.1, sort)),
    }
    if let Some(limit) = limit {
        ranked.truncate(limit.get());
    }
    ranked.into_iter().map(|(item, _)| item)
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
            quick_no_activate: true,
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
        self.memes = memes;
    }

    pub fn save_phrases(&mut self, phrases: Vec<Phrase>) -> io::Result<()> {
        write_json(&self.root.join("phrases.json"), &phrases)?;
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
            use_frequency: 0.0,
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
