# 表情管家接口契约

Step 2、4 已注册文件库、设置、短语与快捷面板命令。Step 6 接入 AI。Step 8 将窗口显隐和 Windows 登录自启接入设置保存流程。前端查 [contract.ts](../src/types/contract.ts) 的 `Commands[K]['args']`、`Commands[K]['result']` 和 `Events[K]`。Rust 存储类型见 [contract.rs](../src-tauri/src/contract.rs)。

## 存储与索引

```text
<dataDir>/
├── memes/
│   ├── 未分类/
│   └── <其他分类名>/
├── memes.json       MemeMeta[]
├── phrases.json     Phrase[]
└── settings.json    Settings
```

- 默认根目录为 Tauri `app_local_data_dir()`，即 `%LOCALAPPDATA%\com.memesmanager.desktop`。启动时读取该目录的 `settings.json`，由其中的绝对路径 `dataDir` 选择当前库。自定义库首次沿用该配置，之后读写库内的 `settings.json`。设置保存不搬迁库。
- 文件系统决定表情是否存在及其分类。只索引 `memes/<分类>/<原文件名>` 这一级图片，支持 JPG、JPEG、JFIF、PNG、APNG、GIF、WebP、BMP，目录扫描要求扩展名与内容匹配，忽略大小写。直接放到 `memes/` 的图片会移入「未分类」。分类是一级目录名 `category: string`，没有分类表或数字外键。启动时建立「未分类」，始终排第一，禁止改名或删除。
- 三个 JSON 文件均用 UTF-8。Rust 串行写入，在目标同目录写完整临时文件，刷新并关闭后原子 rename 替换目标。禁止先删旧文件。成功后再通知窗口。无数据库。
- `relPath` 相对 `dataDir`，统一使用正斜线，如 `memes/开心/笑.gif`。拖入、选择文件、直链和剪贴板原图均按文件头识别并解码验证，原始字节直接入库。后缀缺失或不匹配时只修正入库副本的后缀。手动改分类和 AI 分类都移动原文件，保留文件名。导入或移动时遇到重名依次追加 `_2`、`_3`，不覆盖。URL 取下载地址末段，无可用名称时使用 UUID。剪贴板中的图片数据以 `clipboard_<毫秒时间戳>` 命名，按格式补后缀。仅有位图时保存为静态 PNG。
- 启动、手动刷新和 500 ms 防抖监听共用扫描逻辑。先匹配路径与内容均未变的文件，再对余项按 SHA-256 唯一配对，移动或改名时保留 ID 和编辑、使用记录。同路径内容替换更新指纹，其余新增或移除。相同内容的多个文件各有一条记录。目录改名时同步更新其下所有相对路径。不存在的文件不靠 JSON 恢复。
- `Meme` 在 `MemeMeta` 顶层增加 `category, filePath, pinyin, initials` 四个字符串。绝对路径 `filePath` 供 `convertFileSrc(meme.filePath)` 预览。启动及编辑时根据标题、分类、文件名、标签、关键词与描述生成小写无声调全拼和首字母。这四个字段都不写入 JSON。短语搜索串也仅在内存生成。
- 启动时用 `asset_protocol_scope().allow_directory(data_dir.join("memes"), true)` 仅授权当前库的图片目录。

## 字段

Rust 结构体使用 `#[serde(rename_all = "camelCase")]`，命令名用 snake_case，参数键用 camelCase。ID 为 UUID 字符串，时间是 UTC RFC 3339 字符串。新记录 `createdAt = updatedAt`，`useCount = 0`，`useFrequency = 0`，`lastUsedAt = null`。可空字段显式传 `null`。

