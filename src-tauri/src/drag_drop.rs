use crate::{
    commands::valid_name,
    contract::{ImportFailure, ImportReport},
    import::{import_batch, import_url, ImportSource},
    storage::{message, record_usage, AppState},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::Utc;
use image::RgbaImage;
use regex::Regex;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::Path,
    rc::{Rc, Weak},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, LazyLock,
    },
};
use tauri::{async_runtime::spawn_blocking, AppHandle, Emitter, Manager, State, WebviewWindow};
use tokio::sync::oneshot;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller4;
use windows::{
    core::{implement, w, Interface, Ref, BOOL, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::{
            COLORREF, DRAGDROP_E_INVALIDHWND, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP,
            DRAGDROP_S_USEDEFAULTCURSORS, HWND, LPARAM, POINT, POINTL, SIZE, S_FALSE, S_OK,
        },
        Graphics::Gdi::{
            CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        },
        Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY,
        System::{
            Com::{
                CoCreateInstance, CoTaskMemFree, IDataObject, CLSCTX_INPROC_SERVER,
                DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL, TYMED_ISTREAM,
            },
            DataExchange::RegisterClipboardFormatW,
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{
                DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl,
                RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, CF_DIB, CF_DIBV5, CF_HDROP,
                CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
            },
            SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS},
        },
        UI::{
            Shell::{
                BHID_DataObject, CLSID_DragDropHelper, DragQueryFileW, IDragSourceHelper,
                IShellItem, IShellItemArray, SHCreateItemFromParsingName,
                SHCreateShellItemArrayFromDataObject, CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW,
                CFSTR_INETURLA, CFSTR_INETURLW, CFSTR_SHELLIDLIST, FD_FILESIZE, FILEDESCRIPTORW,
                HDROP, SHDRAGIMAGE, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{EnumChildWindows, IsChild},
        },
    },
};

pub static DRAGGING_OUT: AtomicBool = AtomicBool::new(false);

struct DragGuard;

impl Drop for DragGuard {
    fn drop(&mut self) {
        DRAGGING_OUT.store(false, Ordering::Release);
    }
}

#[implement(IDropSource)]
struct DropSource;

impl IDropSource_Impl for DropSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if keys.0 & MK_LBUTTON.0 == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

fn attach_preview(data: &IDataObject, mut preview: RgbaImage) -> windows::core::Result<()> {
    let cx = preview.width() as i32;
    let cy = preview.height() as i32;
    for pixel in preview.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: cx,
            biHeight: -cy,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let helper: IDragSourceHelper =
            CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)?;
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        std::ptr::copy_nonoverlapping(preview.as_ptr(), bits.cast(), preview.len());
        let image = SHDRAGIMAGE {
            sizeDragImage: SIZE { cx, cy },
            ptOffset: POINT {
                x: cx / 2,
                y: cy / 2,
            },
            hbmpDragImage: bitmap,
            crColorKey: COLORREF(u32::MAX),
        };
        // 初始化成功后由 Shell 释放位图。
        helper.InitializeFromBitmap(&image, data).inspect_err(|_| {
            let _ = DeleteObject(bitmap.into());
        })
    }
}

fn drag_file(path: &HSTRING, preview: Option<RgbaImage>) -> windows::core::Result<bool> {
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(path, None)? };
    let data: IDataObject = unsafe { item.BindToHandler(None, &BHID_DataObject)? };
    if let Some(preview) = preview {
        let _ = attach_preview(&data, preview);
    }
    let source: IDropSource = DropSource.into();
    let mut effect = DROPEFFECT_NONE;
    let status = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect) };
    status.ok()?;
    Ok(status == DRAGDROP_S_DROP && effect != DROPEFFECT_NONE)
}

