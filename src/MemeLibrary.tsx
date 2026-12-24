import {
  DeleteOutlined, EditOutlined, FolderOpenOutlined, PlusOutlined, ReloadOutlined,
  RobotOutlined, SearchOutlined, SnippetsOutlined,
} from '@ant-design/icons'
import { open } from '@tauri-apps/plugin-dialog'
import { App, Button, Card, Empty, Flex, Form, Input, Modal, Popconfirm, Select, Tag, Tooltip } from 'antd'
import { useState } from 'react'
import { classifyMemeWithAi, invoke } from './api'
import { editableFields, imageFilters, imageSrc, sortOptions, type useLibrary } from './library'
import type { Meme, MemeEdit, MemeSort } from './types/contract'

interface LibraryProps {
  library: ReturnType<typeof useLibrary>
  query: string
  setQuery: (text: string) => void
  sort: MemeSort
  setSort: (sort: MemeSort) => void
  importFiles: (paths: string[]) => void
  showError: (error: unknown) => void
}

function AiBadge({ meme, busy }: { meme: Meme; busy: boolean }) {
  if (busy) return <Tag color="processing">识别中</Tag>
  if (meme.aiStatus === 'done') return <Tag color="success">已完成</Tag>
  if (meme.aiStatus === 'failed') {
    return <Tooltip title={meme.aiError}><Tag color="error">识别失败</Tag></Tooltip>
  }
  return null
}

export default function MemeLibrary({
  library, query, setQuery, sort, setSort, importFiles, showError,
}: LibraryProps) {
  const { message } = App.useApp()
  const [editing, setEditing] = useState<Meme>()
  const folders = library.categories.map(folder => ({ value: folder.name, label: folder.name }))

  function chooseFiles() {
    void open({ multiple: true, filters: imageFilters }).then(paths => {
      if (paths) importFiles(paths)
    }, showError)
  }

  return (
    <>
      <header className="section-heading">
        <h1>表情库</h1>
        <Flex wrap gap={8}>
          <Button icon={<SnippetsOutlined />} onClick={() => invoke('import_meme_from_clipboard')
            .then(item => message.success(item.deduplicated ? '表情已存在' : '已保存'), showError)}>
            从剪贴板导入
          </Button>
          <Button type="primary" icon={<PlusOutlined />} onClick={chooseFiles}>导入本地图片</Button>
        </Flex>
      </header>
      <Flex gap={10} wrap align="center" className="filters">
        <Select aria-label="分类筛选" style={{ width: 152 }} value={library.category}
          options={[{ value: '', label: '全部分类' }, ...folders]} onChange={library.setCategory} />
        <Select aria-label="排序方式" style={{ width: 124 }} value={sort}
          options={sortOptions} onChange={setSort} />
        <Input allowClear prefix={<SearchOutlined />} placeholder="搜索标题、标签、关键词或拼音"
          value={query} onChange={event => setQuery(event.target.value)} />
        <Button icon={<ReloadOutlined />} onClick={() => invoke('rescan_library')
          .then(report => message.success(`新增 ${report.added} 张，更新 ${report.updated} 张，移除 ${report.removed} 张`), showError)}>
          刷新目录
        </Button>
        <Button icon={<FolderOpenOutlined />} onClick={() => invoke('open_data_dir').catch(showError)}>打开文件夹</Button>
      </Flex>
      {!library.memes.length && <Empty description={query || library.category ? '没有匹配的表情' : '拖入图片或从剪贴板导入'} />}
      <div className="library-cards">
        {library.memes.map(meme => {
          const busy = library.recognizing.has(meme.id)
          const terms = [...new Set([...meme.tags, ...meme.keywords])].join(' · ')
          return (
            <Card key={meme.id} size="small" cover={
              <button className="thumbnail" title={`复制「${meme.title}」到剪贴板`}
                onClick={() => invoke('copy_meme_to_clipboard', { id: meme.id })
                  .then(() => message.success('已复制到剪贴板'), showError)}>
                <img src={imageSrc(meme)} alt={meme.title} loading="lazy" decoding="async" draggable={false} />
                <AiBadge meme={meme} busy={busy} />
              </button>
            }>
              <Flex align="center" justify="space-between" gap={6}>
                <strong className="truncate" title={meme.title}>{meme.title}</strong>
                <Tag className="truncate" color="blue" title={meme.category}>{meme.category}</Tag>
              </Flex>
              <div className="terms truncate" title={terms}>{terms}</div>
              <Flex justify="space-between" align="center">
                <Button size="small" type="text" icon={<EditOutlined />} onClick={() => setEditing(meme)}>编辑</Button>
                <Button size="small" type="text" icon={<RobotOutlined />} loading={busy}
                  onClick={() => classifyMemeWithAi(meme.id).then(result => message.success(`已归类至 ${result.category}`), showError)}>
                  AI 识别
                </Button>
                <Popconfirm title={`删除「${meme.title}」？`} description="同时删除表情库中的本地图片文件。"
                  okText="删除" okButtonProps={{ danger: true }}
                  onConfirm={() => invoke('delete_meme', { id: meme.id }).catch(showError)}>
                  <Button size="small" type="text" danger icon={<DeleteOutlined />} title="删除表情" />
                </Popconfirm>
              </Flex>
            </Card>
          )
        })}
      </div>
      {editing && (
        <Modal open title="编辑表情" okText="保存" okButtonProps={{ htmlType: 'submit', form: 'edit-meme' }}
          onCancel={() => setEditing(undefined)}>
          <Form<MemeEdit> id="edit-meme" layout="vertical" initialValues={editing}
            onFinish={values => invoke('update_meme', { meme: { ...editableFields(editing), ...values } })
              .then(() => setEditing(undefined), showError)}>
            <Form.Item label="标题" name="title" rules={[{ required: true, whitespace: true }]}><Input /></Form.Item>
            <Form.Item label="分类" name="category" extra="修改分类会将原图移到对应文件夹。">
              <Select options={folders} />
            </Form.Item>
            <Form.Item label="标签" name="tags"><Select mode="tags" tokenSeparators={[',', '，']} /></Form.Item>
            <Form.Item label="关键词" name="keywords"><Select mode="tags" tokenSeparators={[',', '，']} /></Form.Item>
          </Form>
        </Modal>
      )}
    </>
  )
}
