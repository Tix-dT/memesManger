# 表情管家 · Step 3 / 8

2026-12-23 已接入 [Step 2 的 16 个命令](docs/CONTRACT.md#step-2--文件库与设置)和类型化事件。`#float` 支持拖放、剪贴板导入、分类预览、复制原文件及目录同步。主界面和快捷面板仍为占位页。

## 运行与验收

在 Windows 启动发布版 `memes-manager.exe`，保留同目录的 `WebView2Loader.dll`。也可从 WSL2 项目根目录直接启动，无需 Vite。

```bash
./src-tauri/target/x86_64-pc-windows-gnu/release/memes-manager.exe
```

1. 把 JPG、PNG、GIF 或 WebP 从资源管理器拖到悬浮球，球体应高亮并脉冲。松开后应提示保存结果。重复拖入同一张图片应提示「表情已存在」。
2. 单击悬浮球展开预览。复制另一张图片文件，点「剪贴板导入」。新图应出现在「全部」和「未分类」。分类标签只筛选预览，滚轮可横向浏览标签。
3. 保持预览展开，在资源管理器打开 `%LOCALAPPDATA%\com.memesmanager.desktop\memes`。放入一张新图，约一秒后应自动移入「未分类」。新建一级目录，把图片移入再移出，分类、数量和预览应自动更新。也可点击「刷新目录」手动同步。
4. 确认 GIF 在网格内自动播放，悬停查看标题和分类。单击 GIF，看到「已复制到剪贴板」后到微信或 QQ 按 `Ctrl+V`，核对原文件名和动图效果。
5. 收起后左键拖动悬浮球到屏幕边角。松开不应展开，单击展开应避开任务栏，收起回到原位。右键检查五个菜单项。主窗关闭后可从悬浮球重新打开。「隐藏悬浮窗」仅对本次运行生效，从托盘退出并重启可恢复悬浮球并核对位置。

Windows 上 Tauri 默认接管 WebView2 拖放。本步保留原生文件拖放，收到 HTML5 拖放事件时从网页图片或链接提取 HTTP(S) 地址。若浏览器拖图无响应，复制图片地址后点「剪贴板导入」。

开发预览时在一个 WSL2 终端运行 `pnpm dev`，另一个运行 `./src-tauri/target/x86_64-pc-windows-gnu/debug/memes-manager.exe`。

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

本步执行以下类型检查、前端和 Windows x64 发布版构建。仅检查桌面静态截图，功能由用户验收。

```bash
pnpm exec tsc --noEmit
pnpm build
pnpm tauri build --no-bundle --target x86_64-pc-windows-gnu
```

Rust 变更后用以下命令检查并重新生成调试版。

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo check --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu -- -D warnings
cargo build --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
```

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
| [接口契约](docs/CONTRACT.md)、[TypeScript](src/types/contract.ts)、[Rust](src-tauri/src/contract.rs) | 存储、命令参数、返回值和事件载荷 |

Step 4 按[短语与快捷面板契约](docs/CONTRACT.md#step-4--短语与快捷面板)接入后端命令及快捷键。快捷面板 UI 留到 Step 5，AI 后端留到 Step 6，主界面与悬浮窗 AI 交互留到 Step 7。
