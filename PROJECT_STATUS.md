# 表情管家 · Step 7 / 8

2026-12-24 已接入主界面四个管理模块和悬浮窗 AI 分类。沿用 [Step 6 接口](docs/CONTRACT.md#step-6--ai) 与 Windows 调试版。本步只改前端及文档。

## 运行与验收

从托盘退出旧版，在 WSL2 项目根目录的两个终端分别运行以下命令。保留 exe 同目录的 `WebView2Loader.dll`。

```bash
pnpm dev
```

```bash
./src-tauri/target/x86_64-pc-windows-gnu/debug/memes-manager.exe
```

### 主界面

1. 打开「软件设置」，开启悬浮窗，将 AI 策略改为「仅保存不调用」并保存。在「表情库」多选导入 JPG、PNG、GIF 和 WebP，再试拖放和剪贴板导入。新图应出现在网格中，悬浮窗提示已保存，重复文件不新增。GIF 应播放，单击缩略图后可在聊天框粘贴原图。
2. 在「分类管理」新建分类，在表情卡片编辑标题、分类、标签和关键词。按分类、中文、拼音或关键词搜索，用「打开文件夹」核对原图路径和分类数量。重命名分类后再删除，图片应移入「未分类」。该默认分类不可改名或删除。用测试图片确认卡片删除会同时删除库内文件。
3. 展开悬浮球，在资源管理器的 `memes/` 下新增分类、移动、改名或移除图片。约 500 ms 防抖后检查两个窗口的图片和分类数量，再点「刷新目录」核对变化统计。文件监听范围是 `memes/`，直接编辑根目录 JSON 不会触发图片目录监听。
4. 在「快捷短语」创建一条固定文案和一组随机候选，检查标题、关键词、条数和示例。用快捷面板输入 `/` 加关键词，检查固定与随机选择，再编辑和删除短语。
5. 在「软件设置」录制两组快捷键并保存，检查新组合能唤起面板和收藏剪贴板。修改短语前缀、直发键、发送键、自动粘贴和延时，核对快捷面板。切换悬浮窗显隐，检查保存后立即生效。开机自启本步只核对 `settings.json` 中的 `autostart`。

### AI 分类联调

1. 在「软件设置」输入支持视觉和工具参数的 OpenAI 兼容服务地址、API Key 和 Model，先点「测试连接」。使用当前未保存的值，成功显示耗时，失败显示原因。测试连接只验证文本请求。填写分类提示词，选择「弹窗询问」并保存。
2. 向悬浮球拖入三张不同的新图，逐张尝试「AI 分类」「手动分类」「跳过」。查看缩略图、分类文件夹和主界面状态。手动分类应移动原图，跳过保留原分类。重复导入不再询问。
3. 选择「静默自动」并保存，分别试文件、剪贴板、图片链接导入。配置有效时由后端逐张识别，悬浮窗显示识别进度和归类结果，主界面的角标、标题、分类与关键词同步更新。目录扫描和去重命中不触发识别。
4. 选择「仅保存不调用」并保存，导入新图应只提示已保存。点击卡片「AI 识别」仍可手动分类。清空 API Key 并保存后再次手动识别，查看失败原因，核对文件位置不变，随后恢复配置。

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

本步通过 TypeScript 类型检查和 Vite 构建，已检查 1080×720 主界面空库静态截图。功能由用户在 Windows 验收。

```bash
pnpm exec tsc --noEmit
pnpm build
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
| `src/api/index.ts`、`src/library.ts` | 命令与事件封装、图库同步、AI 识别状态和导入反馈 |
| `src/MainWindow.tsx`、`src/MemeLibrary.tsx` | 后台导航、整窗拖放、表情筛选、编辑、复制、识别与删除 |
| `src/Management.tsx`、`src/SettingsForm.tsx` | 分类、短语、快捷键、面板行为和 AI 连接配置 |
| `src/FloatWindow.tsx`、`src/float.css` | 64×64 悬浮球、原生菜单、340×420 预览面板、分类询问和识别提示 |
| `src/QuickWindow.tsx`、`src/quick.css` | 680×460 快捷候选面板、输入法与键盘操作、窗口和设置事件 |
| `src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json` | 三窗、[本地图片访问范围](https://v2.tauri.app/security/asset-protocol/)、窗口及插件权限 |
| `src-tauri/src/main.rs`、`src-tauri/icons/icon.ico` | 桌面入口、[系统托盘](https://v2.tauri.app/learn/system-tray/)与图标 |
| `src-tauri/src/storage.rs`、`scan.rs` | JSON 原子写入、拼音索引、磁盘扫描、SHA-256 认领及同步事件 |
| `src-tauri/src/commands.rs`、`import.rs`、`clipboard.rs` | 分类与表情编辑、设置、三个导入渠道和 Windows CF_HDROP |
| `src-tauri/src/shortcuts.rs`、`phrases.rs`、`quick.rs` | 全局快捷键、短语读写和随机抽取、内存检索、隐藏与 SendInput |
| `src-tauri/src/ai.rs` | GIF 选帧、JPEG 缩放、OpenAI 兼容请求、分类移动与识别状态 |
| [接口契约](docs/CONTRACT.md)、[TypeScript](src/types/contract.ts)、[Rust](src-tauri/src/contract.rs) | 存储、命令参数、返回值和事件载荷 |

Step 8 完善系统托盘，联调开机自启插件，完成 Windows 打包与最终验收。
