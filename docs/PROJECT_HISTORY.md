# 实施与验收记录

## 2026-12-23 · Step 1

建立 Tauri v2 三窗、托盘和文件存储契约。WSL2 补装 MinGW 后，TypeScript、Vite、Rust Windows GNU 检查及调试版和发布版构建通过。Windows 窗口和托盘待用户按 [验收步骤](../PROJECT_STATUS.md#运行与验收) 确认。

## 2026-12-23 · Step 2

注册 16 个文件库与设置命令。一级目录决定分类，JSON 原子保存元数据，防抖重扫通过 SHA-256 认领改名或移动的表情。本地文件、URL 和剪贴板导入共用去重逻辑，Windows 通过 CF_HDROP 复制原文件。同步更新分类计数、筛选和导入结果契约。Windows GNU 检查、Clippy、调试版构建及 TypeScript 检查通过，目录同步和微信、QQ 粘贴待用户按 [调试版验收步骤](../PROJECT_STATUS.md#运行与验收) 确认。

## 2026-12-23 · Step 3

按契约封装 Tauri 命令和事件，接入悬浮球、右键菜单、拖放和剪贴板导入、分类预览、目录同步及原文件复制。Windows 保留原生文件拖放，未收到 HTML5 事件时可从剪贴板导入图片链接。TypeScript、Vite 和 Windows x64 发布版构建通过，已检查悬浮球和空面板静态截图。拖放、目录同步及聊天软件动图粘贴待用户按[验收步骤](../PROJECT_STATUS.md#运行与验收)确认。

## 2026-12-23 · Step 4

注册 9 个快捷面板与短语命令，支持全局快捷键热更新、内存分词及拼音检索、随机短语、Windows 原文件或 Unicode 文本粘贴与直发。搜索默认取 9 条，短语结果增加变体数与首条预览。TypeScript、Rust 格式、Windows GNU 检查、Clippy 和调试版构建通过。快捷键、焦点恢复、聊天软件粘贴与发送由用户按[调试版验收步骤](../PROJECT_STATUS.md#运行与验收)确认。

## 2026-12-23 · Step 5

接入 `#quick` 和 9 个强类型命令，支持本地 GIF 九宫格、随机短语预览、数字和方向键选择、粘贴与直发。输入法组词时暂停快捷操作，防抖期间的选择只作用于当前搜索。TypeScript 检查和 Vite 构建通过，Windows 微信、QQ 中的焦点、粘贴和发送由用户按[验收步骤](../PROJECT_STATUS.md#运行与验收)确认。

## 2026-12-24 · Step 6

接入单轮 AI 识别、未保存配置的连接测试及三个入库渠道的后台自动分类。连接测试保留 `connection` 入参，成功返回 `elapsedMs` 和 `message`。Rust 格式、Windows GNU 检查、Clippy、调试版构建和 TypeScript 类型检查通过。模型响应、文件移动及搜索由用户按[调试版验收步骤](../PROJECT_STATUS.md#运行与验收)确认。

## 2026-12-24 · Step 7

接入 Ant Design 中文管理后台，支持表情库、分类、快捷短语与软件设置。主界面和悬浮窗共用图库事件订阅，按 AI 事件区分普通入库和正在识别。悬浮窗支持逐张询问、手动归类、跳过和后台识别结果提示。TypeScript 检查和 Vite 构建通过，已检查桌面空库静态截图。Windows 与 AI 联调由用户按[验收步骤](../PROJECT_STATUS.md#运行与验收)确认。

## 2026-12-24 · Step 8

补齐托盘六项菜单和左键唤起，由 Rust 处理主窗关闭驻留、悬浮窗显隐、快捷面板失焦及原窗口焦点恢复。接入 Windows 开机自启，快捷候选跟随图库和短语更新。TypeScript、Vite、Rust 格式、Windows GNU Clippy、Tauri 发布构建和 ZIP 完整性检查通过。已生成含 exe 与 WebView2Loader.dll 的 Windows x64 便携包。功能由用户按 [Windows 端到端验收指南](../PROJECT_STATUS.md#运行与验收) 确认。

## 2026-12-24 · 悬浮窗贴边收起

拖动松手后按鼠标所在屏幕的工作区吸附或修正位置，只保存完整悬浮球坐标。左右把手支持悬停和拖图唤出，托盘可重置到主屏。TypeScript、Vite、Rust 格式、Windows GNU Clippy、Tauri 发布构建和 ZIP 完整性检查通过，已看桌面静态预览。Windows 交互由用户按[悬浮窗贴边验收](../PROJECT_STATUS.md#悬浮窗贴边验收)确认。

## 2026-12-24 · 聊天表情原图导入

拖入、选择文件、直链和剪贴板原图按内容识别，入库时修正缺失或错误的后缀，增加 JFIF、APNG、BMP。剪贴板优先读取 GIF、WebP 和 APNG 数据。TypeScript、Vite、Rust 格式、Windows GNU Clippy、Tauri 发布构建和 ZIP 完整性检查通过。微信、QQ 拖入与复制由用户按[聊天表情原图导入验收](../PROJECT_STATUS.md#聊天表情原图导入验收)确认。

## 2026-12-24 · GIF 时间采样与拼图

手动和自动分类共用 GIF 播放时间采样，长动画动态调整间隔。多帧合成一张 JPEG 并附阅读顺序与动作识别提示。Windows GNU Clippy 通过，分类效果由用户按[动图识别验收](../PROJECT_STATUS.md#ai-动图识别验收)确认。

## 2026-12-24 · 自动获取 AI 模型列表

首次聚焦模型框时获取当前服务的模型列表，支持搜索、刷新和手动输入。用户自行选择支持视觉及工具调用的模型。TypeScript、Rust 格式和 Windows GNU Clippy 通过，服务联调由用户按[模型列表验收](../PROJECT_STATUS.md#ai-模型列表验收)确认。

## 2026-12-24 · AI 图片识别测试

「软件设置」可用当前表单配置选择本地图片测试，成功后显示实际发送的预览、采样帧数、模型、耗时和分类建议，不写库。TypeScript、Vite、Rust 格式、Windows GNU Clippy、Tauri 发布构建和便携包完整性检查通过。已用 Chromium 复核 1080×720 设置页静态布局，功能由用户按[图片测试验收](../PROJECT_STATUS.md#ai-图片测试验收)确认。

## 2026-12-24 · Windows 主窗与悬浮窗原生拖入

主窗启动和悬浮窗显示后注册 OLE 拖入目标，松手时同步取出路径、虚拟文件内容、内存图片或链接，后台复用原有导入与 AI 流程。新增 `attach_drop_target`、`drag:hover` 和 `drag:result`，前端接线留到下一步。Rust 格式、Windows GNU Clippy、TypeScript、Vite、Windows 发布构建及便携包完整性检查通过。实际拖入由用户按[原生拖入验收](../PROJECT_STATUS.md#windows-原生拖入验收)确认。

## 2026-12-24 · 主窗与悬浮窗接入原生拖入事件

两窗挂载和悬浮窗重新显示时补挂拖入目标。前端用 `drag:hover` 控制贴边展开和高亮，用 `drag:result` 提示批次结果，移除 WebView 和 HTML5 拖入处理。新增图片仍由 `meme:imported` 触发图库刷新和原有提示。TypeScript、Vite、Windows 发布构建及便携包完整性检查通过。功能由用户按[原生拖入验收](../PROJECT_STATUS.md#windows-原生拖入验收)确认。

## 2026-12-24 · Windows 原生拖出与打开主界面命令

`start_meme_drag` 在主线程通过 Shell 拖出原文件，附加首帧缩略图，拒绝重入和回落导入。目标接收后更新使用记录并广播 `meme:updated`。`open_main_window` 复用托盘的主窗恢复逻辑。Rust 格式、Windows GNU Clippy、TypeScript 和 Vite 构建通过，步骤 4 接入悬浮窗后由用户验收。

## 2026-12-24 · 悬浮窗拖出发送、主界面入口与自动收起

展开面板保留单击复制，按住左键移动至少 5px 时拖出原图。目标接收或拖放结束时已失焦则收起，取消后仍有焦点则保持展开。顶部「主界面」与右键菜单共用 `open_main_window`。展开后主动聚焦，失焦收起时跳过前 150ms、拖出过程和手动分类下拉框。Esc 可收起面板，独立询问和提示保留原有行为。

TypeScript、Vite、Rust 格式、Windows GNU Clippy 和 Tauri 发布构建通过。已用 Chromium 核对 340×420 静态布局，重新打包 `memes-manager-ai-windows-x64.zip` 并逐字节核对 exe 和 DLL。Windows 功能由用户按[悬浮窗展开面板验收](../PROJECT_STATUS.md#悬浮窗展开面板验收)和[原生拖入验收](../PROJECT_STATUS.md#windows-原生拖入验收)确认。

## 2026-12-24 · 悬浮窗多图重叠修复与全库搜索

展开面板放大至 480×560 逻辑像素，按显示器工作区限制尺寸和位置。五列网格按卡片内容确定行高，避免多图时行高被压缩至零。卡片增加浅边框，分类栏保留滚轮横滚，网格使用无箭头细滚动条。移除顶栏收起按钮，保留失焦、打开主界面、拖出成功和托盘操作时自动收起。

展开后聚焦搜索框，复用 `list_memes` 跨库匹配中英文、全拼、首字母及多个词。分类按命中数显示，可在结果内继续筛选。搜索结果独立于全库订阅，未命中的新图仍可触发 AI 询问。输入法组词时忽略 Esc，平时先清空搜索，再收起面板。

Chromium 在 480×560 下静态核对 100 张和 215 张模拟图片，分别为 20 行和 43 行。卡片均为 83×83，间距 7px，网格可视高度 390px，内容高度分别为 1793px 和 3863px，均与末行底边一致。TypeScript、Vite、Rust 格式、Windows GNU Clippy 和 Tauri 发布构建通过。便携包完整性检查通过，仅含与构建产物逐字节一致的 exe 和 DLL。Windows 交互由用户按[悬浮窗展开面板验收](../PROJECT_STATUS.md#悬浮窗展开面板验收)确认。
