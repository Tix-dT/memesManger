use crate::{
    contract::ImportedMeme,
    import::{import_meme_url, Incoming},
    storage::{message, record_usage, AppState},
};
use chrono::Utc;
use clipboard_win::{
    formats::RawData, get_clipboard, is_format_avail, raw, register_format, Clipboard,
};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};
use tauri::{AppHandle, State, WebviewWindow};

fn clipboard_image(formats: &[&str]) -> Option<Incoming> {
    formats.iter().find_map(|format| {
        let id = register_format(format)?.get();
        if !is_format_avail(id) {
            return None;
        }
        let bytes = get_clipboard(RawData(id)).ok()?;
        let name = format!("clipboard_{}", Utc::now().timestamp_millis());
        Incoming::read(name.into(), bytes.as_slice()).ok()
    })
}

#[tauri::command]
pub async fn import_meme_from_clipboard(
    app: AppHandle,
    state: State<'_, AppState>,
    category: Option<String>,
) -> Result<ImportedMeme, String> {
    let url = {
        if let Some(image) = clipboard_image(&[
            "GIF",
            "image/gif",
            "WebP",
            "image/webp",
            "APNG",
            "image/apng",
        ]) {
            return image.import(&app, &state, category);
        }
        let mut clipboard = arboard::Clipboard::new().map_err(message)?;
        if let Ok(paths) = clipboard.get().file_list() {
            if let Some(image) = paths.iter().find_map(|path| Incoming::file(path).ok()) {
                return image.import(&app, &state, category);
            }
        }
        if let Some(image) = clipboard_image(&[
            "PNG",
            "image/png",
            "JFIF",
            "JPEG",
            "image/jpeg",
            "image/bmp",
        ]) {
            return image.import(&app, &state, category);
        }
        if let Ok(image) = clipboard.get_image() {
            let mut bytes = Vec::new();
            PngEncoder::new(&mut bytes)
                .write_image(
                    &image.bytes,
                    image.width as u32,
                    image.height as u32,
                    ExtendedColorType::Rgba8,
                )
                .map_err(message)?;
            let name = format!("clipboard_{}.png", Utc::now().timestamp_millis()).into();
            return Incoming { name, bytes }.import(&app, &state, category);
        }
        clipboard
            .get_text()
            .map_err(|_| "剪贴板中没有可用的图片文件、位图或图片链接")?
    };
    import_meme_url(app, state, url, category).await
}

#[tauri::command]
pub fn copy_meme_to_clipboard(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    id: String,
) -> Result<(), String> {
    let owner = window.hwnd().map_err(message)?;
    let mut library = state.lock().unwrap();
    let index = library.index(&id)?;
    let mut meme = library.memes[index].clone();
    {
        let _clipboard = Clipboard::new_for(owner.0).map_err(message)?;
        clipboard_win::empty().map_err(message)?;
        raw::set_file_list(&[&meme.file_path]).map_err(message)?;
    }
    record_usage(
        &mut meme.meta.use_count,
        &mut meme.meta.use_frequency,
        &mut meme.meta.last_used_at,
        Utc::now(),
    );
    library.update(&app, index, meme)?;
    Ok(())
}
