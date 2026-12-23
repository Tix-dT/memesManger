# 表情管家 · Step 4 / 8

2026-12-23 已注册 [Step 2 的 16 个命令](docs/CONTRACT.md#step-2--文件库与设置)和 [Step 4 的 9 个命令](docs/CONTRACT.md#step-4--短语与快捷面板)。全局快捷键、短语管理、拼音检索和 Windows 粘贴与直发已接入后端。`#float` 可管理表情，`#main` 和 `#quick` 仍为占位页。

## 运行与验收

本步生成 Windows x64 调试版。先从托盘退出旧版，再在 WSL2 项目根目录的两个终端分别运行以下命令。保留 exe 同目录的 `WebView2Loader.dll`。

```bash
pnpm dev
```

```bash
./src-tauri/target/x86_64-pc-windows-gnu/debug/memes-manager.exe
```

1. 按默认 `Alt+Space`，应在鼠标所在屏幕中央看到置顶的「快捷候选」。再按一次应隐藏。搜索框、数字选取和反斜线交互由 Step 5 接入。
2. 在资源管理器复制一张库外 GIF，按 `Alt+Shift+C`，打开悬浮球预览，检查「未分类」新增一张。重复按键应保持一张。
3. 在调试版主窗口按 `Ctrl+Shift+I` 打开开发者工具，在 Console 执行下段。搜索结果应包含新短语，`variantCount` 为 2，`preview` 为「笑死我了」。可把 `GX` 换成 `gaoxiao` 或 `搞笑`。

```js
const { invoke } = await import('/src/api/index.ts')
const phrase = await invoke('upsert_phrase', {
  phrase: { id: null, title: '搞笑', keywords: ['funny'], variants: ['笑死我了', '哈哈哈'] }
})
await invoke('search_phrases', { query: 'GX funny' })
```

4. 在同一 Console 执行下行，5 秒内切到聊天输入框并按 `Alt+Space`。到时面板应隐藏，默认设置下应粘贴一条文案。重复执行应换另一条，`list_phrases` 应显示计次增加。将 `instantSend` 改为 `true` 可在测试会话检查发送键。表情可用 `search_memes` 取 ID，再调用 `execute_quick_meme` 核对 GIF。

```js
setTimeout(() => invoke('execute_quick_phrase', { id: phrase.id, instantSend: false }), 5000)
```

5. 在同一 Console 依次运行以下命令。第一行保存原值，第二行后用新快捷键开关面板。第三行应报快捷键重复且新组合仍可用。最后一行恢复原值。

```js
const settings = await invoke('get_settings')
await invoke('update_settings', { settings: { ...settings, quickHotkey: 'Ctrl+Shift+Space' } })
await invoke('update_settings', { settings: { ...settings, quickHotkey: settings.clipboardHotkey } })
await invoke('update_settings', { settings })
```

## 实测环境

| 环境 | 结果 |
| --- | --- |
| WSL2 | Ubuntu 26.04.1 LTS x86_64，内核 6.18.58.1-microsoft-standard-WSL2，WSLInterop 已启用 |
| Rust | rustc / cargo 1.100.0，已安装 x86_64-pc-windows-gnu。未安装 cargo-xwin |
| MinGW-w64 | Step 1 安装 gcc-mingw-w64-x86-64-posix，实测 GCC 13-posix、windres 2.45.90.20260125 |
| 前端 | WSL2 Node 24.24.0，pnpm 12.16.1。前端资源由 Vite 本地打包，无 CDN |
| Windows | 构建号 26200，Node 24.22.1、pnpm 11.25.0、VS 2022 Build Tools（MSVC 14.44.35207）、SDK 10.0.26100.0、WebView2 159.0.4402.78。PATH 及默认 Cargo 目录未找到 Windows Rust |

采用 WSL2 + Windows GNU 目标。无需另装 Windows Rust、cargo-xwin 或 Linux WebKitGTK。业务代码为纯 Rust，无 SQLite 和 C 源文件编译步骤。MinGW 负责 Windows 资源编译和链接，WebView2 加载器是预编译 DLL。

## 构建

以下命令均从项目根目录在 WSL2 执行。本机已装好工具。新环境装好 Rust、Node 和项目指定的 pnpm 后，执行以下准备命令。

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64-posix
pnpm install --frozen-lockfile
```

本步通过 TypeScript、Rust 格式、Windows GNU 检查、Clippy 和调试版构建。功能与检索耗时由用户验收。

```bash
pnpm exec tsc --noEmit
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
| `src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json` | 三窗、[本地图片访问范围](https://v2.tauri.app/security/asset-protocol/)、窗口及插件权限 |
| `src-tauri/src/main.rs`、`src-tauri/icons/icon.ico` | 桌面入口、[系统托盘](https://v2.tauri.app/learn/system-tray/)与图标 |
| `src-tauri/src/storage.rs`、`scan.rs` | JSON 原子写入、拼音索引、磁盘扫描、SHA-256 认领及同步事件 |
| `src-tauri/src/commands.rs`、`import.rs`、`clipboard.rs` | 分类与表情编辑、设置、三个导入渠道和 Windows CF_HDROP |
| `src-tauri/src/shortcuts.rs`、`phrases.rs`、`quick.rs` | 全局快捷键、短语读写和随机抽取、内存检索、隐藏与 SendInput |
| [接口契约](docs/CONTRACT.md)、[TypeScript](src/types/contract.ts)、[Rust](src-tauri/src/contract.rs) | 存储、命令参数、返回值和事件载荷 |

Step 5 按[快捷面板契约](docs/CONTRACT.md#step-4--短语与快捷面板)接入 `#quick`。监听 `quick:open` 重置输入并聚焦，解析短语前缀和直发键，按模式搜索，用数字 1–9 或点击执行，Esc 或失焦隐藏。AI 后端留到 Step 6，主界面与悬浮窗 AI 交互留到 Step 7。
