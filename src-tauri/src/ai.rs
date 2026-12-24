use crate::{
    commands::{invalid_name_char, reserved_name},
    contract::{AiConnection, AiConnectionResult, AiStatus, Meme, Settings},
    scan::{fingerprint, move_image, relative},
    storage::{message, AppState, Library, DEFAULT_CATEGORY},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{
    codecs::{gif::GifDecoder, jpeg::JpegEncoder},
    imageops, AnimationDecoder, DynamicImage, Rgba, RgbaImage,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::BufReader,
    path::Path,
    time::{Duration, Instant},
};
use tauri::{async_runtime, AppHandle, Emitter, Manager};

#[derive(Deserialize)]
struct Classification {
    category: String,
    title: String,
    tags: Vec<String>,
    keywords_en: Vec<String>,
    description: String,
}

fn image_url(path: &Path) -> Result<String, String> {
    let image = match crate::scan::image_format(path) {
        Some(image::ImageFormat::Gif) => {
            let file = fs::File::open(path).map_err(message)?;
            let mut frames = GifDecoder::new(BufReader::new(file))
                .map_err(message)?
                .into_frames();
            let mut frame = frames
                .next()
                .ok_or("GIF 没有可用帧")?
                .map_err(message)?
                .into_buffer();
            loop {
                let first = frame.get_pixel(0, 0);
                let mut variation = frame
                    .pixels()
                    .filter(|pixel| pixel[3] > 16 && *pixel != first);
                if variation.nth(frame.pixels().len() / 100).is_some() {
                    break;
                }
                match frames.next() {
                    Some(next) => frame = next.map_err(message)?.into_buffer(),
                    None => break,
                }
            }
            DynamicImage::ImageRgba8(frame)
        }
        _ => image::open(path).map_err(message)?,
    };
    let scaled = match image.width().max(image.height()) > 768 {
        true => image.thumbnail(768, 768),
        false => image,
    };
    let rgb = match scaled.color().has_alpha() {
        true => {
            let mut white = RgbaImage::from_pixel(scaled.width(), scaled.height(), Rgba([255; 4]));
            imageops::overlay(&mut white, &scaled.into_rgba8(), 0, 0);
            DynamicImage::ImageRgba8(white).into_rgb8()
        }
        false => scaled.into_rgb8(),
    };
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 80)
        .encode_image(&rgb)
        .map_err(message)?;
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg)))
}

impl Settings {
    pub fn ai_connection(&self) -> Result<AiConnection, String> {
        AiConnection {
            ai_base_url: self.ai_base_url.clone(),
            ai_api_key: self.ai_api_key.clone(),
            ai_model: self.ai_model.clone(),
        }
        .validated()
    }
}

