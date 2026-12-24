export type AiStatus = 'pending' | 'running' | 'done' | 'failed'
export type AiMode = 'ask' | 'auto' | 'off'
export type ChatSendKey = 'Enter' | 'Ctrl+Enter'
export type MemeSort = 'smart' | 'recent' | 'frequency' | 'count' | 'newest'

export interface MemeMeta {
  id: string
  relPath: string
  sha256: string
  title: string
  tags: string[]
  keywords: string[]
  description: string
  aiStatus: AiStatus
  aiError: string | null
  useCount: number
  useFrequency: number
  lastUsedAt: string | null
  createdAt: string
  updatedAt: string
}

export interface Meme extends MemeMeta {
  category: string
  filePath: string
  pinyin: string
  initials: string
}

export interface Phrase {
  id: string
  title: string
  keywords: string[]
  variants: string[]
  useCount: number
  useFrequency: number
  lastUsedAt: string | null
  createdAt: string
  updatedAt: string
}

export interface PhraseResult extends Phrase {
  variantCount: number
  preview: string
}

export interface Settings {
  quickHotkey: string
  quickNoActivate: boolean
  clipboardHotkey: string
  phrasePrefix: string
  instantSendKey: string
  chatSendKey: ChatSendKey
  autoPaste: boolean
  pasteDelayMs: number
  sendDelayMs: number
  aiMode: AiMode
  floatVisible: boolean
  floatX: number | null
  floatY: number | null
  autostart: boolean
  dataDir: string
  aiBaseUrl: string
  aiApiKey: string
  aiModel: string
  aiPrompt: string
}

export type MemeEdit = Pick<Meme, 'id' | 'category' | 'title' | 'tags' | 'keywords' | 'description'>
export type PhraseEdit = Pick<Phrase, 'title' | 'keywords' | 'variants'> & { id: string | null }
export type AiConnection = Pick<Settings, 'aiBaseUrl' | 'aiApiKey' | 'aiModel'>

export interface AiImageTest {
  model: string
  elapsedMs: number
  preview: { url: string; frameCount: number; columns: number }
  classification: Pick<Meme, 'title' | 'category' | 'tags' | 'description'> & { keywordsEn: string[] }
}

export interface Category {
  name: string
  count: number
}

export interface MemeFilter {
  category?: string
  query?: string
  sort?: MemeSort
}

export interface ImportedMeme extends Meme {
  deduplicated: boolean
}

export interface SyncReport {
  added: number
  updated: number
  removed: number
}

export interface ImportReport {
  imported: ImportedMeme[]
  failed: { path: string; error: string }[]
}

type Command<Args, Result> = { args: Args; result: Result }
type NoArgs = Record<string, never>
type ById = { id: string }
type Search = { query: string; limit?: number }
type Execute = { id: string; instantSend: boolean }

export interface Commands {
  // Step 2
  list_categories: Command<NoArgs, Category[]>
  create_category: Command<{ name: string }, string>
  rename_category: Command<{ oldName: string; newName: string }, void>
  delete_category: Command<{ name: string }, void>
  list_memes: Command<{ filter?: MemeFilter }, Meme[]>
  rescan_library: Command<NoArgs, SyncReport>
  attach_drop_target: Command<NoArgs, void>
  import_meme_files: Command<{ paths: string[]; category?: string }, ImportReport>
  import_meme_url: Command<{ url: string; category?: string }, ImportedMeme>
  import_meme_from_clipboard: Command<{ category?: string }, ImportedMeme>
  update_meme: Command<{ meme: MemeEdit }, Meme>
  delete_meme: Command<ById, void>
  copy_meme_to_clipboard: Command<ById, void>
  start_meme_drag: Command<ById, boolean>
  open_main_window: Command<NoArgs, void>
  get_settings: Command<NoArgs, Settings>
  update_settings: Command<{ settings: Settings }, Settings>
  save_float_position: Command<{ x: number; y: number }, void>
  drag_float_window: Command<NoArgs, void>
  set_float_bounds: Command<{ x: number; y: number; width: number; height: number }, void>
  open_data_dir: Command<NoArgs, void>

  // Step 4
  list_phrases: Command<NoArgs, Phrase[]>
  upsert_phrase: Command<{ phrase: PhraseEdit }, Phrase>
  delete_phrase: Command<ById, void>
  search_memes: Command<Search, Meme[]>
  search_phrases: Command<Search, PhraseResult[]>
  execute_quick_meme: Command<Execute, void>
  execute_quick_phrase: Command<Execute, void>
  reload_global_shortcuts: Command<NoArgs, void>
  hide_quick_window: Command<NoArgs, void>
  focus_quick_window: Command<NoArgs, void>

  // Step 6
  classify_meme_with_ai: Command<ById, Meme>
  list_ai_models: Command<Pick<Settings, 'aiBaseUrl' | 'aiApiKey'>, string[]>
  test_ai_image: Command<{ connection: AiConnection; prompt: string; path: string }, AiImageTest>
  test_ai_connection: Command<{ connection: AiConnection }, { elapsedMs: number; message: string }>
}

export interface Events {
  'drag:hover': { active: boolean }
  'drag:result': ImportReport
  'meme:imported': Meme
  'meme:updated': Meme
  'meme:deleted': ById
  'meme:ai-updated': Meme
  'category:changed': string[]
  'phrase:changed': Phrase[]
  'library:synced': SyncReport
  'settings:changed': Settings
  'quick:open': { mode: 'meme' | 'phrase'; noActivate: boolean }
  'quick:close': null
  'quick:key': { key: string; code: string; alt: boolean; shift: boolean }
  'float:toggle': { visible: boolean }
  'float:reset': null
}
