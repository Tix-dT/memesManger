import { FolderFilled, MinusCircleOutlined, PlusOutlined } from '@ant-design/icons'
import { Badge, Button, Flex, Form, Input, Modal, Popconfirm, Select, Table, Tag } from 'antd'
import { useState } from 'react'
import { deletePhrase, invoke, upsertPhrase } from './api'
import type { Category, Phrase, PhraseEdit } from './types/contract'

type Feedback = { showError: (error: unknown) => void }

export function Categories({ categories, showError }: Feedback & { categories: Category[] }) {
  const [editing, setEditing] = useState<string>()
  return (
    <>
      <header className="section-heading">
        <h1>分类管理</h1>
        <Button type="primary" icon={<PlusOutlined />} onClick={() => setEditing('')}>新建分类</Button>
      </header>
      <Table<Category> rowKey="name" dataSource={categories} pagination={false} columns={[
        { title: '分类文件夹', render: (_, folder) => <><FolderFilled className="folder-icon" />{folder.name}</> },
        { title: '表情数量', dataIndex: 'count', width: 160 },
        {
          title: '操作', width: 180, render: (_, folder) => folder.name !== '未分类' && (
            <Flex>
              <Button type="link" onClick={() => setEditing(folder.name)}>重命名</Button>
              <Popconfirm title={`删除分类「${folder.name}」？`} description="该文件夹内的图片将移入「未分类」。"
                okText="删除" okButtonProps={{ danger: true }}
                onConfirm={() => invoke('delete_category', { name: folder.name }).catch(showError)}>
                <Button type="link" danger>删除</Button>
              </Popconfirm>
            </Flex>
          ),
        },
      ]} />
      {editing !== undefined && (
        <Modal open title={editing ? '重命名分类' : '新建分类'} okText="保存" onCancel={() => setEditing(undefined)}
          okButtonProps={{ htmlType: 'submit', form: 'edit-category' }}>
          <Form<{ name: string }> id="edit-category" layout="vertical" initialValues={{ name: editing }}
            onFinish={({ name }) => {
              const save = editing
                ? invoke('rename_category', { oldName: editing, newName: name })
                : invoke('create_category', { name })
              void save.then(() => setEditing(undefined), showError)
            }}>
            <Form.Item name="name" label="文件夹名称" rules={[{ required: true, whitespace: true }]}><Input autoFocus /></Form.Item>
          </Form>
        </Modal>
      )}
    </>
  )
}

export function Phrases({ phrases, showError }: Feedback & { phrases: Phrase[] }) {
  const [editing, setEditing] = useState<PhraseEdit>()
  return (
    <>
      <header className="section-heading">
        <h1>快捷短语</h1>
        <Button type="primary" icon={<PlusOutlined />}
          onClick={() => setEditing({ id: null, title: '', keywords: [], variants: [''] })}>新增短语</Button>
      </header>
      <Table<Phrase> rowKey="id" dataSource={phrases} pagination={false} columns={[
        { title: '标题', dataIndex: 'title', width: '20%' },
        { title: '搜索关键词', width: '24%', render: (_, phrase) => (
          <Flex gap={4} wrap>{phrase.keywords.map(word => <Tag key={word}>{word}</Tag>)}</Flex>
        ) },
        { title: '候选条数', width: 100, render: (_, phrase) => (
          <Badge count={phrase.variants.length} color="#245cde" />
        ) },
        { title: '示例文案', ellipsis: true, render: (_, phrase) => phrase.variants[0] },
        {
          title: '操作', width: 160, render: (_, phrase) => (
            <Flex>
              <Button type="link" onClick={() => setEditing(phrase)}>编辑</Button>
              <Popconfirm title={`删除短语「${phrase.title}」及全部候选文案？`} okText="删除"
                okButtonProps={{ danger: true }} onConfirm={() => deletePhrase(phrase.id).catch(showError)}>
                <Button type="link" danger>删除</Button>
              </Popconfirm>
            </Flex>
          ),
        },
      ]} />
      {editing && (
        <Modal open title={editing.id ? '编辑短语' : '新增短语'} okText="保存" onCancel={() => setEditing(undefined)}
          okButtonProps={{ htmlType: 'submit', form: 'edit-phrase' }}>
          <Form<PhraseEdit> id="edit-phrase" layout="vertical" initialValues={editing}
            onFinish={values => upsertPhrase({ ...values, id: editing.id }).then(() => setEditing(undefined), showError)}>
            <Form.Item name="title" label="标题" rules={[{ required: true, whitespace: true }]}><Input autoFocus /></Form.Item>
            <Form.Item name="keywords" label="搜索关键词"><Select mode="tags" tokenSeparators={[',', '，']} /></Form.Item>
            <Form.Item label="候选文案" extra="1 条为固定发送，多条则每次选中随机发送其中一条">
              <Form.List name="variants">
                {(fields, { add, remove }) => (
                  <>
                    {fields.map(field => (
                      <Flex key={field.key} align="start" gap={8}>
                        <Form.Item name={field.name} style={{ flex: 1, marginBottom: 10 }}>
                          <Input.TextArea autoSize={{ minRows: 2, maxRows: 5 }} />
                        </Form.Item>
                        <Button type="text" title="移除候选" icon={<MinusCircleOutlined />}
                          disabled={fields.length === 1} onClick={() => remove(field.name)} />
                      </Flex>
                    ))}
                    <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add('')}>添加候选</Button>
                  </>
                )}
              </Form.List>
            </Form.Item>
          </Form>
        </Modal>
      )}
    </>
  )
}