impl AiConnection {
    fn validated(mut self) -> Result<Self, String> {
        self.ai_base_url = self.ai_base_url.trim().to_owned();
        self.ai_api_key = self.ai_api_key.trim().to_owned();
        self.ai_model = self.ai_model.trim().to_owned();
        if self.ai_base_url.is_empty() || self.ai_api_key.is_empty() || self.ai_model.is_empty() {
            return Err("请填写 AI 服务地址、API Key 和模型名".into());
        }
        let mut url =
            reqwest::Url::parse(&self.ai_base_url).map_err(|_| "请填写有效的 AI 服务地址")?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err("AI 服务地址仅支持 HTTP 或 HTTPS".into());
        }
        let path = url.path().trim_end_matches('/');
        url.set_path(&format!(
            "{}/chat/completions",
            path.trim_end_matches("/chat/completions")
        ));
        self.ai_base_url = url.into();
        Ok(self)
    }

    async fn completion(&self, body: Value) -> Result<Value, String> {
        let response = reqwest::Client::new()
            .post(&self.ai_base_url)
            .bearer_auth(&self.ai_api_key)
            .timeout(Duration::from_secs(90))
            .json(&body)
            .send()
            .await
            .map_err(|error| error.without_url().to_string())?;
        let status = response.status();
        let mut data = response
            .json::<Value>()
            .await
            .map_err(|_| format!("AI 服务返回 HTTP {status}，未收到 JSON，请检查服务地址"))?;
        if !status.is_success() || !data["error"].is_null() {
            let detail = data["error"]["message"]
                .as_str()
                .unwrap_or("AI 请求失败")
                .replace(&self.ai_api_key, "***");
            return Err(format!(
                "HTTP {status}：{}",
                detail.chars().take(160).collect::<String>()
            ));
        }
        data.pointer_mut("/choices/0/message")
            .filter(|reply| reply.is_object())
            .map(Value::take)
            .ok_or("AI 服务未返回 choices[0].message".into())
    }

    async fn recognize(
        &self,
        path: String,
        categories: Vec<String>,
        prompt: String,
    ) -> Result<Classification, String> {
        let url = async_runtime::spawn_blocking(move || image_url(Path::new(&path)))
            .await
            .map_err(message)??;
        let instruction = format!(
            "识别表情图并直接调用 classify_meme。若不支持工具，只输出同结构的 JSON 对象。\n\
             category 优先复用已有分类，只有都不匹配时才新建简洁、合法的 Windows 中文文件夹名。已有分类：{}。\n\
             title 用好搜的 2~12 字中文标题，tags 为常用中文情绪或梗标签数组，keywords_en 为常用英文搜索词数组，description 简述画面和使用场景。\n{}",
            json!(categories), prompt
        );
        let reply = self
            .completion(json!({
                "model": self.ai_model,
                "messages": [{"role": "user", "content": [
                    {"type": "text", "text": instruction},
                    {"type": "image_url", "image_url": {"url": url}}
                ]}],
                "tools": [{"type": "function", "function": {
                    "name": "classify_meme",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "category": {"type": "string"},
                            "title": {"type": "string"},
                            "tags": {"type": "array", "items": {"type": "string"}},
                            "keywords_en": {"type": "array", "items": {"type": "string"}},
                            "description": {"type": "string"}
                        },
                        "required": ["category", "title", "tags", "keywords_en", "description"]
                    }
                }}],
                "tool_choice": {"type": "function", "function": {"name": "classify_meme"}}
            }))
            .await?;
        let function = &reply["tool_calls"][0]["function"];
        let result = match function.get("name") {
            Some(name) if name == "classify_meme" => &function["arguments"],
            Some(_) => return Err("AI 未调用 classify_meme".into()),
            None => &reply["content"],
        };
        match result.as_str() {
            Some(text) => {
                let start = text.find('{').ok_or("AI 未返回分类 JSON")?;
                let object = &text[start..];
                let end = object.rfind('}').ok_or("AI 分类 JSON 不完整")?;
                serde_json::from_str(&object[..=end])
            }
            None => serde_json::from_value(result.clone()),
        }
        .map_err(|error| format!("AI 分类格式错误：{error}"))
    }
}

#[tauri::command]
pub async fn test_ai_connection(connection: AiConnection) -> Result<AiConnectionResult, String> {
    let start = Instant::now();
    let connection = connection.validated()?;
    let result = connection
        .completion(json!({
            "model": connection.ai_model,
            "messages": [{"role": "user", "content": "OK"}],
            "max_tokens": 1
        }))
        .await;
    let elapsed_ms = start.elapsed().as_millis();
    result.map_err(|error| format!("{error}（{elapsed_ms} ms）"))?;
    Ok(AiConnectionResult {
        elapsed_ms,
        message: format!("已连接到 {}", connection.ai_model),
    })
}

