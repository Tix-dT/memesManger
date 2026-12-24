import { MessageOutlined, PictureOutlined, SearchOutlined } from '@ant-design/icons'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Fragment, useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import {
  executeQuickMeme, executeQuickPhrase, focusQuickWindow, hideQuickWindow, invoke, listen,
  searchMemes, searchPhrases,
} from './api'
import { imageSrc, libraryEvents } from './library'
import type { Events, Meme, PhraseResult, Settings } from './types/contract'
import './quick.css'

type Candidate = Meme | PhraseResult
type QuickSettings = Pick<Settings, 'phrasePrefix' | 'instantSendKey' | 'autoPaste'>

export function QuickWindow() {
  const input = useRef<HTMLInputElement>(null)
  const candidates = useRef<HTMLDivElement>(null)
  const [settings, setSettings] = useState<QuickSettings>({
    phrasePrefix: '/', instantSendKey: '\\', autoPaste: true,
  })
  const [visible, setVisible] = useState(false)
  const [noActivate, setNoActivate] = useState(false)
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

  const open = useEffectEvent((payload: Events['quick:open']) => {
    setNoActivate(payload.noActivate)
    setText(payload.mode === 'phrase' ? settings.phrasePrefix : '')
    setComposing(false)
    setVisible(true)
  })

  const onQuickKey = useEffectEvent((payload: Events['quick:key']) => {
    if (visible && noActivate) handleKey(payload)
  })

  const onFocusChanged = useEffectEvent((focused: boolean) => {
    if (!noActivate && !focused) setVisible(false)
  })

  useEffect(() => {
    if (!isTauri()) return
    const listeners = [
      listen('quick:open', payload => open(payload)),
      listen('quick:close', () => setVisible(false)),
      listen('quick:key', payload => onQuickKey(payload)),
      getCurrentWindow().onFocusChanged(({ payload }) => onFocusChanged(payload)),
      listen('settings:changed', setSettings),
    ]
    void invoke('get_settings').then(setSettings, showError)
    return () => {
      for (const listener of listeners) void listener.then(unlisten => unlisten())
    }
  }, [])

  useLayoutEffect(() => {
    if (visible && !noActivate) input.current!.focus()
  }, [visible, noActivate])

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
    candidates.current!.scrollTop = 0
    setActive(0)
    setLoading(true)
    setError('')
    pending.current = null
    if (!visible || composing) return

    let cancelled = false
    const search = phrases ? searchPhrases : searchMemes
    const timer = window.setTimeout(() => {
      void search(query).then(items => {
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

  function handleKey({ key, code, alt, shift }: Events['quick:key'], repeat = false) {
    if (key === 'Escape') {
      void hideQuickWindow().catch(showError)
      return true
    }

    function select(index: number, instantSend: boolean) {
      if (repeat) return true
      // 连续输入关键词和直发键时，只执行本次搜索的结果。
      if (loading) {
        pending.current = { index, instantSend }
        return true
      }
      if (results[index]) execute(results[index], instantSend)
      return true
    }

    if (!alt && key === settings.instantSendKey) return select(active, true)
    if (!shift && (alt || !query) && /^Digit[1-9]$/.test(code)) {
      return select(Number(code.slice(-1)) - 1, false)
    }
    if (alt) return false
    if (key === 'Enter') return select(active, shift)
    if (noActivate && key === 'Backspace') {
      setText(value => value.slice(0, -1))
      return true
    }
    if (noActivate && key.length === 1) {
      setText(value => value + key)
      return true
    }

    const offsets: Record<string, number> = {
      ArrowUp: phrases ? -1 : -3,
      ArrowDown: phrases ? 1 : 3,
      ArrowLeft: phrases ? 0 : -1,
      ArrowRight: phrases ? 0 : 1,
    }
    const offset = offsets[key]
    if (!offset) return false
    const next = active + offset
    if (!loading && results[next]) {
      setActive(next)
      document.getElementById(`candidate-${next}`)!.scrollIntoView({ block: 'nearest' })
    }
    return true
  }

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.nativeEvent.isComposing || composing || event.nativeEvent.keyCode === 229) return
    if (event.ctrlKey || event.metaKey) return
    if (handleKey({
      key: event.key, code: event.code, alt: event.altKey, shift: event.shiftKey,
    }, event.repeat)) event.preventDefault()
  }

  const searchProps = {
    role: 'combobox',
    'aria-label': '搜索表情或快捷短语',
    'aria-controls': 'candidates',
    'aria-expanded': visible,
    'aria-autocomplete': 'list',
    'aria-activedescendant': results.length ? `candidate-${active}` : undefined,
  } as const

  return (
    <div className="quick" onMouseDown={event => {
      if (event.target !== input.current) event.preventDefault()
    }}>
      <header>
        <SearchOutlined />
        {noActivate && visible ? (
          <div {...searchProps} className="quick-typing">
            {text ? <span>{text}</span> : `直接敲拼音或首字母搜索，输入 ${settings.phrasePrefix} 切换快捷短语`}
          </div>
        ) : (
          <input {...searchProps} ref={input}
            placeholder={`搜索表情，输入 ${settings.phrasePrefix} 切换快捷短语`}
            autoComplete="off" spellCheck={false} value={text}
            onChange={event => setText(event.target.value)}
            onCompositionStart={() => setComposing(true)}
            onCompositionEnd={() => setComposing(false)}
            onKeyDown={onKeyDown} />
        )}
        {phrases && <span className="quick-mode"><MessageOutlined /> 快捷短语</span>}
        {noActivate && (
          <button className="quick-ime" title="切换到输入法模式打汉字（原窗口会暂时失焦）"
            onClick={() => focusQuickWindow().then(() => setNoActivate(false), showError)}>
            输入法
          </button>
        )}
        <kbd>Esc</kbd>
      </header>

      <div ref={candidates} id="candidates" role="listbox" aria-label={phrases ? '快捷短语' : '表情'} aria-busy={loading}
        className={phrases ? 'quick-phrases' : 'quick-memes'}>
        {results.map((item, index) => (
          <Fragment key={item.id}>
            {index === 9 && (
              <div className="quick-divider" role="presentation">
                更多{phrases ? '短语' : '表情'} · 按使用频率排序
              </div>
            )}
            <button id={`candidate-${index}`} role="option" tabIndex={-1}
              aria-selected={active === index} disabled={loading}
              onMouseMove={() => setActive(index)}
              onClick={() => execute(item, false)}>
              {index < 9 && <kbd>{index + 1}</kbd>}
              {'filePath' in item ? (
                <>
                  <img src={imageSrc(item)} loading="lazy" decoding="async" alt="" draggable={false} />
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
          </Fragment>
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
