# 表情管家 · Step 8 / 8

2026-12-24 · Windows x64 发布版。功能验收由用户在 Windows 桌面完成。接口和默认值见 [接口契约](docs/CONTRACT.md)，各步记录见 [实施历史](docs/PROJECT_HISTORY.md)。

## 运行与验收

从系统托盘退出旧版。把 `memes-manager-step8-windows-x64.zip` 解压到 Windows 本地固定目录，保留同目录的 `memes-manager.exe` 和 `WebView2Loader.dll`，双击 exe。运行需要 WebView2 Runtime，发布版已内嵌前端，无需启动 Vite。开机自启使用当前 exe 的路径。

### Windows 端到端验收

1. **拖拽与剪贴板入库**　在「软件设置」打开悬浮窗和自动粘贴，AI 选择「仅保存不调用」，保存。向悬浮球和主窗分别拖入 JPG、PNG、GIF、WebP，复制另一张图片文件或截图后按 `Alt+Shift+C`。两处图库应同步显示新图，GIF 可播放。再导入相同文件，数量不增加。复制图片直链后也可用「从剪贴板导入」。
2. **目录同步与指纹认领**　托盘右键点「打开表情目录」，直接放入一张内容唯一的新图，约 500 ms 防抖后应归入「未分类」。在主窗为它编辑标题和标签，点缩略图复制一次。在「打开文件夹」所示根目录的 `memes.json` 记下它的 `id`、`sha256` 和 `useCount`。在资源管理器新建一级目录「开心」，把原图移进去并改名。主窗和展开的悬浮窗应更新分类及计数，只有路径和更新时间变化，原 ID、指纹、编辑信息和计次保留。同步完成后点「刷新目录」，应显示新增、更新、移除均为零。
3. **AI 归类**　在「软件设置」填写支持视觉和工具调用的 OpenAI 兼容 Base URL、API Key、Model，点「测试连接」检查文本接口。选择「静默自动」并保存，拖入全新图片。核对识别进度、标题、标签、关键词和分类，并在资源管理器确认原图已移至对应目录。重复导入或目录扫描不触发识别。再选「弹窗询问」保存，拖入新图分别试「AI 分类」「手动分类」「跳过」。
4. **搜索与随机短语**　在「快捷短语」添加一条固定文案和一组包含两条不同候选的短语。将光标放在微信或 QQ 测试会话的输入框，按 `Alt+Space`，用中文、拼音、首字母搜索图片。输入框清空后输入 `/` 加关键词搜索短语。连续选择同一随机短语时，在本次运行中相邻两次应得到不同文案。
5. **速选、粘贴和直发**　空查询或只有 `/` 时按 `1–9`，有搜索词时按 `Alt+1–9`，选已有编号。面板应隐藏，原输入框得到图片原文件或短语，等待手动发送。用方向键选中后按 `\` 直发，应按设定的 Enter 或 Ctrl+Enter 发送。按 Esc 或再按快捷键应返回原窗口，点击其他窗口应收起面板并保留新焦点。检查输入法组词时数字不误选。
6. **主窗管理**　新建、重命名和删除测试分类，检查删除分类后图片移入「未分类」。编辑表情，按关键词筛选，手动 AI 识别，删除测试图片并核对文件已移除。编辑、删除短语。录制两组新快捷键并保存，检查立即生效，按需恢复默认组合。
7. **托盘与驻留**　关闭主窗，确认后台仍响应快捷键、拖入图片和目录变化。单击、双击托盘图标或选「打开主界面」，主窗应恢复并获得焦点。右键逐项试「显示/隐藏悬浮窗」「打开快捷面板」「从剪贴板导入」「打开表情目录」。检查两个辅助窗口无任务栏按钮、透明区无白边。托盘切换悬浮窗后核对设置开关，隐藏后从「退出应用」退出并重开，悬浮窗应保持隐藏。重新显示、拖动并重启，应恢复位置。
8. **开机自启和退出**　开启「开机自启」并保存，在 Windows 任务管理器「启动应用」核对启用状态。托盘「退出应用」后确认进程结束、快捷键释放。注销并重新登录，应用应自动启动。关闭开关并保存，退出后再次登录，应用应不再自启。

## 功能与存储

| 入口 | 功能 |
| --- | --- |
| 主界面 | 表情库、分类管理、快捷短语、软件设置，支持多选导入、编辑、筛选、复制和手动识别 |
| 悬浮窗 | 拖动定位、拖放和剪贴板入库、分类预览、导入后询问、静默自动分类或仅保存 |
| 快捷面板 | 两组可修改的全局快捷键、表情和短语搜索、最多九项候选、随机抽取、自动粘贴与直发 |
| 系统托盘 | 主窗关闭后驻留，控制三个窗口、剪贴板导入、打开图片目录、退出应用。启动时按保存的设置应用悬浮窗显隐和 Windows 登录自启 |

默认根目录为 `%LOCALAPPDATA%\com.memesmanager.desktop`。主窗「打开文件夹」和设置「打开目录」进入当前库根目录，托盘「打开表情目录」直接进入其下的 `memes\`。启动时由默认目录 `settings.json` 的绝对路径 `dataDir` 指定当前库，切换路径不搬迁文件。

| 相对路径 | 内容 |
| --- | --- |
| `memes\<分类>\<文件名>` | 原图。只索引一级分类，直接放入 `memes\` 的图片移入「未分类」。导入按内容去重，手动或 AI 改分类会移动原图 |
| `memes.json` | ID、相对路径、SHA-256、标题、标签、关键词、描述、识别状态、时间和使用记录 |
| `phrases.json` | 短语标题、关键词、候选文案和使用记录 |
| `settings.json` | 数据目录、快捷键、粘贴与发送、悬浮窗、开机自启、AI 连接与提示词 |

三个 UTF-8 JSON 在库根目录原子替换。仅递归监听 `memes\`，内部图片移动引发的复扫在内容和目录不变时不重写索引、不重复广播。全拼、首字母和排序索引只存在内存中。

## 构建与打包

在 WSL2 项目根目录执行。构建环境使用 Rust 1.100.0、MinGW-w64 GCC 13-posix、Node 24.24.0 和 pnpm 12.16.1。首次准备 Windows GNU 目标和依赖。

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64-posix
pnpm install --frozen-lockfile
```

静态检查与独立前端构建。

```bash
pnpm exec tsc --noEmit
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu -- -D warnings
```

生成 Windows x64 发布版时，Tauri 的 `beforeBuildCommand` 会自动执行 `pnpm build`。以下命令生成免安装程序和便携压缩包。

```bash
pnpm tauri build --no-bundle --target x86_64-pc-windows-gnu
cd src-tauri/target/x86_64-pc-windows-gnu/release
python3 -m zipfile -c memes-manager-step8-windows-x64.zip memes-manager.exe WebView2Loader.dll
```

产物目录为 `src-tauri/target/x86_64-pc-windows-gnu/release/`，前端输出在 `dist/`。发布时保留 exe 和 DLL 两个文件。无需安装 Windows Rust。

本步已通过 TypeScript 类型检查、Vite 生产构建、Rust 格式检查、Windows GNU Clippy（警告视作错误）和 Tauri release 链接。已检查生成的窗口权限、前端资源引用、PE 架构、DLL 依赖与 ZIP 完整性。前端没有线上 CDN 资源引用。未运行应用或行为测试。