impl Library {
    fn set_ai_status(
        &mut self,
        app: &AppHandle,
        index: usize,
        error: Option<String>,
    ) -> Result<Meme, String> {
        let mut meme = self.memes[index].clone();
        meme.meta.ai_status = match error {
            Some(_) => AiStatus::Failed,
            None => AiStatus::Pending,
        };
        meme.meta.ai_error = error;
        let saved = self.save_meme(index, meme)?;
        app.emit("meme:ai-updated", &saved).map_err(message)?;
        Ok(saved)
    }

    fn apply_classification(
        &mut self,
        app: &AppHandle,
        index: usize,
        mut result: Classification,
    ) -> Result<Meme, String> {
        result.category.retain(|ch| !invalid_name_char(ch));
        let name = result.category.trim().trim_end_matches([' ', '.']);
        let name = match name.is_empty() || reserved_name(name) {
            true => DEFAULT_CATEGORY,
            false => name,
        };
        fs::create_dir_all(self.root.join("memes").join(name)).map_err(message)?;
        let category = match self
            .categories
            .iter()
            .find(|item| item.eq_ignore_ascii_case(name))
        {
            Some(existing) => existing.as_str(),
            None => {
                self.categories.push(name.to_owned());
                self.categories_changed(app)?;
                name
            }
        };
        let current = &self.memes[index];
        let mut meta = current.meta.clone();
        meta.title = result.title;
        meta.tags = result.tags;
        meta.keywords = meta.tags.clone();
        for word in result.keywords_en {
            if !meta.keywords.contains(&word) {
                meta.keywords.push(word);
            }
        }
        meta.description = result.description;
        meta.ai_status = AiStatus::Done;
        meta.ai_error = None;
        if current.category == category {
            return self.save_meme(index, meta.indexed(&self.root));
        }

        let source = Path::new(&current.file_path).to_owned();
        let target = self
            .root
            .join("memes")
            .join(category)
            .join(source.file_name().unwrap());
        if target.is_file() && fingerprint(&fs::read(&target).map_err(message)?) == meta.sha256 {
            return Err("目标分类已有同名同内容的表情，已保留两份原图".into());
        }
        let moved = move_image(&source, &target).map_err(message)?;
        meta.rel_path = relative(&self.root, &moved);
        self.save_meme(index, meta.indexed(&self.root))
            .map_err(|error| match move_image(&moved, &source) {
                Ok(_) => error,
                Err(rollback) => format!("{error}，移回原图失败：{rollback}"),
            })
    }
}

pub async fn classify(
    app: &AppHandle,
    id: &str,
    connection: &AiConnection,
) -> Result<Meme, String> {
    let state = app.state::<AppState>();
    let (current, categories, prompt) = {
        let mut library = state.lock().unwrap();
        let index = library.index(id)?;
        (
            library.set_ai_status(app, index, None)?,
            library.categories.clone(),
            library.settings.ai_prompt.clone(),
        )
    };
    let result = connection
        .recognize(current.file_path, categories, prompt)
        .await;
    let mut library = state.lock().unwrap();
    let index = library.index(id)?;
    let outcome = result.and_then(|classification| {
        if library.memes[index].meta.sha256 != current.meta.sha256 {
            return Err("识别期间图片内容已更换，请重新识别".into());
        }
        library.apply_classification(app, index, classification)
    });
    match outcome {
        Ok(meme) => {
            app.emit("meme:updated", &meme).map_err(message)?;
            app.emit("meme:ai-updated", &meme).map_err(message)?;
            Ok(meme)
        }
        Err(error) => {
            library.set_ai_status(app, index, Some(error.clone()))?;
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn classify_meme_with_ai(app: AppHandle, id: String) -> Result<Meme, String> {
    let connection = {
        let state = app.state::<AppState>();
        let mut library = state.lock().unwrap();
        match library.settings.ai_connection() {
            Ok(connection) => connection,
            Err(error) => {
                let index = library.index(&id)?;
                library.set_ai_status(&app, index, Some(error.clone()))?;
                return Err(error);
            }
        }
    };
    classify(&app, &id, &connection).await
}