#[tauri::command]
pub async fn start_meme_drag(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, String> {
    if DRAGGING_OUT.swap(true, Ordering::AcqRel) {
        return Ok(false);
    }
    let _guard = DragGuard;
    let file_path = {
        let library = state.lock().unwrap();
        library.memes[library.index(&id)?].file_path.clone()
    };
    let (path, preview) = spawn_blocking(move || {
        let path = std::fs::canonicalize(file_path)?;
        let preview = image::open(&path)
            .ok()
            .map(|image| image.thumbnail(96, 96).into_rgba8());
        let path = path
            .to_string_lossy()
            .replacen(r"\\?\UNC\", r"\\", 1)
            .replacen(r"\\?\", "", 1);
        Ok::<_, std::io::Error>((HSTRING::from(path), preview))
    })
    .await
    .map_err(message)?
    .map_err(message)?;

    let (sender, receiver) = oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = sender.send(drag_file(&path, preview));
    })
    .map_err(message)?;
    if !receiver.await.map_err(message)?.map_err(message)? {
        return Ok(false);
    }

    spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut library = state.lock().unwrap();
        let index = library.index(&id)?;
        let mut meme = library.memes[index].clone();
        record_usage(
            &mut meme.meta.use_count,
            &mut meme.meta.use_frequency,
            &mut meme.meta.last_used_at,
            Utc::now(),
        );
        library.update(&app, index, meme)?;
        Ok(true)
    })
    .await
    .map_err(message)?
}

struct Registration {
    app: Rc<AppHandle>,
    root: HWND,
    handles: Vec<HWND>,
}

// OLE 注册、回调和撤销都在 WebView2 所在的 UI 线程执行。
thread_local! {
    static TARGETS: RefCell<HashMap<String, Registration>> = RefCell::default();
}

#[tauri::command]
pub fn attach_drop_target(window: WebviewWindow) -> Result<(), String> {
    if !matches!(window.label(), "float" | "main") {
        return Ok(());
    }
    let root = window.hwnd().map_err(message)?.0 as isize;
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    let (sender, receiver) = mpsc::channel();
    window
        .with_webview(move |view| {
            let result = unsafe {
                view.controller()
                    .cast::<ICoreWebView2Controller4>()
                    .and_then(|controller| controller.SetAllowExternalDrop(false))
            }
            .and_then(|_| register(app, label, HWND(root as _)));
            let _ = sender.send(result);
        })
        .map_err(message)?;
    receiver.recv().map_err(message)?.map_err(message)
}

fn register(app: AppHandle, label: String, root: HWND) -> windows::core::Result<()> {
    unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
        unsafe { (*(param.0 as *mut Vec<HWND>)).push(hwnd) };
        true.into()
    }

    let mut windows = vec![root];
    unsafe {
        let _ = EnumChildWindows(
            Some(root),
            Some(collect),
            LPARAM(&mut windows as *mut _ as isize),
        );
    }
    TARGETS.with_borrow_mut(|targets| {
        let registration = targets
            .entry(label.clone())
            .or_insert_with(|| Registration {
                app: Rc::new(app),
                root,
                handles: Vec::new(),
            });
        registration.handles.retain(|hwnd| windows.contains(hwnd));
        let target: IDropTarget = DropTarget {
            app: Rc::downgrade(&registration.app),
            label,
            effect: Cell::new(DROPEFFECT_NONE),
        }
        .into();
        for hwnd in windows {
            if registration.handles.contains(&hwnd) {
                continue;
            }
            if unsafe { RevokeDragDrop(hwnd) } == Err(DRAGDROP_E_INVALIDHWND.into()) {
                if hwnd == root {
                    return Err(DRAGDROP_E_INVALIDHWND.into());
                }
                continue;
            }
            match unsafe { RegisterDragDrop(hwnd, &target) } {
                Ok(()) => registration.handles.push(hwnd),
                Err(error) if hwnd == root => return Err(error),
                Err(error) => eprintln!("注册拖入子窗口失败：{error}"),
            }
        }
        Ok(())
    })
}

pub fn detach(label: &str) {
    if let Some(registration) = TARGETS.with_borrow_mut(|targets| targets.remove(label)) {
        for hwnd in registration.handles {
            if hwnd == registration.root || unsafe { IsChild(registration.root, hwnd) }.as_bool() {
                let _ = unsafe { RevokeDragDrop(hwnd) };
            }
        }
    }
}

#[implement(IDropTarget)]
struct DropTarget {
    app: Weak<AppHandle>,
    label: String,
    effect: Cell<DROPEFFECT>,
}

