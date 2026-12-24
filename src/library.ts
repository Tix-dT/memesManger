import { convertFileSrc, isTauri } from '@tauri-apps/api/core'
import { useEffect, useRef, useState } from 'react'
import { invoke, listen, onMemeAiUpdated } from './api'
import type { Category, ImportReport, Meme, MemeEdit, MemeSort } from './types/contract'

export const sortOptions = [
  { value: 'smart', label: '智能排序' },
  { value: 'recent', label: '最近使用' },
  { value: 'frequency', label: '使用频率' },
  { value: 'count', label: '使用次数' },
  { value: 'newest', label: '最新添加' },
] satisfies { value: MemeSort; label: string }[]

export const imageFilters = [
  { name: '图片', extensions: ['jpg', 'jpeg', 'jfif', 'png', 'apng', 'gif', 'webp', 'bmp'] },
  { name: '所有文件', extensions: ['*'] },
]

export const libraryEvents = [
  'meme:imported', 'meme:updated', 'meme:deleted', 'category:changed', 'library:synced',
] as const

export function useMemeOrder(query: string, sort: MemeSort, freezeOrder: boolean, sync = 0) {
  const order = useRef<string[]>([])

  useEffect(() => {
    order.current = []
  }, [query, sort, freezeOrder, sync])

  return (images: Meme[]) => {
    if (!freezeOrder) return images
    const remaining = new Map(images.map(image => [image.id, image]))
    const ordered: Meme[] = []
    for (const id of order.current) {
      const image = remaining.get(id)
      if (!image) continue
      ordered.push(image)
      remaining.delete(id)
    }
    for (const image of remaining.values()) ordered.push(image)
    order.current = ordered.map(image => image.id)
    return ordered
  }
}

export function useLibrary(
  showError: (error: unknown) => void, query = '', sort: MemeSort = 'smart', freezeOrder = false,
) {
  const [categories, setCategories] = useState<Category[]>([])
  const [memes, setMemes] = useState<Meme[]>([])
  const [category, setCategory] = useState('')
  const [recognizing, setRecognizing] = useState(new Set<string>())
  const [revision, setRevision] = useState<{ sync: number }>()
  const applyOrder = useMemeOrder(query, sort, freezeOrder, revision?.sync)

  useEffect(() => {
    if (!isTauri()) return
    let frame = 0
    let sync = 0
    function refresh() {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => setRevision({ sync }))
    }
    const listeners = [
      ...libraryEvents.map(event => listen(event, () => {
        if (event === 'library:synced') sync++
        refresh()
      })),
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
    void invoke('list_memes', { filter: { query, sort } }).then(images => {
      if (!cancelled) setMemes(applyOrder(images))
    }, showError)
    return () => { cancelled = true }
  }, [revision, query, sort, freezeOrder])

  return {
    categories, category, setCategory, recognizing, revision,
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
