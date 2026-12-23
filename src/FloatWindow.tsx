import {
  AppstoreOutlined, DownOutlined, PictureOutlined,
  ReloadOutlined, SnippetsOutlined, UploadOutlined,
} from '@ant-design/icons'
import { convertFileSrc, isTauri } from '@tauri-apps/api/core'
import { Menu } from '@tauri-apps/api/menu'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import {
  currentMonitor, getCurrentWindow, LogicalSize, PhysicalPosition, Window,
} from '@tauri-apps/api/window'
import { useEffect, useRef, useState, type DragEvent } from 'react'
import { invoke, listen } from './api'
import type { Category, ImportedMeme, ImportReport, Meme } from './types/contract'
import './float.css'

const libraryEvents = [
  'meme:imported', 'meme:updated', 'meme:deleted', 'category:changed', 'library:synced',
] as const

function PreviewGrid({ notify }: { notify: (message: string) => void }) {
  const [categories, setCategories] = useState<Category[]>([])
  const [category, setCategory] = useState('')
  const [memes, setMemes] = useState<Meme[]>([])

  useEffect(() => {
    let frame = 0
    async function load() {
      const requested = frame
      const [folders, images] = await Promise.all([invoke('list_categories'), invoke('list_memes')])
      if (requested !== frame) return
      setCategories(folders)
      setCategory(current => folders.some(folder => folder.name === current) ? current : '')
      setMemes(images)
    }
    function refresh() {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => load().catch(notify))
    }
    const listeners = libraryEvents.map(event => listen(event, refresh))
    void Promise.all(listeners).then(refresh, notify)
    return () => {
      cancelAnimationFrame(frame)
      for (const listener of listeners) void listener.then(unlisten => unlisten())
    }
  }, [])

  const visible = category ? memes.filter(meme => meme.category === category) : memes
  return (
    <>
      <nav className="folders" aria-label="表情分类" onWheel={event => {
        event.currentTarget.scrollLeft += event.deltaY
      }}>
        {[{ name: '', count: memes.length }, ...categories].map(folder => (
          <button key={folder.name} aria-pressed={category === folder.name}
            title={folder.name || '全部'} onClick={() => setCategory(folder.name)}>
            <span>{folder.name || '全部'}</span> {folder.count}
          </button>
        ))}
      </nav>
      <div className="meme-grid" key={category}>
        {visible.map(meme => (
          <button key={meme.id} title={`${meme.title} · ${meme.category}`}
            onClick={() => invoke('copy_meme_to_clipboard', { id: meme.id })
              .then(() => notify('已复制到剪贴板'), notify)}>
            <img src={`${convertFileSrc(meme.filePath)}?v=${meme.sha256}`}
              alt={meme.title} draggable={false} loading="lazy" decoding="async" />
          </button>
        ))}
        {!visible.length && (
          <div className="empty-library">
            <PictureOutlined />
            {category ? '此分类暂无表情' : '拖入图片或从剪贴板导入'}
          </div>
        )}
      </div>
    </>
  )
}

function importMessage(meme: ImportedMeme) {
  return meme.deduplicated ? '表情已存在' : '已保存'
}

function batchMessage(report: ImportReport) {
  if (!report.imported.length && report.failed.length === 1) return report.failed[0].error
  if (!report.failed.length && report.imported.length === 1) return importMessage(report.imported[0])
  const duplicates = report.imported.filter(meme => meme.deduplicated).length
  const saved = report.imported.length - duplicates
  return [
    saved && `已保存 ${saved} 张`,
    duplicates && `${duplicates} 张已存在`,
    report.failed.length && `${report.failed.length} 张失败：${report.failed[0].error}`,
  ].filter(Boolean).join('，')
}

async function openMain() {
  const main = await Window.getByLabel('main')
  if (!main) throw new Error('请从托盘打开主界面')
  await main.show()
  await main.unminimize()
  await main.setFocus()
}