| 类型 | 字段与约定 |
| --- | --- |
| MemeMeta | `id, relPath, sha256, title, tags, keywords, description, aiStatus, aiError, useCount, useFrequency, lastUsedAt, createdAt, updatedAt`。哈希为 64 位小写十六进制串。标题默认取去扩展名的文件名，描述默认空串。标签和关键词都是字符串数组，默认空数组。 |
| AiStatus | 新建和开始识别均为 `pending`，识别开始时另发 `meme:ai-updated`。成功为 `done`，失败为 `failed`。本步不发 `running`。只有失败时 `aiError` 为错误字符串，其他状态为 null。 |
| Phrase | `id, title, keywords, variants, useCount, useFrequency, lastUsedAt, createdAt, updatedAt`。标题为字符串，关键词和候选文本为字符串数组。忽略纯空白候选，至少保留一条。每条短语独立记录本次运行中上次复制的文案，有其他内容可选时排除同文候选再随机抽取。 |
| PhraseResult | 在 `Phrase` 顶层增加 `variantCount: number` 和 `preview: string`，分别为候选条数和第一条文案，仅搜索返回。 |
| MemeEdit | 必填 `id, category, title, tags, keywords, description`，整组替换可编辑字段。 |
| PhraseEdit | 必填 `id, title, keywords, variants`，新增传 `id: null`，编辑传原 ID。 |
| AiConnection | `aiBaseUrl, aiApiKey, aiModel` 三个字符串，可测试未保存的输入。 |
| SyncReport | `{ added: number, updated: number, removed: number }`，均为表情条数，移动计入 updated。 |
| Category | `{ name: string, count: number }`，含空目录，未分类排第一。 |
| MemeSort | `smart`（智能排序，默认）、`recent`（最近使用）、`frequency`（使用频率）、`count`（使用次数）、`newest`（最新添加）。 |
| MemeFilter | `{ category?: string, query?: string, sort?: MemeSort }`。`sort` 默认 `smart`。`category` 按分类名精确匹配。`query` 忽略大小写，按空白分词，每个词都须命中文件名、标题、分类、标签、关键词或描述的原文、全拼或首字母之一。空查询或仅含空白时匹配全部。分类和查询同时传时取交集。 |
| ImportedMeme | 在 `Meme` 顶层增加 `deduplicated: boolean`。命中全库 SHA-256 时返回已有记录并标记 true，不复制或移动，不重复发导入事件。该标记不持久化。 |
| ImportReport | `{ imported: ImportedMeme[], failed: { path: string, error: string }[] }`，按输入顺序分别返回成功项和失败项。 |

### 使用记录与排序

表情和短语共用[频率计算与排序规则](../src-tauri/src/storage.rs)。`useCount` 是累计次数，`useFrequency: number` 是上次使用时保存的频率分值。查询时以同一时刻计算所有匹配项的有效频率，不回写文件。

- 有效频率 = 基线 × `2^(-间隔天数 / 14)`。间隔从 `lastUsedAt` 算到当前时刻，按秒折算为天，最小为 0。14 天后剩一半，28 天后剩四分之一。没有可解析的 `lastUsedAt` 时有效频率为 0。
- 旧记录缺少 `useFrequency` 时按 0 读入。分值大于 0 时以该值为基线，否则用原 `useCount` 作为基线，按同一规则衰减。
- 成功复制表情或短语、外部目标接收表情拖放时各记录一次。先将本次使用前的有效频率加 1 写入 `useFrequency`，再将 `useCount` 加 1 并更新 `lastUsedAt`。粘贴和发送不再计次。

先筛选再排序。下表各行从左到右依次比较，均为降序。仍相同时按 `createdAt` 降序、`id` 升序排列。

| MemeSort | 匹配项的排列规则 |
| --- | --- |
| `smart` | 从有 `lastUsedAt` 的匹配项中按 `recent` 取前 9 项，不足 9 项时全部取出。其余按 `frequency` 接在后面 |
| `recent` | 最近使用时间、有效频率、累计次数 |
| `frequency` | 有效频率、累计次数、最近使用时间 |
| `count` | 累计次数、有效频率、最近使用时间 |
| `newest` | 创建时间 |

### Settings 默认值

