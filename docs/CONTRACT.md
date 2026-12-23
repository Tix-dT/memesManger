# 表情管家接口契约

Step 1 固定数据和 IPC 格式。Step 2、4、6 按下表注册命令。前端查 [contract.ts](../src/types/contract.ts) 的 `Commands[K]['args']`、`Commands[K]['result']` 和 `Events[K]`。Rust 存储类型见 [contract.rs](../src-tauri/src/contract.rs)。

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

- 默认根目录为 Tauri `app_local_data_dir()`，即 `%LOCALAPPDATA%\com.memesmanager.desktop`。Step 2 由后端解析并返回绝对路径 `dataDir`。设置保存不搬迁库。
- 文件系统决定表情是否存在及其分类。只读 `memes/<分类>/<原文件名>` 这一级图片，支持 JPG、JPEG、PNG、GIF，扩展名忽略大小写。分类是一级目录名 `category: string`，没有分类表或数字外键。启动时建立「未分类」，始终排第一，禁止改名或删除。
- 三个 JSON 文件均用 UTF-8。Rust 串行写入，在目标同目录写完整临时文件，刷新并关闭后原子 rename 替换目标。禁止先删旧文件。成功后再通知窗口。无数据库。
- `relPath` 相对 `dataDir`，统一使用正斜线，如 `memes/开心/笑.gif`。本地导入复制原文件。手动改分类和 AI 分类都移动原文件，保留文件名。目标重名时报错，不覆盖。无可用文件名的 URL 或剪贴板图片按 UUID 和实际扩展名命名。
- 启动与手动扫描按相对路径匹配。路径变化时，对未匹配项按 SHA-256 唯一配对并保留 ID。其余新增或移除。相同内容的多个文件各有一条记录。目录改名时同步更新其下所有相对路径。不存在的文件不靠 JSON 恢复。
- `Meme` 在 `MemeMeta` 顶层增加 `category, filePath, pinyin, initials` 四个字符串。绝对路径 `filePath` 供 `convertFileSrc(meme.filePath)` 预览。启动及编辑时根据标题、分类、文件名、标签、关键词与描述生成小写无声调全拼和首字母。这四个字段都不写入 JSON。短语搜索串也仅在内存生成。
- 默认预览范围为 `$APPLOCALDATA/memes/**`。若后续支持自选根目录，在后端切换库时用 `asset_protocol_scope().allow_directory(data_dir.join("memes"), true)` 授权实际图片目录。

## 字段

Rust 结构体使用 `#[serde(rename_all = "camelCase")]`，命令名用 snake_case，参数键用 camelCase。ID 为 UUID 字符串，时间是 UTC RFC 3339 字符串。新记录 `createdAt = updatedAt`，`useCount = 0`，`lastUsedAt = null`。可空字段显式传 `null`。

| 类型 | 字段与约定 |
| --- | --- |
| MemeMeta | `id, relPath, sha256, title, tags, keywords, description, aiStatus, aiError, useCount, lastUsedAt, createdAt, updatedAt`。哈希为 64 位小写十六进制串。标题默认取去扩展名的文件名，描述默认空串。标签和关键词都是字符串数组，默认空数组。 |
| AiStatus | `pending` 未识别、`running` 识别中、`done` 已完成、`failed` 失败。新建为 pending，只有失败时 `aiError` 为错误字符串，其他状态为 null。 |
| Phrase | `id, title, keywords, variants, useCount, lastUsedAt, createdAt, updatedAt`。标题为字符串，关键词和候选文本为字符串数组。至少一条非空候选，每次执行随机取一条。 |
| MemeEdit | 必填 `id, category, title, tags, keywords, description`，整组替换可编辑字段。 |
| PhraseEdit | 必填 `id, title, keywords, variants`，新增传 `id: null`，编辑传原 ID。 |
| AiConnection | `aiBaseUrl, aiApiKey, aiModel` 三个字符串，可测试未保存的输入。 |
| SyncReport | `{ added: number, updated: number, removed: number }`，均为表情条数，移动计入 updated。 |
| ImportReport | `{ imported: Meme[], failed: { path: string, error: string }[] }`，按输入顺序分别返回成功项和失败项。 |