impl DropTarget {
    fn hover(&self, active: bool) {
        if let Some(app) = self.app.upgrade() {
            let _ = app.emit_to(
                &self.label,
                "drag:hover",
                serde_json::json!({ "active": active }),
            );
        }
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        if DRAGGING_OUT.load(Ordering::Acquire) || !supported(data.ok()?) {
            self.effect.set(DROPEFFECT_NONE);
            unsafe { *effect = DROPEFFECT_NONE };
            return Ok(());
        }
        self.effect.set(DROPEFFECT_COPY);
        unsafe { *effect = DROPEFFECT_COPY };
        self.hover(true);
        Ok(())
    }

    fn DragOver(
        &self,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        unsafe { *effect = self.effect.get() };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        if self.effect.replace(DROPEFFECT_NONE) == DROPEFFECT_COPY {
            self.hover(false);
        }
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let accepted = self.effect.get();
        unsafe { *effect = accepted };
        self.DragLeave()?;
        if accepted == DROPEFFECT_NONE {
            return Ok(());
        }
        let app = match self.app.upgrade() {
            Some(app) => app.as_ref().clone(),
            None => return Ok(()),
        };
        // 微信等延迟渲染源只在 Drop 返回前提供数据，后台任务只接收自有值。
        let payload = extract(data.ok()?);
        let label = self.label.clone();
        tauri::async_runtime::spawn(async move {
            let report = import_drop(&app, payload)
                .await
                .unwrap_or_else(|error| ImportReport {
                    imported: Vec::new(),
                    failed: vec![ImportFailure {
                        path: "拖入图片".into(),
                        error,
                    }],
                });
            let _ = app.emit_to(&label, "drag:result", &report);
        });
        Ok(())
    }
}

fn format_id(name: PCWSTR) -> u16 {
    unsafe { RegisterClipboardFormatW(name) as u16 }
}

fn global(id: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: id,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    }
}

fn contents(index: i32) -> FORMATETC {
    FORMATETC {
        lindex: index,
        tymed: (TYMED_ISTREAM.0 | TYMED_HGLOBAL.0) as u32,
        ..global(format_id(CFSTR_FILECONTENTS))
    }
}

static IMAGES: LazyLock<[u16; 13]> = LazyLock::new(|| {
    [
        format_id(w!("GIF")),
        format_id(w!("image/gif")),
        format_id(w!("WebP")),
        format_id(w!("image/webp")),
        format_id(w!("APNG")),
        format_id(w!("image/apng")),
        format_id(w!("PNG")),
        format_id(w!("image/png")),
        format_id(w!("JFIF")),
        format_id(w!("JPEG")),
        format_id(w!("image/jpeg")),
        CF_DIBV5.0,
        CF_DIB.0,
    ]
});

fn supported(data: &IDataObject) -> bool {
    let has = |format: FORMATETC| unsafe { data.QueryGetData(&format) }.is_ok();
    has(global(CF_HDROP.0))
        || has(global(format_id(CFSTR_SHELLIDLIST)))
        || (has(global(format_id(CFSTR_FILEDESCRIPTORW))) && has(contents(0)))
        || IMAGES.iter().any(|&id| has(global(id)))
        || [w!("HTML Format"), CFSTR_INETURLW, CFSTR_INETURLA]
            .into_iter()
            .any(|name| has(global(format_id(name))))
        || has(global(CF_UNICODETEXT.0))
}

fn read_medium<T>(
    data: &IDataObject,
    format: FORMATETC,
    read: impl FnOnce(&STGMEDIUM) -> Option<T>,
) -> Option<T> {
    let mut medium = unsafe { data.GetData(&format) }.ok()?;
    let value = read(&medium);
    unsafe { ReleaseStgMedium(&mut medium) };
    value
}

fn bytes(data: &IDataObject, format: FORMATETC) -> Option<Vec<u8>> {
    read_medium(data, format, |medium| unsafe {
        if medium.tymed == TYMED_ISTREAM.0 as u32 {
            let stream = medium.u.pstm.as_ref()?;
            let mut output = Vec::new();
            let mut buffer = [0u8; 65536];
            loop {
                let mut count = 0;
                let status = stream.Read(
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    Some(&mut count),
                );
                if status.is_err() {
                    return None;
                }
                output.extend_from_slice(&buffer[..count as usize]);
                if count == 0 || status == S_FALSE {
                    return Some(output);
                }
            }
        }
        let handle = medium.u.hGlobal;
        let ptr = GlobalLock(handle).cast::<u8>();
        if ptr.is_null() {
            return None;
        }
        let output = std::slice::from_raw_parts(ptr, GlobalSize(handle)).to_vec();
        let _ = GlobalUnlock(handle);
        Some(output)
    })
}

