import { MessageOutlined, PictureOutlined, SearchOutlined } from '@ant-design/icons'
import { convertFileSrc, isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import {
  executeQuickMeme, executeQuickPhrase, hideQuickWindow, invoke, listen, searchMemes, searchPhrases,
} from './api'
import { libraryEvents } from './library'
import type { Meme, PhraseResult, Settings } from './types/contract'
import './quick.css'

type Candidate = Meme | PhraseResult
type QuickSettings = Pick<Settings, 'phrasePrefix' | 'instantSendKey' | 'autoPaste'>

export function QuickWindow() {
  const input = useRef<HTMLInputElement>(null)
  const [settings, setSettings] = useState<QuickSettings>({
    phrasePrefix: '/', instantSendKey: '\\', autoPaste: true,
  })
  const [visible, setVisible] = useState(false)
  const [text, setText] = useState('')
  const [composing, setComposing] = useState(false)
  const [results, setResults] = useState<Candidate[]>([])
  const [revision, setRevision] = useState(0)
  const [loading, setLoading] = useState(true)
  const [active, setActive] = useState(0)
  const [error, setError] = useState('')
  const pending = useRef<{ index: number; instantSend: boolean } | null>(null)
  const executing = useRef(false)
  const phrases = text.startsWith(settings.phrasePrefix)
  const query = phrases ? text.slice(settings.phrasePrefix.length) : text

  function showError(reason: unknown) {
    setError(String(reason))
  }

  function hide() {
    setVisible(false)
    void hideQuickWindow().catch(showError)
  }

  useEffect(() => {
    if (!isTauri()) return
    function open() {
      setVisible(true)
      setText('')
      setComposing(false)
      setActive(0)
      setError('')
      input.current!.focus()
    }
    const listeners = [
      listen('quick:open', open),
      getCurrentWindow().onFocusChanged(({ payload }) => {
        setVisible(payload)
        if (payload) input.current!.focus()
      }),
      listen('settings:changed', setSettings),
    ]
    void invoke('get_settings').then(setSettings, showError)
    return () => {
      for (const listener of listeners) void listener.then(unlisten => unlisten())
    }
  }, [])

  useEffect(() => {
    if (!visible) return
    const events = phrases ? ['phrase:changed'] as const : libraryEvents
    const listeners = events.map(event => listen(event, () => setRevision(value => value + 1)))
    return () => {
      for (const listener of listeners) void listener.then(unlisten => unlisten())
    }
  }, [visible, phrases])

  function execute(candidate: Candidate, instantSend: boolean) {
    if (executing.current) return
    executing.current = true
    const run = 'filePath' in candidate ? executeQuickMeme : executeQuickPhrase
    void run(candidate.id, instantSend).catch(showError).finally(() => {
      executing.current = false
    })
  }

  useLayoutEffect(() => {
    setResults([])
  }, [visible, phrases])

  useLayoutEffect(() => {
    setActive(0)
    setLoading(true)
    setError('')
    pending.current = null
    if (!visible || composing) return

    let cancelled = false
    const search = phrases ? searchPhrases : searchMemes
    const timer = window.setTimeout(() => {
      void search(query, 9).then(items => {
        if (cancelled) return
        setResults(items)
        setLoading(false)
        const action = pending.current
        if (action && items[action.index]) execute(items[action.index], action.instantSend)
      }, reason => {
        if (cancelled) return
        setResults([])
        setLoading(false)
        showError(reason)
      })
    }, query ? 70 : 0)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [visible, composing, phrases, query, revision])

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.nativeEvent.isComposing || composing || event.nativeEvent.keyCode === 229) return
    if (event.key === 'Escape') {
      event.preventDefault()
      hide()
      return
    }
    if (event.ctrlKey || event.metaKey) return

    function select(index: number, instantSend: boolean) {
      event.preventDefault()
      if (event.repeat) return
      // 连续输入关键词和直发键时，只执行本次搜索的结果。
      if (loading) {
        pending.current = { index, instantSend }
        return
      }
      if (results[index]) execute(results[index], instantSend)
    }

    if (!event.altKey && event.key === settings.instantSendKey) return select(active, true)
    if (!event.shiftKey && (event.altKey || !query) && /^Digit[1-9]$/.test(event.code)) {
      return select(Number(event.code.slice(-1)) - 1, false)
    }
    if (event.altKey) return
    if (event.key === 'Enter') return select(active, event.shiftKey)

    const offsets: Record<string, number> = {
      ArrowUp: phrases ? -1 : -3,
      ArrowDown: phrases ? 1 : 3,
      ArrowLeft: phrases ? 0 : -1,
      ArrowRight: phrases ? 0 : 1,
    }
    const offset = offsets[event.key]
    if (!offset) return
    event.preventDefault()
    if (!loading && results[active + offset]) setActive(active + offset)
  }

  return (
    <div className="quick" onMouseDown={event => {
      if (event.target !== input.current) event.preventDefault()
    }}>
      <header>
        <SearchOutlined />
        <input ref={input} role="combobox" aria-label="搜索表情或快捷短语"
          aria-controls="candidates" aria-expanded={visible} aria-autocomplete="list"
          aria-activedescendant={results.length ? `candidate-${active}` : undefined}
          placeholder={`搜索表情，输入 ${settings.phrasePrefix} 切换快捷短语`}
          autoComplete="off" spellCheck={false} value={text}
          onChange={event => setText(event.target.value)}
          onCompositionStart={() => setComposing(true)}
          onCompositionEnd={() => setComposing(false)}
          onKeyDown={onKeyDown} />
        {phrases && <span className="quick-mode"><MessageOutlined /> 快捷短语</span>}
        <kbd>Esc</kbd>
      </header>

      <div id="candidates" role="listbox" aria-label={phrases ? '快捷短语' : '表情'} aria-busy={loading}
        className={phrases ? 'quick-phrases' : 'quick-memes'}>
        {results.map((item, index) => (
          <button key={item.id} id={`candidate-${index}`} role="option" tabIndex={-1}
            aria-selected={active === index} disabled={loading}
            onMouseMove={() => setActive(index)}
            onClick={() => execute(item, false)}>
            <kbd>{index + 1}</kbd>
            {'filePath' in item ? (
              <>
                <img src={`${convertFileSrc(item.filePath)}?v=${item.sha256}`} alt="" draggable={false} />
                <strong title={item.title}>{item.title}</strong>
                <span title={item.category}>{item.category}</span>
              </>
            ) : (
              <>
                <strong title={item.title}>{item.title}</strong>
                <span title={item.preview}>{item.preview}</span>
                {item.variantCount > 1 && <small>随机 {item.variantCount} 条</small>}
              </>
            )}
          </button>
        ))}
        {!loading && !error && !results.length && (
          <div className="quick-empty" role="status">
            {phrases ? <MessageOutlined /> : <PictureOutlined />}
            {query ? '没有匹配的结果' : phrases ? '暂无快捷短语' : '暂无表情'}
          </div>
        )}
      </div>

      <footer>
        {error ? <span role="alert" title={error}>{error}</span> : (
          <>
            <span><kbd>{query ? 'Alt + 1–9' : '1–9'}</kbd> 速选</span>
            <span><kbd>{phrases ? '↑ ↓' : '← ↑ ↓ →'}</kbd> 选择</span>
            <span><kbd>Enter</kbd> {settings.autoPaste ? '粘贴' : '复制'}</span>
            <span><kbd>{settings.instantSendKey}</kbd> 直发</span>
          </>
        )}
      </footer>
    </div>
  )
}
