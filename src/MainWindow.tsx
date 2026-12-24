import {
  FolderOutlined, MessageOutlined, PictureOutlined, SettingOutlined, SmileFilled, UploadOutlined,
} from '@ant-design/icons'
import { isTauri } from '@tauri-apps/api/core'
import { App, ConfigProvider, Layout, Menu } from 'antd'
import zhCN from 'antd/locale/zh_CN'
import { lazy, Suspense, useDeferredValue, useEffect, useState } from 'react'
import { invoke, listen, listPhrases } from './api'
import { batchMessage, useLibrary } from './library'
import type { ImportReport, MemeSort, Phrase, Settings } from './types/contract'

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
  const [sort, setSort] = useState<MemeSort>('smart')
  const [phrases, setPhrases] = useState<Phrase[]>([])
  const [settings, setSettings] = useState<Settings>()
  const [dragging, setDragging] = useState(false)
  const library = useLibrary(showError, useDeferredValue(query), sort)

  function showError(error: unknown) {
    void message.error(String(error))
  }

  function showImportResult(report: ImportReport) {
    void message.open({ type: report.failed.length ? 'warning' : 'success', content: batchMessage(report) })
  }

  function importFiles(paths: string[]) {
    void invoke('import_meme_files', { paths }).then(showImportResult, showError)
  }

  useEffect(() => {
    if (!isTauri()) return
    const listeners = [
      listen('drag:hover', ({ active }) => setDragging(active)),
      listen('drag:result', showImportResult),
      listen('phrase:changed', setPhrases),
      listen('settings:changed', setSettings),
    ]
    void invoke('attach_drop_target').catch(showError)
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
            <MemeLibrary library={library} query={query} setQuery={setQuery} sort={sort} setSort={setSort}
              importFiles={importFiles} showError={showError} />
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
