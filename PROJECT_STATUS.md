# 表情管家 · Step 6 / 8

2026-12-24 已接入[单轮 AI 识别和连接测试](docs/CONTRACT.md#step-6--ai)。文件、URL 和剪贴板导入共用后台自动分类。保留 Step 5 的快捷面板和悬浮球，主界面与 AI 交互留到 Step 7。

## 运行与验收

从托盘退出旧版，在 WSL2 项目根目录的两个终端分别运行以下命令。保留 exe 同目录的 `WebView2Loader.dll`。

```bash
pnpm dev
```

```bash
./src-tauri/target/x86_64-pc-windows-gnu/debug/memes-manager.exe
```

在调试版主窗口按 `Ctrl+Shift+I`，打开 Console。填入支持视觉和工具参数的 OpenAI 兼容服务信息，先测试未保存的配置，成功应显示 `elapsedMs` 和 `message`。

```js
const api = await import('/src/api/index.ts')
const connection = { aiBaseUrl: 'https://示例域名/v1/', aiApiKey: '替换密钥', aiModel: '替换模型名' }
await api.invoke('test_ai_connection', { connection })
```

将一张 GIF 拖到悬浮球，执行以下代码。若库中已有多张 GIF，可把 `find` 的条件改成指定的文件名。

```js
const settings = await api.invoke('get_settings')
const saveAI = aiMode => api.invoke('update_settings', {
  settings: { ...settings, ...connection, aiMode, aiPrompt: '请优先按情绪分类' }
})
await saveAI('ask')
const stopAI = await api.listen('meme:ai-updated', meme => console.log(meme.aiStatus, meme))
const gif = (await api.invoke('list_memes')).find(m => m.relPath.toLowerCase().endsWith('.gif'))
await api.invoke('classify_meme_with_ai', { id: gif.id })
```

1. 应依次收到 `pending` 和 `done`。执行 `await api.invoke('open_data_dir')`，核对原动图、文件名、分类目录与 `memes.json` 的 `relPath`。用 `Alt+Space` 搜索新标题首字母或英文关键词，应命中原图。
2. 执行 `await saveAI('auto')`，分别拖入新图片、导入图片 URL、用 `Alt+Shift+C` 导入剪贴板新图。应先入库再收到分类结果，重复导入同一张图不应重复识别。
3. 执行 `await api.invoke('update_settings', { settings: { ...settings, ...connection, aiApiKey: '' } })` 后再对同一 ID 手动识别，应返回配置错误并收到 `failed`，原文件位置和标题等字段不变。执行 `await saveAI('ask')` 恢复有效配置，执行 `stopAI()` 取消监听。

## 实测环境

| 环境 | 结果 |
| --- | --- |
| WSL2 | Ubuntu 26.04.1 LTS x86_64，内核 6.18.58.1-microsoft-standard-WSL2，WSLInterop 已启用 |
| Rust | rustc / cargo 1.100.0，已安装 x86_64-pc-windows-gnu。未安装 cargo-xwin |
| MinGW-w64 | Step 1 安装 gcc-mingw-w64-x86-64-posix，实测 GCC 13-posix、windres 2.45.90.20260125 |
| 前端 | WSL2 Node 24.24.0，pnpm 12.16.1。前端资源由 Vite 本地打包，无 CDN |
| Windows | 构建号 26200，Node 24.22.1、pnpm 11.25.0、VS 2022 Build Tools（MSVC 14.44.35207）、SDK 10.0.26100.0、WebView2 159.0.4402.78。PATH 及默认 Cargo 目录未找到 Windows Rust |

采用 WSL2 + Windows GNU 目标。无需另装 Windows Rust、cargo-xwin 或 Linux WebKitGTK。业务代码为纯 Rust，无 SQLite。MinGW 负责 rustls 依赖 ring 的原生代码编译、Windows 资源编译和链接，WebView2 加载器是预编译 DLL。

## 构建

以下命令均从项目根目录在 WSL2 执行。本机已装好工具。新环境装好 Rust、Node 和项目指定的 pnpm 后，执行以下准备命令。

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64-posix
pnpm install --frozen-lockfile
```

本步通过 TypeScript 类型检查、Rust 格式检查、Windows GNU 检查、Clippy 和调试版构建。功能由用户验收。

```bash
pnpm exec tsc --noEmit
```

需要重建 Step 6 调试版时执行以下命令。

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo check --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu -- -D warnings
cargo build --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
```

需要生成独立发布版时运行 `pnpm tauri build --no-bundle --target x86_64-pc-windows-gnu`。

## 目录与下一步

| 路径 | 用途 |
| --- | --- |
| `index.html`、`src/main.tsx`、`src/style.css` | 按 #main、#float、#quick 分流，关闭主窗时隐藏到托盘 |
| `src/api/index.ts` | 按 Commands、Events 类型封装 invoke 和 listen |
| `src/FloatWindow.tsx`、`src/float.css` | 64×64 悬浮球、原生菜单、340×420 预览面板和事件订阅 |
| `src/QuickWindow.tsx`、`src/quick.css` | 680×460 快捷候选面板、输入法与键盘操作、窗口和设置事件 |
| `src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json` | 三窗、[本地图片访问范围](https://v2.tauri.app/security/asset-protocol/)、窗口及插件权限 |
| `src-tauri/src/main.rs`、`src-tauri/icons/icon.ico` | 桌面入口、[系统托盘](https://v2.tauri.app/learn/system-tray/)与图标 |
| `src-tauri/src/storage.rs`、`scan.rs` | JSON 原子写入、拼音索引、磁盘扫描、SHA-256 认领及同步事件 |
| `src-tauri/src/commands.rs`、`import.rs`、`clipboard.rs` | 分类与表情编辑、设置、三个导入渠道和 Windows CF_HDROP |
| `src-tauri/src/shortcuts.rs`、`phrases.rs`、`quick.rs` | 全局快捷键、短语读写和随机抽取、内存检索、隐藏与 SendInput |
| `src-tauri/src/ai.rs` | GIF 选帧、JPEG 缩放、OpenAI 兼容请求、分类移动与识别状态 |
| [接口契约](docs/CONTRACT.md)、[TypeScript](src/types/contract.ts)、[Rust](src-tauri/src/contract.rs) | 存储、命令参数、返回值和事件载荷 |

Step 7 在 `src/api/index.ts` 封装两个 AI 命令，主界面接入设置和表情管理，悬浮窗按 `aiMode` 处理询问、自动分类和跳过。监听 `meme:ai-updated` 区分识别开始与普通入库。
