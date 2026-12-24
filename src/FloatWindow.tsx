import {
  AppstoreOutlined, CloseCircleFilled, PictureOutlined,
  ReloadOutlined, SearchOutlined, SnippetsOutlined, UploadOutlined,
} from '@ant-design/icons'
import { isTauri } from '@tauri-apps/api/core'
import { Menu } from '@tauri-apps/api/menu'
import {
  currentMonitor, cursorPosition, getCurrentWindow, LogicalSize, monitorFromPoint,
  primaryMonitor, type Monitor,
} from '@tauri-apps/api/window'
import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react'
import { classifyMemeWithAi, invoke, listen, onMemeAiUpdated } from './api'
import { batchMessage, editableFields, imageSrc, sortOptions, useLibrary, useMemeOrder } from './library'
import type { ImportedMeme, Meme, MemeSort, Settings } from './types/contract'
import './float.css'

function PreviewGrid({ library, matched, query, sort, notify, dragOut }: {
  library: ReturnType<typeof useLibrary>
  matched: Meme[] | null
  query: string
  sort: MemeSort
  notify: (message: string) => void
  dragOut: (id: string) => void
}) {
  const press = useRef<{ x: number; y: number; meme: Meme } | null>(null)
  const suppressClick = useRef(false)
  const grid = useRef<HTMLDivElement>(null)
  const folders = useRef<HTMLElement>(null)
  const counts = new Map<string, number>()
  if (matched) {
    for (const meme of matched) counts.set(meme.category, (counts.get(meme.category) ?? 0) + 1)
  }
  const categories = matched
    ? library.categories
      .filter(folder => counts.has(folder.name) || folder.name === library.category)
      .map(folder => ({ name: folder.name, count: counts.get(folder.name) ?? 0 }))
    : library.categories
  const memes = matched && library.category
    ? matched.filter(meme => meme.category === library.category)
    : matched ?? library.memes

  useLayoutEffect(() => {
    grid.current!.scrollTop = 0
    if (!library.category) folders.current!.scrollLeft = 0
  }, [library.category, query, sort])

  return (
    <>
      <nav ref={folders} className="folders" aria-label="表情分类" onWheel={event => {
        event.currentTarget.scrollLeft += event.deltaY
      }}>
        {[{ name: '', count: (matched ?? library.images).length }, ...categories].map(folder => (
          <button key={folder.name} aria-pressed={library.category === folder.name}
            title={folder.name || '全部'} onClick={() => library.setCategory(folder.name)}>
            <span>{folder.name || '全部'}</span> {folder.count}
          </button>
        ))}
      </nav>
      <div className="meme-grid" ref={grid}>
        {memes.map(meme => (
          <button key={meme.id} title={`${meme.title} · 点击复制 / 拖出发送`}
            onPointerDown={event => {
              if (event.button !== 0) return
              suppressClick.current = false
              press.current = { x: event.screenX, y: event.screenY, meme }
              event.currentTarget.setPointerCapture(event.pointerId)
            }}
            onPointerMove={event => {
              const start = press.current
              if (!start || !(event.buttons & 1)) return
              if (Math.hypot(event.screenX - start.x, event.screenY - start.y) < 5) return
              suppressClick.current = true
              press.current = null
              event.currentTarget.releasePointerCapture(event.pointerId)
              dragOut(start.meme.id)
            }}
            onLostPointerCapture={() => { press.current = null }}
            onClick={event => {
              if (suppressClick.current && event.detail !== 0) return
              void invoke('copy_meme_to_clipboard', { id: meme.id })
                .then(() => notify('已复制到剪贴板'), notify)
            }}>
            <img src={imageSrc(meme)}
              alt={meme.title} draggable={false} loading="lazy" decoding="async" />
          </button>
        ))}
        {!memes.length && (
          <div className="empty-library">
            <PictureOutlined />
            {matched ? '没有匹配的表情' : library.category ? '此分类暂无表情' : '拖入图片或从剪贴板导入'}
          </div>
        )}
      </div>
    </>
  )
}

type OrbAnchor = {
  x: number
  y: number
  edge: 'left' | 'right' | null
  monitor: Monitor
}