fn local_files(data: &IDataObject) -> Vec<ImportSource> {
    let files = read_medium(data, global(CF_HDROP.0), |medium| unsafe {
        let drop = HDROP(medium.u.hGlobal.0);
        Some(
            (0..DragQueryFileW(drop, u32::MAX, None))
                .map(|index| {
                    let mut path = vec![0; DragQueryFileW(drop, index, None) as usize + 1];
                    let len = DragQueryFileW(drop, index, Some(&mut path)) as usize;
                    ImportSource::File(OsString::from_wide(&path[..len]).into())
                })
                .collect::<Vec<_>>(),
        )
    })
    .unwrap_or_default();
    if !files.is_empty() {
        return files;
    }
    unsafe {
        let items = match SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(data) {
            Ok(items) => items,
            Err(_) => return Vec::new(),
        };
        (0..items.GetCount().unwrap_or(0))
            .filter_map(|index| {
                let name = items
                    .GetItemAt(index)
                    .ok()?
                    .GetDisplayName(SIGDN_FILESYSPATH)
                    .ok()?;
                let path = OsString::from_wide(name.as_wide());
                CoTaskMemFree(Some(name.0.cast()));
                Some(ImportSource::File(path.into()))
            })
            .collect()
    }
}

fn drop_name() -> String {
    format!("drop_{}", Utc::now().timestamp_millis())
}

fn virtual_files(data: &IDataObject) -> Option<Vec<ImportSource>> {
    let group = bytes(data, global(format_id(CFSTR_FILEDESCRIPTORW)))?;
    let (count, descriptors) = group.split_first_chunk::<4>()?;
    let (items, _) = descriptors.as_chunks::<{ size_of::<FILEDESCRIPTORW>() }>();
    let mut files = Vec::new();
    for (index, chunk) in items
        .iter()
        .take(u32::from_le_bytes(*count) as usize)
        .enumerate()
    {
        let item = unsafe { chunk.as_ptr().cast::<FILEDESCRIPTORW>().read_unaligned() };
        if item.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            continue;
        }
        let wide = item.cFileName;
        let len = wide.iter().position(|&ch| ch == 0).unwrap_or(wide.len());
        let name = String::from_utf16_lossy(&wide[..len]);
        let name = Path::new(&name)
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| valid_name(s))
            .map(str::to_owned)
            .unwrap_or_else(drop_name);
        let mut content = bytes(data, contents(index as i32));
        if let Some(bytes) = &mut content {
            // 浏览器也会把网页链接包装成虚拟的 .url 快捷方式。
            if bytes.starts_with(b"[InternetShortcut]") {
                continue;
            }
            if item.dwFlags & FD_FILESIZE.0 as u32 != 0 {
                bytes.truncate(((item.nFileSizeHigh as usize) << 32) | item.nFileSizeLow as usize);
            }
        }
        files.push(ImportSource::Bytes(
            name,
            content.ok_or_else(|| "无法读取虚拟文件内容".into()),
        ));
    }
    Some(files)
}

fn bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let field = |offset| {
        Some(u32::from_le_bytes(
            dib.get(offset..offset + 4)?.try_into().unwrap(),
        ))
    };
    let header = field(0)?;
    let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().unwrap());
    let colors = match field(32)? {
        0 if bits <= 8 => 1 << bits,
        used => used,
    };
    // BITMAPINFOHEADER 的位掩码跟在头部之后，V4/V5 头已包含掩码。
    let masks = match (header, field(16)?) {
        (40, 3) => 12,
        (40, 6) => 16,
        _ => 0,
    };
    let offset = header
        .checked_add(14 + masks)?
        .checked_add(colors.checked_mul(4)?)?;
    let size = u32::try_from(dib.len() + 14).ok()?;
    let mut file = Vec::with_capacity(size as usize);
    file.extend_from_slice(b"BM");
    file.extend_from_slice(&size.to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&offset.to_le_bytes());
    file.extend_from_slice(dib);
    Some(file)
}