| 键 | 类型 | 默认值 |
| --- | --- | --- |
| quickHotkey / clipboardHotkey | string | `Alt+Space` / `Alt+Shift+C` |
| quickNoActivate | boolean | `true`，旧配置缺失时也开启「不抢占目标窗口焦点」 |
| phrasePrefix / instantSendKey | string | `/` / 单个反斜线 `\`，JSON 写作 `"\\"` |
| chatSendKey | `Enter` 或 `Ctrl+Enter` | `Enter` |
| autoPaste | boolean | true |
| pasteDelayMs / sendDelayMs | 非负整数，毫秒 | 80 / 100 |
| aiMode | `ask`、`auto`、`off` | `ask`，分别表示导入后询问、自动识别、关闭 |
| floatVisible | boolean | true |
| floatX / floatY | 有符号整数或 null，屏幕物理像素 | null / null，首次由系统定位 |
| autostart | boolean | false |
| dataDir | string | 上述默认根目录的绝对路径 |
| aiBaseUrl / aiApiKey / aiModel / aiPrompt | string | 均为空串 |

## Tauri Commands

参数列为 `invoke` 的第二个实参，`—` 表示省略。成功类型对应 Promise 解包值，`void` 对应 Rust `()`。命令错误用 `Result<T, String>` 拒绝，批量导入的单文件错误放在 `failed`。

### Step 2 · 文件库与设置

| 命令 | 参数 | 返回 | 行为 |
| --- | --- | --- | --- |
| list_categories | — | Category[] | 返回各目录及图片数量 |
| create_category | `{ name: string }` | string | 返回新目录名 |
| rename_category | `{ oldName: string, newName: string }` | void | 改目录名并更新索引 |
| delete_category | `{ name: string }` | void | 先将图片移入「未分类」再删目录。含未入库文件或子目录时拒绝删除 |
| list_memes | `{ filter?: MemeFilter }` | Meme[] | 在分类和查询的匹配项中按 `filter.sort` 排序，返回全部匹配项。省略 `filter` 时按 `smart` 返回全库 |
| rescan_library | — | SyncReport | 重新比对磁盘 |
| attach_drop_target | — | void | Rust 返回 `Result<(), String>`。从调用窗口取标签，仅处理 `main` 和 `float`。重复调用仅补挂新 HWND |
| import_meme_files | `{ paths: string[], category?: string }` | ImportReport | 绝对路径，逐项导入 |
| import_meme_url | `{ url: string, category?: string }` | ImportedMeme | 下载 HTTP/HTTPS 图片 |
| import_meme_from_clipboard | `{ category?: string }` | ImportedMeme | 依次尝试 GIF、WebP、APNG 原始数据，CF_HDROP 首张有效图片，PNG、JPEG、BMP 原始数据，位图，图片链接 |
| update_meme | `{ meme: MemeEdit }` | Meme | 分类变动时移动文件 |
| delete_meme | `{ id: string }` | void | 删除文件和索引项 |
| copy_meme_to_clipboard | `{ id: string }` | void | 用 CF_HDROP 复制原文件绝对路径并计次 |
| start_meme_drag | `{ id: string }` | boolean | Rust 返回 `Result<bool, String>`。Windows 目标接收原文件后返回 `true`。取消、无有效目标或已有拖出任务时返回 `false` |
| open_main_window | — | void | Rust 返回 `Result<(), String>`。显示主窗口 `main`，取消最小化并聚焦 |
| get_settings | — | Settings | 完整配置 |
| update_settings | `{ settings: Settings }` | Settings | 保留后端当前路径和悬浮坐标，同步全局快捷键、悬浮窗显隐和 Windows 开机自启，返回保存结果 |
| drag_float_window | — | void | 悬浮窗启动 Windows 原生拖动，鼠标主键松开后返回 |
| set_float_bounds | `{ x: number, y: number, width: number, height: number }` | void | 以屏幕物理像素同时调整悬浮窗位置与尺寸，保持当前焦点 |
| save_float_position | `{ x: number, y: number }` | void | 拖动结束或托盘重置后，仅保存完整悬浮球的工作区内坐标 floatX、floatY。把手和预览共用该定位点，重启时按工作区恢复 |
| open_data_dir | — | void | 用资源管理器打开当前库 |

启动时 Rust 按当前库的 `autostart` 注册当前 exe 或移除 Windows 登录启动项，按 `floatVisible` 恢复悬浮窗。保存时自启开关变更由 Rust 调用 `tauri-plugin-autostart`，插件失败时返回错误。托盘切换悬浮窗和关闭悬浮窗复用设置保存流程。主窗关闭时隐藏，托盘「退出应用」结束进程。

Windows 启动时自动挂载主窗，悬浮窗在启动、设置或托盘操作使其显示后挂载。Rust 关闭 WebView2 外部拖放，注册顶层窗口及子窗口的 OLE 目标，销毁时撤销。前端可在窗口就绪后调用 `attach_drop_target` 补挂。拖入已由 Rust 保存，前端收到事件后无需再调用导入命令。

松手时依次读取本地路径、虚拟文件流、原始图片（GIF、WebP、APNG 优先，再取 PNG、JPEG、DIB）、网页图片或链接。内存图片以 `drop_<毫秒时间戳>` 命名，DIB 补 BMP 文件头。后台按路径、Base64 图片数据或 HTTP(S) 地址导入，网页下载带浏览器 User-Agent，有可用的 `SourceURL` 时发送 Referer。沿用内容去重、后缀修正与 AI 设置。

三个导入命令省略 `category` 时使用「未分类」。指定分类须为已有一级目录。

悬浮窗展开面板在鼠标左键按住并开始拖出图片时调用 `start_meme_drag`，等待拖放结束。Windows Shell 以复制方式提供原文件，保留 GIF 动画。首帧缩略图最大 96×96，预览失败仍可拖出。拖回主窗或悬浮窗时拒绝导入。仅当目标接收拖放时，后端按上述规则更新使用记录并广播 `meme:updated`。返回值只表示目标接收拖放，聊天消息是否发送由目标应用决定。

### Step 4 · 短语与快捷面板

| 命令 | 参数 | 返回 |
| --- | --- | --- |
| list_phrases | — | Phrase[] |
| upsert_phrase | `{ phrase: PhraseEdit }` | Phrase |
| delete_phrase | `{ id: string }` | void |
| search_memes | `{ query: string, limit?: number }` | Meme[] |
| search_phrases | `{ query: string, limit?: number }` | PhraseResult[] |
| execute_quick_meme | `{ id: string, instantSend: boolean }` | void |
| execute_quick_phrase | `{ id: string, instantSend: boolean }` | void |
| reload_global_shortcuts | — | void |
| hide_quick_window | — | void |
| focus_quick_window | — | void |

- 启动时注册两组快捷键。`quickHotkey` 切换鼠标所在屏幕的置顶面板，打开时定向发送 `quick:open`，初始模式为 `meme`。`clipboardHotkey` 复用剪贴板导入与去重规则。`update_settings` 修改快捷键时立即生效，注册失败保留原组合和设置。`reload_global_shortcuts` 从当前库的 `settings.json` 重读两个快捷键。
- `search_memes` 和 `search_phrases` 统一按 `smart` 排序。省略 `limit` 返回全部匹配项，传正整数时取排序后的前 `limit` 项。前端去掉短语前缀后传 `query`，直发键只触发执行。表情沿用 `MemeFilter.query` 的匹配规则，短语按相同规则检索标题、关键词和所有候选文案。
- 快捷面板不传 `limit`，表情三列、短语单列滚动展示。仅前 9 项有编号，超过 9 项时在第 9、10 项之间显示「按使用频率排序」提示，提示不占索引。空查询或仅有短语前缀时用 `1–9`，有查询词时用 `Alt+1–9`。表情左右移一项、上下移三项，短语上下移一项，选中项随方向键滚入可视区。

#### Windows 焦点与输入

- `quickNoActivate = true` 时用 `WS_EX_NOACTIVATE` 和 `SWP_NOACTIVATE` 置顶显示，窗口及子窗口响应 `WM_MOUSEACTIVATE` 时返回 `MA_NOACTIVATE`。原窗口保留焦点，面板可滚动、点击，可直接敲全拼或首字母。
- 仅在无焦点面板可见期间安装临时低级键盘、鼠标钩子（`WH_KEYBOARD_LL`、`WH_MOUSE_LL`）。键盘钩子按序转发字母、数字、空格、标点、退格、方向键、Enter 和 Alt 数字速选，放行 Ctrl、Win 组合及注入按键。Esc 直接收起，Alt+Tab 收起并放行。鼠标钩子检测面板外的左、中、右键按下并收起，不拦截鼠标事件。
- 点「输入法」调用 `focus_quick_window`，仅对当前无焦点面板生效。卸载钩子、恢复窗口激活并聚焦搜索框，保留查询和原粘贴目标，不修改设置。关闭开关后下次直接聚焦打开。聚焦模式使用输入框键盘事件，组词时不速选，失焦时收起。
- `hide_quick_window`、再次按快捷键或执行候选都会收起面板。收起时卸载钩子并发送 `quick:close`，窗口销毁也清理钩子。全局快捷键打开时记录原前台窗口，聚焦模式收起时尝试恢复该窗口。托盘打开时以收起后 Windows 选定的前台窗口为目标。
- 点击、速选或 Enter 执行普通选择，直发键或 Shift+Enter 传 `instantSend: true`。执行命令先复制原文件或 Unicode 文案，更新使用记录和 `updatedAt` 并原子保存，再等主线程收起面板。`autoPaste` 或 `instantSend` 为真时等待 `pasteDelayMs`，释放修饰键并模拟 Ctrl+V。仅直发时再等待 `sendDelayMs`，触发 `chatSendKey`。每次等待后若面板已重开或目标不在前台，停止后续模拟按键。

### Step 6 · AI

| 命令 | 参数 | 返回 | 行为 |
| --- | --- | --- | --- |
| classify_meme_with_ai | `{ id: string }` | Meme | 使用已保存配置单轮识别，必要时创建分类并移动，返回更新后的记录 |
| list_ai_models | `{ aiBaseUrl: string, aiApiKey: string }` | string[] | GET 同一服务的 `/models`，按 `has_more` 和 `last_id` 翻页，返回排序去重的模型 ID，不筛选能力 |
| test_ai_image | `{ connection: AiConnection, prompt: string, path: string }` | AiImageTest | 使用当前表单配置和库中分类识别本地图片，不保存设置、不写库、不移动原图 |
| test_ai_connection | `{ connection: AiConnection }` | `{ elapsedMs: number, message: string }` | 用表单值发送最小文本请求，不保存设置。请求失败时拒绝并返回含耗时的错误字符串 |

- 获取模型使用表单中的服务地址和密钥，首次聚焦模型框时请求，可手动刷新或输入模型名。地址或密钥变化后清空候选，保留模型名。只在保存设置时写入所选模型。
- 图片测试成功返回 `model`、`elapsedMs`、`preview`（发送的 JPEG 数据 URL `url`、实际帧数 `frameCount`、列数 `columns`）及 `classification`（`title`、`category`、`tags`、`keywordsEn`、`description`）。只展示模型返回的分类建议。
- 表情分类、图片测试和连接测试需要非空的 `aiBaseUrl`、`aiApiKey`、`aiModel`。服务地址可填到 `/v1` 或 `/v1/chat/completions`，允许末尾斜杠。连接测试仅验证文本接口、鉴权和模型名。
- 识别发送一张 JPEG 预览、现有分类名和 `aiPrompt`。静图最长边 768 px。GIF 按每帧停留时长采样，零延时按 100 ms 计。初始间隔 100 ms，超过 30 个时间间隔时将间隔加倍并重新筛选。保留有效首尾，跳过近空白及连续相同的采样画面。多帧按行拼成最长边 1536 px 以内的图片，提示词注明实际帧数、每行列数和阅读顺序。原文件不变。
- 优先读取 `classify_meme` 的工具参数，也接受 `message.content` 中的 JSON 或 Markdown 代码块。端点需能接受含工具和图片的请求，拒绝工具参数时直接报错，不发第二轮。
- 分类名移除 Windows 非法字符，空名和设备保留名归入「未分类」。同名不同内容按序加后缀，同名同内容保留两条记录并报告冲突。成功时合并中文标签和英文搜索词到 `keywords`，通过 `relPath` 派生 `category`，重建搜索串并发出 `meme:updated` 和 `meme:ai-updated`。
- 文件、URL 和剪贴板导入提交后，仅 `aiMode = auto` 且配置完整时在后台按批次逐张识别新增项。去重命中、目录扫描和手动刷新都不会触发识别。

## Tauri Events

表中类型直接对应 `event.payload`。数据事件广播给三个窗口，变更以提交后的快照为准。面板指令定向发给对应窗口。

| 事件 | Payload | 时机与接收方 |
| --- | --- | --- |
| drag:hover | `{ active: boolean }` | 仅发给拖入的窗口。支持的格式进入时为 true，离开或松手开始读取时为 false。自身拖出时不触发 |
| drag:result | ImportReport | 仅发给拖入的窗口，后台导入结束后每批一次。payload 直接包含 `imported` 和 `failed`，去重命中在 `imported` 中标记 `deduplicated: true` |
| meme:imported | Meme | 每实际新增一张，载荷不含 deduplicated |
| meme:updated | Meme | 编辑、移动或使用计数变化 |
| meme:deleted | `{ id: string }` | 删除成功 |
| meme:ai-updated | Meme | 识别开始、完成或失败，失败也发布原因 |
| category:changed | string[] | 分类增删改后的全量名称，改名后重新获取表情列表 |
| phrase:changed | Phrase[] | 短语增删改或使用后全量快照 |
| library:synced | SyncReport | 手动刷新或监听发现实际变化后重新获取分类与表情列表。仅空目录变化时计数均为零 |
| settings:changed | Settings | 设置、托盘显隐或坐标保存后广播 |
| quick:open | `{ mode: 'meme' \| 'phrase', noActivate: boolean }` | 发给 quick，按模式重置搜索，仅在 `noActivate = false` 时聚焦输入框 |
| quick:close | `null` | 面板收起后发给 quick，结束本次展示并清空候选 |
| quick:key | `{ key: string, code: string, alt: boolean, shift: boolean }` | 无焦点模式下按序发给 quick，供搜索、导航、速选与执行使用 |
| float:reset | `null` | 托盘「重置悬浮窗位置」先显示悬浮窗，再通知 float 收起预览、移至主屏右侧中间并保存 |
| float:toggle | `{ visible: boolean }` | Rust 改变可见性后发给 float，隐藏时收起预览 |
