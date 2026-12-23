# 表情管家 · Step 1 / 8

2026-12-23 在 WSL2 交叉编译通过，已生成 Windows x64 调试版和发布版。窗口和托盘行为待用户在 Windows 验收。后端尚未注册业务命令，未创建数据目录。

## 运行与验收

本机在项目根目录的 WSL2 终端运行已构建的发布版，无需启动 Vite。

```bash
./src-tauri/target/x86_64-pc-windows-gnu/release/memes-manager.exe
```

也可解压交付包，在 Windows 双击 `memes-manager.exe`。保持同目录的 `WebView2Loader.dll` 与程序一起移动。静态检查 PE 导入表确认了这项依赖。

1. 主窗居中、可缩放，显示「主界面」和「Tauri 已连接 · v0.1.0」。蓝色悬浮球可拖动，快捷面板默认隐藏。
2. 最小化主窗，左击托盘笑脸恢复主窗。关闭主窗后，右击托盘选「打开主界面」应重建主窗。关闭改为隐藏留到后续。
3. 右击托盘选「退出」，所有窗口和托盘图标应消失。

## 实测环境

| 环境 | 结果 |
| --- | --- |
| WSL2 | Ubuntu 26.04.1 LTS x86_64，内核 6.18.58.1-microsoft-standard-WSL2，WSLInterop 已启用 |
| Rust | rustc / cargo 1.100.0，已安装 x86_64-pc-windows-gnu。未安装 cargo-xwin |
| MinGW-w64 | 原先缺失，本步安装 gcc-mingw-w64-x86-64-posix，实测 GCC 13-posix、windres 2.45.90.20260125 |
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

以下静态检查和构建均已通过。最后一条自动执行 `pnpm build` 并嵌入 dist，生成上面的发布版，无需另做安装器。

```bash
pnpm exec tsc --noEmit
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo check --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
cargo build --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
pnpm tauri build --no-bundle --target x86_64-pc-windows-gnu
```

开发时在终端一执行 `pnpm dev`，保留 Vite 运行在 `http://127.0.0.1:1420`。终端二执行上述 `cargo build` 后运行调试版。前端支持热更新，Rust 变更需重新编译和启动。这里只验证到编译阶段。

```bash
./src-tauri/target/x86_64-pc-windows-gnu/debug/memes-manager.exe
```

## 目录与下一步

| 路径 | 用途 |
| --- | --- |
| `index.html`、`src/main.tsx`、`src/style.css` | React + Ant Design 占位页，按 #main、#float、#quick 分流 |
| `src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json` | 三窗、[本地图片访问范围](https://v2.tauri.app/security/asset-protocol/)、窗口及插件权限 |
| `src-tauri/src/main.rs`、`src-tauri/icons/icon.ico` | 桌面入口、[系统托盘](https://v2.tauri.app/learn/system-tray/)与图标 |
| [接口契约](docs/CONTRACT.md)、[TypeScript](src/types/contract.ts)、[Rust](src-tauri/src/contract.rs) | 存储结构、27 个命令和 10 个事件的约定，Rust 已定义存储和表情返回类型 |

Step 2 先按契约创建默认目录、原子写入 JSON、启动扫描构建索引，再从 `src-tauri/src/main.rs` 接入 Step 2 的 16 个命令及相应事件。快捷面板逻辑与 AI 分别留到 Step 4、Step 6。
