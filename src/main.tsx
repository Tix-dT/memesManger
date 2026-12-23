import { SmileOutlined } from '@ant-design/icons'
import { getVersion } from '@tauri-apps/api/app'
import { isTauri } from '@tauri-apps/api/core'
import { Badge } from 'antd'
import { useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import './style.css'

function WindowPage() {
  const [version, setVersion] = useState('')
  useEffect(() => {
    if (isTauri()) void getVersion().then(setVersion)
  }, [])

  const connection = version ? `Tauri 已连接 · v${version}` : 'Tauri 未连接'
  if (location.hash === '#float') {
    return (
      <div className="ball" data-tauri-drag-region="deep" title={connection}>
        <SmileOutlined />
        悬浮窗
      </div>
    )
  }

  return (
    <main>
      <h1>{location.hash === '#quick' ? '快捷候选' : '主界面'}</h1>
      <Badge status={version ? 'success' : 'default'} text={connection} />
    </main>
  )
}

createRoot(document.getElementById('root')!).render(<WindowPage />)
