use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiStatus {
    Pending,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiMode {
    Ask,
    Auto,
    Off,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConnection {
    pub ai_base_url: String,
    pub ai_api_key: String,
    pub ai_model: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConnectionResult {
    pub elapsed_ms: u128,
    pub message: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChatSendKey {
    #[serde(rename = "Enter")]
    Enter,
    #[serde(rename = "Ctrl+Enter")]
    CtrlEnter,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemeMeta {
    pub id: String,
    pub rel_path: String,
    pub sha256: String,
    pub title: String,
    pub tags: Vec<String>,
    pub keywords: Vec<String>,
    pub description: String,
    pub ai_status: AiStatus,
    pub ai_error: Option<String>,
    pub use_count: u32,
    #[serde(default)]
    pub use_frequency: f64,
    pub last_used_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meme {
    #[serde(flatten)]
    pub meta: MemeMeta,
    pub category: String,
    pub file_path: String,
    #[serde(flatten)]
    pub search: SearchIndex,
}

#[derive(Clone, Default, Serialize)]
pub struct SearchIndex {
    pub pinyin: String,
    pub initials: String,
    #[serde(skip)]
    pub text: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Phrase {
    pub id: String,
    pub title: String,
    pub keywords: Vec<String>,
    #[serde(deserialize_with = "variants")]
    pub variants: Vec<String>,
    pub use_count: u32,
    #[serde(default)]
    pub use_frequency: f64,
    pub last_used_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip)]
    pub search: SearchIndex,
    #[serde(skip)]
    pub last_variant: Option<String>,
}

#[derive(Deserialize)]
pub struct PhraseEdit {
    pub id: Option<String>,
    pub title: String,
    pub keywords: Vec<String>,
    #[serde(deserialize_with = "variants")]
    pub variants: Vec<String>,
}

fn variants<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<String>, D::Error> {
    let mut texts = Vec::<String>::deserialize(input)?;
    texts.retain(|text| !text.trim().is_empty());
    if texts.is_empty() {
        return Err(serde::de::Error::custom("短语至少需要一条非空文案"));
    }
    Ok(texts)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhraseResult {
    #[serde(flatten)]
    pub phrase: Phrase,
    pub variant_count: usize,
    pub preview: String,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub quick_hotkey: String,
    #[serde(default = "default_true")]
    pub quick_no_activate: bool,
    pub clipboard_hotkey: String,
    pub phrase_prefix: String,
    pub instant_send_key: String,
    pub chat_send_key: ChatSendKey,
    pub auto_paste: bool,
    pub paste_delay_ms: u32,
    pub send_delay_ms: u32,
    pub ai_mode: AiMode,
    pub float_visible: bool,
    pub float_x: Option<i32>,
    pub float_y: Option<i32>,
    pub autostart: bool,
    pub data_dir: String,
    pub ai_base_url: String,
    pub ai_api_key: String,
    pub ai_model: String,
    pub ai_prompt: String,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MemeSort {
    #[default]
    Smart,
    Recent,
    Frequency,
    Count,
    Newest,
}

#[derive(Deserialize)]
pub struct MemeFilter {
    pub category: Option<String>,
    pub query: Option<String>,
    pub sort: Option<MemeSort>,
}

#[derive(Deserialize)]
pub struct MemeEdit {
    pub id: String,
    pub category: String,
    pub title: String,
    pub tags: Vec<String>,
    pub keywords: Vec<String>,
    pub description: String,
}

#[derive(Clone, Serialize)]
pub struct Category {
    pub name: String,
    pub count: usize,
}

#[derive(Clone, Default, PartialEq, Serialize)]
pub struct SyncReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
}

#[derive(Serialize)]
pub struct ImportedMeme {
    #[serde(flatten)]
    pub meme: Meme,
    pub deduplicated: bool,
}

#[derive(Serialize)]
pub struct ImportFailure {
    pub path: String,
    pub error: String,
}

#[derive(Default, Serialize)]
pub struct ImportReport {
    pub imported: Vec<ImportedMeme>,
    pub failed: Vec<ImportFailure>,
}