export function FloatWindow() {
  const [expanded, setExpanded] = useState(false)
  const [questions, setQuestions] = useState(new Set<string>())
  const [sort, setSort] = useState<MemeSort>('smart')
  const library = useLibrary(showError, '', sort, expanded)
  const question = library.images.find(image => questions.has(image.id))
  const [query, setQuery] = useState('')
  const [matched, setMatched] = useState<Meme[] | null>(null)
  const applySearchOrder = useMemeOrder(query, sort, expanded)
  const searchInputRef = useRef<HTMLInputElement>(null)
  const [anchor, setAnchor] = useState<OrbAnchor>()
  const [moving, setMoving] = useState(false)
  const [hovered, setHovered] = useState(false)
  const [folded, setFolded] = useState(false)
  const [highlight, setHighlight] = useState(false)
  const [notice, setNotice] = useState('')
  const noticeTimer = useRef(0)
  const menu = useRef<Promise<Menu> | null>(null)
  const press = useRef<{ x: number; y: number } | null>(null)
  const suppressClick = useRef(false)
  const draggingOut = useRef(false)
  const expandedAt = useRef(0)

  const identifying = library.images.some(image => library.recognizing.has(image.id))
  const status = notice || (identifying ? 'AI 正在识别分类…' : '')
  const mode = expanded ? 'panel' : question ? 'ask' : status ? 'toast' : 'orb'

  function notify(message: string) {
    window.clearTimeout(noticeTimer.current)
    setNotice(message)
    noticeTimer.current = window.setTimeout(() => setNotice(''), 3000)
  }

  function showError(error: unknown) {
    notify(String(error))
  }

  function updateQuery(value: string) {
    setQuery(value)
    library.setCategory('')
    if (!value.trim()) setMatched(null)
  }

  function clearSearch() {
    updateQuery('')
    searchInputRef.current?.focus()
  }

  useEffect(() => {
    if (!query.trim()) return
    let cancelled = false
    const timer = window.setTimeout(() => {
      void invoke('list_memes', { filter: { query, sort } }).then(images => {
        if (!cancelled) setMatched(applySearchOrder(images))
      }, error => {
        if (!cancelled) showError(error)
      })
    }, 80)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [query, sort, expanded, library.revision])

  function collapse() {
    updateQuery('')
    setExpanded(false)
    setHovered(false)
  }

  function dragOut(id: string) {
    draggingOut.current = true
    void invoke('start_meme_drag', { id })
      .finally(() => { draggingOut.current = false })
      .then(async dropped => {
        if (dropped || !(await getCurrentWindow().isFocused())) collapse()
      })
      .catch(showError)
  }

  async function placeOrb(reason: 'restore' | 'drag' | 'reset') {
    const cursor = await cursorPosition()
    const monitor = reason === 'drag'
      ? await monitorFromPoint(cursor.x, cursor.y)
      : await (reason === 'reset' ? primaryMonitor() : currentMonitor())
    if (!monitor) throw new Error('无法获取显示器工作区')
    const area = monitor.workArea
    const side = Math.round(64 * monitor.scaleFactor)
    const threshold = Math.round(16 * monitor.scaleFactor)
    const left = area.position.x
    const right = left + area.size.width - side
    const top = area.position.y
    const bottom = top + area.size.height - side
    const origin = reason === 'reset'
      ? { x: right - Math.round(32 * monitor.scaleFactor), y: Math.round((top + bottom) / 2) }
      : await getCurrentWindow().outerPosition()
    const edge = origin.x <= left + threshold ? 'left' : origin.x >= right - threshold ? 'right' : null
    const x = edge === 'left' ? left : edge === 'right' ? right : origin.x
    const y = Math.max(top, Math.min(origin.y, bottom))
    setAnchor({ x, y, monitor, edge })
    setHovered(cursor.x >= x && cursor.x < x + side && cursor.y >= y && cursor.y < y + side)
    if (reason !== 'restore') await invoke('save_float_position', { x, y })
  }

  const idleEdge = mode === 'orb' && !moving && !hovered && !highlight ? anchor?.edge : null
  const handle = folded ? idleEdge : null

  useEffect(() => {
    setFolded(false)
    if (!idleEdge) return
    const timer = window.setTimeout(() => setFolded(true), 600)
    return () => window.clearTimeout(timer)
  }, [idleEdge])

  useEffect(() => {
    if (!anchor || moving) return
    const area = anchor.monitor.workArea
    const size = new LogicalSize(
      mode === 'panel' ? 480 : mode === 'orb' ? (handle ? 12 : 64) : 340,
      mode === 'panel' ? 560 : mode === 'ask' ? 146 : 64,
    ).toPhysical(anchor.monitor.scaleFactor).round()
    const width = Math.min(size.width, area.size.width)
    const height = Math.min(size.height, area.size.height)
    const right = area.position.x + area.size.width - width
    const bottom = area.position.y + area.size.height - height
    void invoke('set_float_bounds', {
      x: handle === 'right' ? right : Math.max(area.position.x, Math.min(anchor.x, right)),
      y: Math.max(area.position.y, Math.min(anchor.y, bottom)),
      width,
      height,
    }).then(async () => {
      if (mode !== 'panel') return
      await getCurrentWindow().setFocus()
      searchInputRef.current?.focus()
    }).catch(showError)
  }, [anchor, mode, handle, moving])

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.isComposing || event.keyCode === 229) return
    if (event.key !== 'Escape' || draggingOut.current) return
    if (query) return clearSearch()
    collapse()
  })

  useEffect(() => {
    if (!expanded || !isTauri()) return
    expandedAt.current = Date.now()
    const listener = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused || draggingOut.current || Date.now() - expandedAt.current < 150) return
      if (document.activeElement?.tagName === 'SELECT') return
      collapse()
    })
    window.addEventListener('keydown', onKeyDown)
    return () => {
      window.removeEventListener('keydown', onKeyDown)
      void listener.then(unlisten => unlisten())
    }
  }, [expanded])

  function imported(meme: ImportedMeme) {
    if (meme.deduplicated) notify('表情已存在')
  }

  function dismiss(id: string) {
    setQuestions(items => {
      if (!items.has(id)) return items
      const next = new Set(items)
      next.delete(id)
      return next
    })
  }

  function paste() {
    void invoke('import_meme_from_clipboard').then(imported, showError)
  }

  function rescan() {
    void invoke('rescan_library').then(() => notify('目录已刷新'), showError)
  }

  function showMain() {
    collapse()
    void invoke('open_main_window').catch(showError)
  }

  useEffect(() => {
    if (!isTauri()) return
    void placeOrb('restore').catch(showError)
    let settings: Settings
    function syncSettings(next: Settings) {
      if (next.aiMode !== 'ask' || !next.floatVisible) setQuestions(new Set())
      settings = next
    }
    const ready = invoke('get_settings').then(syncSettings)
    menu.current = Menu.new({
      items: [
        { text: '展开预览', action: () => setExpanded(true) },
        { text: '从剪贴板导入', action: paste },
        { text: '刷新目录', action: rescan },
        { item: 'Separator' },
        { text: '打开主界面', action: showMain },
        { text: '隐藏悬浮窗', action: () => invoke('update_settings', {
          settings: { ...settings, floatVisible: false },
        }).catch(showError) },
      ],
    })
    const listeners = [
      listen('settings:changed', syncSettings),
      listen('meme:imported', async meme => {
        await ready
        if (!settings.floatVisible) return
        if (settings.aiMode === 'ask') {
          setQuestions(items => new Set(items).add(meme.id))
          return
        }
        notify('已保存')
      }),
      listen('meme:deleted', ({ id }) => dismiss(id)),
      onMemeAiUpdated(meme => {
        dismiss(meme.id)
        if (meme.aiStatus === 'pending' || meme.aiStatus === 'running') {
          setNotice(text => text === '已保存' ? '' : text)
          return
        }
        notify(meme.aiStatus === 'done' ? `已归类至 ${meme.category}` : `分类失败：${meme.aiError}`)
      }),
      listen('float:toggle', ({ visible }) => {
        if (!visible) return collapse()
        void invoke('attach_drop_target').catch(showError)
      }),
      listen('float:reset', () => {
        collapse()
        void placeOrb('reset').catch(showError)
      }),
      listen('drag:hover', ({ active }) => setHighlight(active)),
      listen('drag:result', report => {
        if (report.failed.length || report.imported.some(item => item.deduplicated)) {
          notify(batchMessage(report))
        }
      }),
    ]
    void invoke('attach_drop_target').catch(showError)
    return () => {
      window.clearTimeout(noticeTimer.current)
      void menu.current?.then(nativeMenu => nativeMenu.close())
      for (const listener of listeners) void listener.then(unlisten => unlisten())
    }
  }, [])

  return (
    <div className={`float ${mode}`} data-highlight={highlight} data-handle={handle}
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}>
      {expanded && (
        <header>
          <strong>表情库</strong>
          <button title="打开主界面" onClick={showMain}><AppstoreOutlined /> 主界面</button>
          <button title="从剪贴板导入" onClick={paste}><SnippetsOutlined /> 剪贴板导入</button>
          <button title="刷新目录" onClick={rescan}><ReloadOutlined /></button>
        </header>
      )}
      {question && (
        <section className="ai-question">
          <img src={imageSrc(question)} alt={question.title} />
          <div>
            <b>是否需要 AI 分类？</b>
            <span title={status || question.title}>{status || question.title}</span>
          </div>
          <footer>
            <button onClick={() => {
              dismiss(question.id)
              void classifyMemeWithAi(question.id).catch(showError)
            }}>AI 分类</button>
            <select aria-label="手动分类" value="" onChange={event => {
              const category = event.target.value
              void invoke('update_meme', { meme: { ...editableFields(question), category } }).then(() => {
                dismiss(question.id)
                notify(`已归类至 ${category}`)
              }, showError)
            }}>
              <option value="" disabled>手动分类</option>
              {library.categories.map(folder => <option key={folder.name}>{folder.name}</option>)}
            </select>
            <button onClick={() => dismiss(question.id)}>跳过</button>
          </footer>
        </section>
      )}
      {expanded && (
        <>
          <div className="panel-search">
            <SearchOutlined />
            <input ref={searchInputRef} type="text" value={query} autoFocus
              placeholder="搜索标题、标签、关键词或拼音" aria-label="搜索表情"
              autoComplete="off" spellCheck={false} onChange={event => updateQuery(event.target.value)} />
            {query && <button title="清空搜索" onClick={clearSearch}><CloseCircleFilled /></button>}
            <select aria-label="排序方式" value={sort}
              onChange={event => setSort(sortOptions[event.currentTarget.selectedIndex].value)}>
              {sortOptions.map(option => (
                <option key={option.value} value={option.value}>{option.label}</option>
              ))}
            </select>
          </div>
          <PreviewGrid library={library} matched={matched} query={query} sort={sort}
            notify={notify} dragOut={dragOut} />
          <footer>点击复制 · 拖到聊天窗发送</footer>
        </>
      )}
      {!expanded && !question && (
        <button className="ball" title={notice || '展开预览 · 拖动移位 · 右键菜单'}
          onPointerDown={event => {
            if (event.button !== 0) return
            suppressClick.current = false
            if (mode === 'toast') return
            press.current = { x: event.screenX, y: event.screenY }
            event.currentTarget.setPointerCapture(event.pointerId)
          }}
          onPointerMove={event => {
            if (!press.current || !(event.buttons & 1)) return
            if (Math.hypot(event.screenX - press.current.x, event.screenY - press.current.y) < 4) return
            press.current = null
            suppressClick.current = true
            setMoving(true)
            void invoke('drag_float_window')
              .then(() => placeOrb('drag'))
              .catch(showError)
              .finally(() => setMoving(false))
          }}
          onLostPointerCapture={() => { press.current = null }}
          onClick={event => {
            if (!suppressClick.current || event.detail === 0) setExpanded(true)
          }}
          onContextMenu={event => {
            event.preventDefault()
            void menu.current?.then(nativeMenu => nativeMenu.popup()).catch(showError)
          }}>
          {highlight ? <UploadOutlined /> : (
            <svg viewBox="0 0 44 44" aria-hidden="true">
              <path fill="white" d="M5 21a17 17 0 1 1 17 17H8l1-6a17 17 0 0 1-4-11Z" />
              <path d="M15 17v3m10-1q3-4 6-1M15 26q8 9 15-1" fill="none"
                stroke="#2257ce" strokeWidth="3" strokeLinecap="round" />
              <path fill="#9effde" d="m35 0 2.5 6L44 8l-6.5 2.5L35 17l-2.5-6.5L26 8l6.5-2Z" />
            </svg>
          )}
        </button>
      )}
      {status && !question && !highlight && <output title={status}>{status}</output>}
    </div>
  )
}
