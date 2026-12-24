import {
  FolderOutlined, MessageOutlined, PictureOutlined, SettingOutlined, SmileFilled, UploadOutlined,
} from '@ant-design/icons'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { App, ConfigProvider, Layout, Menu } from 'antd'
import zhCN from 'antd/locale/zh_CN'
import { lazy, Suspense, useDeferredValue, useEffect, useState } from 'react'
import { invoke, listen, listPhrases } from './api'
import { batchMessage, useLibrary } from './library'
import type { Phrase, Settings } from './types/contract'

const MemeLibrary = lazy(() => import('./MemeLibrary'))
const Categories = lazy(() => import('./Management').then(module => ({ default: module.Categories })))
const Phrases = lazy(() => import('./Management').then(module => ({ default: module.Phrases })))
const SettingsForm = lazy(() => import('./SettingsForm'))

const sections = [
  { key: 'memes', icon: <PictureOutlined />, label: '表情库' },
  { key: 'categories', icon: <FolderOutlined />, label: '分类管理' },
  { key: 'phrases', icon: <MessageOutlined />, label: '快捷短语' },
  { key: 'settings', icon: <SettingOutlined />, label: '软件设置' },
]

function Dashboard() {
  const { message } = App.useApp()
  const [section, setSection] = useState('memes')
  const [query, setQuery] = useState('')
  const [phrases, setPhrases] = useState<Phrase[]>([])
  const [settings, setSettings] = useState<Settings>()
  const [dragging, setDragging] = useState(false)
  const library = useLibrary(showError, useDeferredValue(query))

  function showError(error: unknown) {
    void message.error(String(error))
  }

  function importFiles(paths: string[]) {
    void invoke('import_meme_files', { paths }).then(report => {
      void message.open({ type: report.failed.length ? 'warning' : 'success', content: batchMessage(report) })
    }, showError)
  }

  useEffect(() => {
    if (!isTauri()) return
    const current = getCurrentWindow()
    const listeners = [
      current.onCloseRequested(event => {
        event.preventDefault()
        return current.hide()
      }),
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (payload.type === 'over') return
        setDragging(payload.type === 'enter')
        if (payload.type === 'drop' && payload.paths.length) importFiles(payload.paths)
      }),
      listen('phrase:changed', setPhrases),
      listen('settings:changed', setSettings),
    ]
    void listPhrases().then(setPhrases, showError)
    void invoke('get_settings').then(setSettings, showError)
    return () => {
      for (const listener of listeners) void listener.then(unlisten => unlisten())
    }
  }, [])

  return (
    <Layout className="dashboard">
      <Layout.Sider width={180} theme="light">
        <div className="brand"><SmileFilled />表情管家</div>
        <Menu mode="inline" items={sections} selectedKeys={[section]} onClick={item => setSection(item.key)} />
      </Layout.Sider>
      <Layout.Content key={section}>
        <Suspense>
          {section === 'memes' && (
            <MemeLibrary library={library} query={query} setQuery={setQuery} importFiles={importFiles}
              showError={showError} />
          )}
          {section === 'categories' && <Categories categories={library.categories} showError={showError} />}
          {section === 'phrases' && <Phrases phrases={phrases} showError={showError} />}
          {section === 'settings' && settings && <SettingsForm settings={settings} showError={showError} />}
        </Suspense>
      </Layout.Content>
      {dragging && <div className="drop-target"><UploadOutlined />松开以导入图片</div>}
    </Layout>
  )
}

export default function MainWindow() {
  return (
    <ConfigProvider locale={zhCN} theme={{ token: {
      colorPrimary: '#245cde', colorBgLayout: '#f5f7fb', colorText: '#192843', borderRadius: 8,
      fontFamily: '"Microsoft YaHei", sans-serif',
    } }}>
      <App><Dashboard /></App>
    </ConfigProvider>
  )
}
