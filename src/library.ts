import { convertFileSrc, isTauri } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'
import { invoke, listen, onMemeAiUpdated } from './api'
import type { Category, ImportReport, Meme, MemeEdit } from './types/contract'

export const imageFilters = [
  { name: '图片', extensions: ['jpg', 'jpeg', 'jfif', 'png', 'apng', 'gif', 'webp', 'bmp'] },
  { name: '所有文件', extensions: ['*'] },
]

export const libraryEvents = [
  'meme:imported', 'meme:updated', 'meme:deleted', 'category:changed', 'library:synced',
] as const

export function useLibrary(showError: (error: unknown) => void, query = '') {
  const [categories, setCategories] = useState<Category[]>([])
  const [memes, setMemes] = useState<Meme[]>([])
  const [category, setCategory] = useState('')
  const [recognizing, setRecognizing] = useState(new Set<string>())
  const [revision, setRevision] = useState(0)

  useEffect(() => {
    if (!isTauri()) return
    let frame = 0
    function refresh() {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => setRevision(value => value + 1))
    }
    const listeners = [
      ...libraryEvents.map(event => listen(event, refresh)),
      onMemeAiUpdated(meme => {
        // 普通入库也写 pending，只有 AI 事件代表识别开始。
        setRecognizing(previous => {
          const next = new Set(previous)
          if (meme.aiStatus === 'pending' || meme.aiStatus === 'running') return next.add(meme.id)
          next.delete(meme.id)
          return next
        })
        refresh()
      }),
    ]
    void Promise.all(listeners).then(refresh, showError)
    return () => {
      cancelAnimationFrame(frame)
      for (const listener of listeners) void listener.then(unlisten => unlisten())
    }
  }, [])

  useEffect(() => {
    if (!revision) return
    let cancelled = false
    void invoke('list_categories').then(folders => {
      if (cancelled) return
      setCategories(folders)
      setCategory(current => folders.some(folder => folder.name === current) ? current : '')
    }, showError)
    return () => { cancelled = true }
  }, [revision])

  useEffect(() => {
    if (!revision) return
    let cancelled = false
    void invoke('list_memes', { filter: { query } }).then(images => {
      if (!cancelled) setMemes(images)
    }, showError)
    return () => { cancelled = true }
  }, [revision, query])

  return {
    categories, category, setCategory, recognizing,
    images: memes,
    memes: category ? memes.filter(meme => meme.category === category) : memes,
  }
}

export function imageSrc(meme: Meme) {
  return `${convertFileSrc(meme.filePath)}?v=${meme.sha256}`
}

export function editableFields(meme: Meme): MemeEdit {
  return {
    id: meme.id, category: meme.category, title: meme.title,
    tags: meme.tags, keywords: meme.keywords, description: meme.description,
  }
}

export function batchMessage(report: ImportReport) {
  if (!report.imported.length && report.failed.length === 1) return report.failed[0].error
  const duplicates = report.imported.filter(meme => meme.deduplicated).length
  const saved = report.imported.length - duplicates
  return [
    saved && `已保存 ${saved} 张`,
    duplicates && `${duplicates} 张已存在`,
    report.failed.length && `${report.failed.length} 张失败：${report.failed[0].error}`,
  ].filter(Boolean).join('，')
}