### Settings 默认值

| 键 | 类型 | 默认值 |
| --- | --- | --- |
| quickHotkey / clipboardHotkey | string | `Alt+Space` / `Alt+Shift+C` |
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
| list_categories | — | string[] | 含空目录 |
| create_category | `{ name: string }` | string | 返回新目录名 |
| rename_category | `{ oldName: string, newName: string }` | void | 改目录名并更新索引 |
| delete_category | `{ name: string }` | void | 只删除空分类，非空需先移出表情 |
| list_memes | — | Meme[] | 全部内存记录 |
| rescan_library | — | SyncReport | 重新比对磁盘 |
| import_meme_files | `{ paths: string[], category: string }` | ImportReport | 绝对路径，逐项导入 |
| import_meme_url | `{ url: string, category: string }` | Meme | 下载并落盘 |
| import_meme_from_clipboard | `{ category: string }` | Meme | 导入一张图片 |
| update_meme | `{ meme: MemeEdit }` | Meme | 分类变动时移动文件 |
| delete_meme | `{ id: string }` | void | 删除文件和索引项 |
| copy_meme_to_clipboard | `{ id: string }` | void | 仅复制并计次 |
| get_settings | — | Settings | 完整配置 |
| update_settings | `{ settings: Settings }` | Settings | 返回保存结果，保留后端当前路径和悬浮坐标 |
| save_float_position | `{ x: number, y: number }` | void | 仅更新 floatX、floatY |
| open_data_dir | — | void | 用资源管理器打开当前库 |

三个导入命令未指定分类时由调用方显式传入「未分类」。

### Step 4 · 短语与快捷面板

| 命令 | 参数 | 返回 |
| --- | --- | --- |
| list_phrases | — | Phrase[] |
| upsert_phrase | `{ phrase: PhraseEdit }` | Phrase |
| delete_phrase | `{ id: string }` | void |
| search_memes | `{ query: string, limit: number }` | Meme[] |
| search_phrases | `{ query: string, limit: number }` | Phrase[] |
| execute_quick_meme | `{ id: string, instantSend: boolean }` | void |
| execute_quick_phrase | `{ id: string, instantSend: boolean }` | void |
| reload_global_shortcuts | — | void |
| hide_quick_window | — | void |

前端移除短语前缀和即时发送键后传 query，limit 为正整数。空查询按最近使用优先，再按使用次数与创建时间倒序。数字 1–9 对应当前结果前九项。执行时隐藏面板、恢复原窗口焦点并复制。autoPaste 或 instantSend 为真时等待 pasteDelayMs 再粘贴。仅 instantSend 为真时再等待 sendDelayMs，触发 chatSendKey。成功后计次一次并更新 lastUsedAt 和 updatedAt。重载快捷键读取已保存设置。

### Step 6 · AI

| 命令 | 参数 | 返回 | 行为 |
| --- | --- | --- | --- |
| classify_meme_with_ai | `{ id: string }` | Meme | 使用已保存配置单轮识别，必要时创建分类并移动，返回更新后的记录 |
| test_ai_connection | `{ connection: AiConnection }` | void | 测试连接，不保存设置 |

## Tauri Events

表中类型直接对应 `event.payload`。数据事件广播给三个窗口，变更以提交后的快照为准。面板指令定向发给对应窗口。

| 事件 | Payload | 时机与接收方 |
| --- | --- | --- |
| meme:imported | Meme | 每成功导入一张 |
| meme:updated | Meme | 编辑、移动或使用计数变化 |
| meme:deleted | `{ id: string }` | 删除成功 |
| meme:ai-updated | Meme | 识别开始、完成或失败，失败也发布原因 |
| category:changed | string[] | 分类增删改后的全量名称，改名后重新获取表情列表 |
| phrase:changed | Phrase[] | 短语增删改或使用后全量快照 |
| library:synced | SyncReport | 完成扫描后重新获取分类与表情列表 |
| settings:changed | Settings | 设置或坐标保存后 |
| quick:open | `{ mode: 'meme' \| 'phrase' }` | 发给 quick，重置搜索并聚焦输入框 |
| float:toggle | `{ visible: boolean }` | 发给 float，按目标值显示或隐藏 |
