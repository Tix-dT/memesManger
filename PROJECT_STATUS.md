# 表情管家 · Step 2 / 8

2026-12-23 已注册 [Step 2 的 16 个命令](docs/CONTRACT.md#step-2--文件库与设置)。Windows x64 调试版已构建。前端仍为 Step 1 占位页，实际目录同步、剪贴板和悬浮窗位置由用户在 Windows 验收。旧发布版只含 Step 1。

## 运行与验收

从项目根目录启动两个 WSL2 终端。第一个运行 `pnpm dev`，第二个运行本次调试版。保留同目录的 `WebView2Loader.dll`。

```bash
./src-tauri/target/x86_64-pc-windows-gnu/debug/memes-manager.exe
```

在主窗按 `Ctrl+Shift+I` 打开开发者工具，在 Console 依次执行下列代码。仅在调试时使用内部入口，Step 3 页面通过 `@tauri-apps/api/core` 接入。

1. 打开数据目录。默认位于 `%LOCALAPPDATA%\com.memesmanager.desktop`，应有三个 JSON 文件和 `memes\未分类`。将一张 GIF 直接放入 `memes`，稍候应自动移入「未分类」。

```js
const invoke = window.__TAURI_INTERNALS__.invoke
await invoke('open_data_dir')
```

2. 给 GIF 打标签，然后在资源管理器中把它改名并移入新建的分类目录。等约一秒，按拼音或首字母筛选应看到同一个 ID、新路径和原标签。删除文件后，列表和 JSON 中对应记录应消失，可在最后验收。

```js
const gif = (await invoke('list_memes')).find(m => /\.gif$/i.test(m.relPath))
await invoke('update_meme', { meme: { ...gif, tags: ['开心'] } })
```

```js
await invoke('list_categories')
await invoke('list_memes', { filter: { query: 'kx' } })
```

3. 复制原文件到剪贴板后，直接在微信或 QQ 粘贴，确认 GIF 动画及文件名。再次通过剪贴板导入应返回相同 ID、`deduplicated: true` 和增加后的 `useCount`。执行第二行前不要复制其他文字，可提前输入或从 Console 历史取回命令。

```js
await invoke('copy_meme_to_clipboard', { id: gif.id })
await invoke('import_meme_from_clipboard')
```

4. 执行 `await invoke('save_float_position', { x: 300, y: 200 })`，从托盘退出后重启，悬浮窗应恢复到该位置。改用超出桌面的坐标重启，应仍能看见整个悬浮窗。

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

本步已通过以下检查与调试版构建。未运行功能测试。

```bash
pnpm exec tsc --noEmit
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo check --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu -- -D warnings
cargo build --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
```

Rust 变更后重新编译并启动。需嵌入静态页面时，执行 `pnpm tauri build --no-bundle --target x86_64-pc-windows-gnu` 生成发布版。

## 目录与下一步

| 路径 | 用途 |
| --- | --- |
| `index.html`、`src/main.tsx`、`src/style.css` | React + Ant Design 占位页，按 #main、#float、#quick 分流 |
| `src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json` | 三窗、[本地图片访问范围](https://v2.tauri.app/security/asset-protocol/)、窗口及插件权限 |
| `src-tauri/src/main.rs`、`src-tauri/icons/icon.ico` | 桌面入口、[系统托盘](https://v2.tauri.app/learn/system-tray/)与图标 |
| `src-tauri/src/storage.rs`、`scan.rs` | JSON 原子写入、拼音索引、磁盘扫描、SHA-256 认领及同步事件 |
| `src-tauri/src/commands.rs`、`import.rs`、`clipboard.rs` | 分类与表情编辑、设置、三个导入渠道和 Windows CF_HDROP |
| [接口契约](docs/CONTRACT.md)、[TypeScript](src/types/contract.ts)、[Rust](src-tauri/src/contract.rs) | 存储、命令参数、返回值和事件载荷 |

Step 3 从 `src/main.tsx` 接入文件库界面。用 `list_categories` 获取名称和数量，用 `list_memes` 按分类和关键词筛选，用 `convertFileSrc(meme.filePath)` 预览。收到 `library:synced` 或 `category:changed` 后重取分类和表情。快捷面板和 AI 分别留到 Step 4、6。
