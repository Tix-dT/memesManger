# 表情管家 · Step 5 / 8

2026-12-23 已接入 `#quick`，支持表情九宫格、随机短语、数字速选和直发。前端已封装 [Step 4 的 9 个命令](docs/CONTRACT.md#step-4--短语与快捷面板)。`#float` 可管理表情，`#main` 仍为占位页。

## 运行与验收

本步只改前端，复用 Step 4 的 Windows x64 调试版。先从托盘退出旧版，再在 WSL2 项目根目录的两个终端分别运行以下命令。保留 exe 同目录的 `WebView2Loader.dll`。

```bash
pnpm dev
```

```bash
./src-tauri/target/x86_64-pc-windows-gnu/debug/memes-manager.exe
```

可将一张名为 `搞笑 funny 666.gif` 的新图拖到悬浮球。若库中还没有短语，在调试版主窗口按 `Ctrl+Shift+I`，在 Console 执行一次以下代码。

```js
const api = await import('/src/api/index.ts')
await api.upsertPhrase({
  id: null, title: '搞笑', keywords: ['funny'], variants: ['笑死我了', '哈哈哈']
})
```

在 Windows 微信或 QQ 的测试会话中，按默认设置验收。每次执行后重新点进聊天输入框，按 `Alt+Space` 呼出面板。

1. 面板应自动聚焦空搜索框，高亮第 1 项，最多展示 9 张表情。检查 GIF 播放、标题与分类。按 `Esc` 或点击窗外应隐藏，再打开应清空搜索并重置高亮。
2. 分别搜 `搞笑`、`funny`、`gaoxiao`、`gx`，均应命中示例图。中文输入法组词时按数字选字或回车，不应执行面板候选。
3. 空搜索按主键盘 `1–9` 选择现有编号。带词时用 `Alt+1–9`，也可用四向键选中后按 `Enter`，或悬浮后单击。面板应隐藏并将表情粘贴到聊天输入框。输入 `funny 666` 时数字应保留在搜索词中。
4. 输入 `/` 应显示「快捷短语」、标题、预览和「随机 2 条」。仅有前缀时按数字速选，输入 `/gx` 后用上下键和 `Enter` 或 `Alt+1–9`。连续选同一条示例短语应交替粘贴两条文案。
5. 分别输入 `funny` 和 `/gx`，紧接着按 `\` 或 `Shift+Enter`，应粘贴当前高亮项并发送。关闭 `autoPaste` 后普通选择只复制，直发仍粘贴并发送。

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

本步通过 TypeScript 检查和 Vite 前端构建。Windows 功能由用户验收。

```bash
pnpm exec tsc --noEmit
pnpm build
```

需要重建 Step 4 调试版时执行以下命令。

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
| [接口契约](docs/CONTRACT.md)、[TypeScript](src/types/contract.ts)、[Rust](src-tauri/src/contract.rs) | 存储、命令参数、返回值和事件载荷 |

Step 6 按 [AI 契约](docs/CONTRACT.md#step-6--ai) 接入 `classify_meme_with_ai` 和 `test_ai_connection`。主界面和悬浮窗 AI 交互留到 Step 7。