export function FloatWindow() {
  const [anchor, setAnchor] = useState<PhysicalPosition | null>(null)
  const [highlight, setHighlight] = useState(false)
  const [notice, setNotice] = useState('')
  const noticeTimer = useRef(0)
  const menu = useRef<Promise<Menu> | null>(null)
  const press = useRef<{ x: number; y: number } | null>(null)
  const dragging = useRef(false)

  function notify(message: string) {
    window.clearTimeout(noticeTimer.current)
    setNotice(message)
    noticeTimer.current = window.setTimeout(() => setNotice(''), 3000)
  }

  function showError(error: unknown) {
    notify(String(error))
  }

  async function expand() {
    dragging.current = false
    const current = getCurrentWindow()
    const [origin, monitor] = await Promise.all([current.outerPosition(), currentMonitor()])
    const panel = new LogicalSize(340, 420)
    if (monitor) {
      const area = monitor.workArea
      const size = panel.toPhysical(monitor.scaleFactor).round()
      await current.setPosition(new PhysicalPosition(
        Math.max(area.position.x, Math.min(origin.x, area.position.x + area.size.width - size.width)),
        Math.max(area.position.y, Math.min(origin.y, area.position.y + area.size.height - size.height)),
      ))
    }
    await current.setSize(panel)
    setAnchor(origin)
  }

  async function collapse(origin: PhysicalPosition) {
    const current = getCurrentWindow()
    await current.setSize(new LogicalSize(64, 64))
    await current.setPosition(origin)
    setAnchor(null)
  }

  function paste() {
    void invoke('import_meme_from_clipboard').then(importMessage).then(notify, showError)
  }

  function dropImage(event: DragEvent) {
    event.preventDefault()
    setHighlight(false)
    const template = document.createElement('template')
    template.innerHTML = event.dataTransfer.getData('text/html')
    const source = template.content.querySelector('img[src]')?.getAttribute('src')
    const links = event.dataTransfer.getData('text/uri-list').split(/\r?\n/)
    const url = [source, ...links].find(link => link && /^https?:\/\//i.test(link))
    if (!url) return notify('请拖入图片链接')
    void invoke('import_meme_url', { url }).then(importMessage).then(notify, showError)
  }

  function rescan() {
    void invoke('rescan_library').then(() => notify('目录已刷新'), showError)
  }

  function showMain() {
    void openMain().catch(showError)
  }

  useEffect(() => {
    if (!isTauri()) return
    const current = getCurrentWindow()
    let saveTimer = 0
    menu.current = Menu.new({
      items: [
        { text: '展开预览', action: () => expand().catch(showError) },
        { text: '从剪贴板导入', action: paste },
        { text: '刷新目录', action: rescan },
        { item: 'Separator' },
        { text: '打开主界面', action: showMain },
        { text: '隐藏悬浮窗', action: () => current.hide().catch(showError) },
      ],
    })
    const listeners = [
      listen('float:toggle', ({ visible }) => visible ? current.show() : current.hide()),
      current.onMoved(({ payload }) => {
        if (!dragging.current) return
        window.clearTimeout(saveTimer)
        saveTimer = window.setTimeout(() => {
          void invoke('save_float_position', { x: payload.x, y: payload.y }).catch(showError)
        }, 200)
      }),
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (payload.type === 'over') return
        if (payload.type === 'enter') {
          setHighlight(payload.paths.some(path => /\.(jpe?g|png|gif|webp)$/i.test(path)))
          return
        }
        setHighlight(false)
        if (payload.type === 'drop' && payload.paths.length) {
          void invoke('import_meme_files', { paths: payload.paths }).then(batchMessage).then(notify, showError)
        }
      }),
    ]
    return () => {
      window.clearTimeout(saveTimer)
      window.clearTimeout(noticeTimer.current)
      void menu.current?.then(nativeMenu => nativeMenu.close())
      for (const listener of listeners) void listener.then(unlisten => unlisten())
    }
  }, [])

  return (
    <div className={`float ${anchor ? 'panel' : 'orb'}`} data-highlight={highlight}
      onDragOver={event => {
        event.preventDefault()
        event.dataTransfer.dropEffect = 'copy'
        setHighlight(true)
      }}
      onDragLeave={event => {
        if (event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget)) return
        setHighlight(false)
      }}
      onDrop={dropImage}>
      {anchor ? (
        <>
          <header>
            <strong>表情库</strong>
            <button title="从剪贴板导入" onClick={paste}><SnippetsOutlined /> 剪贴板导入</button>
            <button title="刷新目录" onClick={rescan}><ReloadOutlined /></button>
            <button title="打开主界面" onClick={showMain}><AppstoreOutlined /></button>
            <button title="收起" onClick={() => collapse(anchor).catch(showError)}><DownOutlined /></button>
          </header>
          <PreviewGrid notify={notify} />
        </>
      ) : (
        <button className="ball" title={notice || '展开预览 · 拖动移位 · 右键菜单'}
          onPointerDown={event => {
            if (event.button !== 0) return
            dragging.current = false
            press.current = { x: event.screenX, y: event.screenY }
            event.currentTarget.setPointerCapture(event.pointerId)
          }}
          onPointerMove={event => {
            if (!press.current || !(event.buttons & 1)) return
            if (Math.hypot(event.screenX - press.current.x, event.screenY - press.current.y) < 4) return
            press.current = null
            dragging.current = true
            void getCurrentWindow().startDragging().catch(showError)
          }}
          onLostPointerCapture={() => { press.current = null }}
          onClick={event => {
            if (!dragging.current || event.detail === 0) void expand().catch(showError)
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
      {notice && !highlight && <output>{notice}</output>}
    </div>
  )
}