enum Payload {
    Batch(Vec<ImportSource>),
    Link(reqwest::Url, Option<String>),
}

fn link(data: &IDataObject) -> Option<Payload> {
    static IMG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)<img\b[^>]*?\ssrc\s*=\s*(?:"([^"]+)"|'([^']+)'|([^\s>]+))"#).unwrap()
    });
    let html = bytes(data, global(format_id(w!("HTML Format")))).unwrap_or_default();
    let html = String::from_utf8_lossy(&html);
    let referer = html
        .lines()
        .take_while(|line| !line.contains('<'))
        .find_map(|line| line.strip_prefix("SourceURL:"))
        .and_then(|url| reqwest::Url::parse(url.trim()).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https"));
    let parse = |src: &str| {
        reqwest::Url::options()
            .base_url(referer.as_ref())
            .parse(src.trim())
            .ok()
            .filter(|url| matches!(url.scheme(), "file" | "http" | "https" | "data"))
    };
    let image = IMG.captures(&html).and_then(|captures| {
        let src = captures.iter().skip(1).flatten().next()?;
        parse(&src.as_str().replace("&amp;", "&"))
    });
    let url = image.or_else(|| {
        let ansi = format_id(CFSTR_INETURLA);
        [format_id(CFSTR_INETURLW), ansi, CF_UNICODETEXT.0]
            .into_iter()
            .find_map(|id| {
                let value = bytes(data, global(id))?;
                let text = match id == ansi {
                    true => String::from_utf8_lossy(&value).into_owned(),
                    false => String::from_utf16_lossy(
                        &value
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .copied()
                            .map(u16::from_le_bytes)
                            .collect::<Vec<_>>(),
                    ),
                };
                reqwest::Url::parse(text.split('\0').next()?.trim()).ok()
            })
    })?;
    Some(Payload::Link(url, referer.map(Into::into)))
}

fn extract(data: &IDataObject) -> Option<Payload> {
    let paths = local_files(data);
    if !paths.is_empty() {
        return Some(Payload::Batch(paths));
    }
    let files = virtual_files(data).unwrap_or_default();
    if files
        .iter()
        .any(|file| matches!(file, ImportSource::Bytes(_, Ok(_))))
    {
        return Some(Payload::Batch(files));
    }
    let image = IMAGES.iter().find_map(|&id| {
        let raw = bytes(data, global(id))?;
        if id == CF_DIBV5.0 || id == CF_DIB.0 {
            return bmp(&raw);
        }
        Some(raw)
    });
    if let Some(image) = image {
        return Some(Payload::Batch(vec![ImportSource::Bytes(
            drop_name(),
            Ok(image),
        )]));
    }
    link(data).or_else(|| (!files.is_empty()).then_some(Payload::Batch(files)))
}

async fn import_drop(app: &AppHandle, payload: Option<Payload>) -> Result<ImportReport, String> {
    const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    let sources = match payload.ok_or("未找到可导入的图片或链接")? {
        Payload::Batch(sources) => sources,
        Payload::Link(url, referer) => match url.scheme() {
            "file" => vec![ImportSource::File(
                url.to_file_path().map_err(|_| "本地图片路径无效")?,
            )],
            "data" => {
                let (_, encoded) = url
                    .path()
                    .strip_prefix("image/")
                    .and_then(|s| s.split_once(";base64,"))
                    .ok_or("仅支持 Base64 图片数据")?;
                vec![ImportSource::Bytes(
                    drop_name(),
                    STANDARD.decode(encoded).map_err(message),
                )]
            }
            "http" | "https" => {
                let mut report = ImportReport::default();
                match import_url(
                    app,
                    &app.state(),
                    url.clone(),
                    None,
                    referer.as_deref(),
                    Some(AGENT),
                )
                .await
                {
                    Ok(item) => report.imported.push(item),
                    Err(error) => report.failed.push(ImportFailure {
                        path: url.into(),
                        error,
                    }),
                }
                return Ok(report);
            }
            _ => return Err("不支持该图片链接".into()),
        },
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || import_batch(&app, &app.state(), sources, None))
        .await
        .map_err(message)?
}
