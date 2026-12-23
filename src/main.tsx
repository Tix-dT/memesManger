import { getVersion } from '@tauri-apps/api/app'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Badge } from 'antd'
import { useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { FloatWindow } from './FloatWindow'
import './style.css'

function WindowPage() {
  const [version, setVersion] = useState('')
  useEffect(() => {
    if (!isTauri()) return
    void getVersion().then(setVersion)
    const current = getCurrentWindow()
    if (current.label !== 'main') return
    const listener = current.onCloseRequested(event => {
      event.preventDefault()
      return current.hide()
    })
    return () => { void listener.then(unlisten => unlisten()) }
  }, [])

  const connection = version ? `Tauri 已连接 · v${version}` : 'Tauri 未连接'
  return (
    <main>
      <h1>{location.hash === '#quick' ? '快捷候选' : '主界面'}</h1>
      <Badge status={version ? 'success' : 'default'} text={connection} />
    </main>
  )
}

createRoot(document.getElementById('root')!).render(
  location.hash === '#float' ? <FloatWindow /> : <WindowPage />,
)
