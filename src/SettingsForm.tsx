import { FolderOpenOutlined, ReloadOutlined, SaveOutlined } from '@ant-design/icons'
import { open } from '@tauri-apps/plugin-dialog'
import {
  Alert, App, AutoComplete, Button, Card, Descriptions, Flex, Form, Image, Input, InputNumber,
  Modal, Radio, Select, Switch,
} from 'antd'
import { useEffect, useRef, useState } from 'react'
import { invoke, testAiConnection } from './api'
import { imageFilters } from './library'
import type { AiImageTest, Settings } from './types/contract'

interface SettingsProps {
  settings: Settings
  showError: (error: unknown) => void
}

export default function SettingsForm({ settings, showError }: SettingsProps) {
  const { message } = App.useApp()
  const [form] = Form.useForm<Settings>()
  const aiBaseUrl = Form.useWatch('aiBaseUrl', form)
  const aiApiKey = Form.useWatch('aiApiKey', form)
  const canFetchModels = aiBaseUrl?.trim() && aiApiKey?.trim()
  const [models, setModels] = useState<string[] | 'loading'>()
  const [modelQuery, setModelQuery] = useState('')
  const modelRequest = useRef(0)
  const [testing, setTesting] = useState<'text' | 'image'>()
  const [imageTest, setImageTest] = useState<AiImageTest>()
  const [result, setResult] = useState<{ type: 'success' | 'error'; text: string }>()
  const previous = useRef(settings)

  useEffect(() => {
    // 拖动悬浮窗也会广播设置，只同步实际变化的字段，保留正在编辑的值。
    for (const key of Object.keys(settings) as (keyof Settings)[]) {
      if (settings[key] !== previous.current[key]) form.setFieldValue(key, settings[key])
    }
    previous.current = settings
  }, [settings, form])

  useEffect(() => {
    modelRequest.current++
    setModels(undefined)
  }, [aiBaseUrl, aiApiKey])

  function fetchModels(manual: boolean) {
    const request = ++modelRequest.current
    setModels('loading')
    void invoke('list_ai_models', { aiBaseUrl, aiApiKey }).then(
      ids => {
        if (request !== modelRequest.current) return
        setModels(ids)
        if (!ids.length) void message.info('服务未返回可用模型，可手动输入模型名')
        if (manual && ids.length) void message.success(`已获取 ${ids.length} 个模型`)
      },
      error => {
        if (request !== modelRequest.current) return
        setModels([])
        showError(error)
      },
    )
  }

  function testAi(path?: string) {
    setResult(undefined)
    setTesting(path ? 'image' : 'text')
    const values = form.getFieldsValue()
    const connection = { aiBaseUrl: values.aiBaseUrl, aiApiKey: values.aiApiKey, aiModel: values.aiModel }
    const request = path
      ? invoke('test_ai_image', { connection, prompt: values.aiPrompt, path }).then(setImageTest)
      : testAiConnection(connection).then(response =>
        setResult({ type: 'success', text: `${response.message}（${response.elapsedMs} ms）` }))
    void request.catch(error => setResult({ type: 'error', text: String(error) }))
      .finally(() => setTesting(undefined))
  }

  function chooseTestImage() {
    void open({ title: '选择发给 AI 的测试图片（不会入库）', filters: imageFilters }).then(path => {
      if (path) testAi(path)
    }, showError)
  }

  return (
    <Form<Settings> form={form} layout="vertical" className="settings" initialValues={settings}
      onFinish={values => invoke('update_settings', { settings: { ...settings, ...values } })
        .then(() => message.success('设置已保存'), showError)}>
      <header className="section-heading">
        <h1>软件设置</h1>
        <Button type="primary" icon={<SaveOutlined />} htmlType="submit">保存设置</Button>
      </header>
      <Card title="快捷键设置" size="small">
        <div className="setting-pair">
          {(['quickHotkey', 'clipboardHotkey'] as const).map(name => (
            <Form.Item key={name} name={name} label={name === 'quickHotkey' ? '唤起快捷面板快捷键' : '剪贴板一键收藏快捷键'}>
              <Input readOnly placeholder="按下组合键" onFocus={event => event.target.select()}
                onKeyDown={event => {
                  if (event.key === 'Tab') return
                  event.preventDefault()
                  if (['Control', 'Shift', 'Alt', 'Meta'].includes(event.key)) return
                  form.setFieldValue(name, [
                    event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift',
                    event.metaKey && 'Super', event.code.replace(/^(Key|Digit)/, ''),
                  ].filter(Boolean).join('+'))
                }} />
            </Form.Item>
          ))}
        </div>
      </Card>
      <Card title="快捷面板行为" size="small">
        <Form.Item name="quickNoActivate" label="不抢占目标窗口焦点" valuePropName="checked"
          extra="开启后呼出和选图不会让悬浮输入框等软件失焦，可直接敲拼音或首字母搜索；需要打汉字时可在面板右上角临时切换输入法。">
          <Switch />
        </Form.Item>
        <div className="setting-pair">
          <Form.Item name="phrasePrefix" label="短语切换前缀" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="instantSendKey" label="直发触发键" rules={[{ required: true }]}><Input maxLength={1} /></Form.Item>
          <Form.Item name="chatSendKey" label="聊天软件发送键">
            <Select options={[{ value: 'Enter' }, { value: 'Ctrl+Enter' }]} />
          </Form.Item>
          <Form.Item name="autoPaste" label="选中自动粘贴" valuePropName="checked"><Switch /></Form.Item>
          <Form.Item name="pasteDelayMs" label="粘贴延时（ms）" rules={[{ required: true }]}>
            <InputNumber min={0} precision={0} />
          </Form.Item>
          <Form.Item name="sendDelayMs" label="发送延时（ms）" rules={[{ required: true }]}>
            <InputNumber min={0} precision={0} />
          </Form.Item>
        </div>
      </Card>
      <Card title="悬浮窗与常规" size="small">
        <div className="setting-pair">
          <Form.Item name="floatVisible" label="显示悬浮窗" valuePropName="checked"><Switch /></Form.Item>
          <Form.Item name="autostart" label="开机自启" valuePropName="checked"><Switch /></Form.Item>
        </div>
        <Form.Item label="当前数据目录">
          <Flex gap={10}>
            <Input readOnly value={settings.dataDir} />
            <Button icon={<FolderOpenOutlined />} onClick={() => invoke('open_data_dir').catch(showError)}>打开目录</Button>
          </Flex>
        </Form.Item>
      </Card>
      <Card title="大模型（AI 分类）" size="small">
        <Form.Item name="aiMode" label="拖入图片后">
          <Radio.Group options={[
            { value: 'ask', label: '弹窗询问' }, { value: 'auto', label: '静默自动' },
            { value: 'off', label: '仅保存不调用' },
          ]} />
        </Form.Item>
        <div className="setting-pair">
          <Form.Item name="aiBaseUrl" label="Base URL"><Input placeholder="https://…/v1" /></Form.Item>
          <Form.Item name="aiApiKey" label="API Key"><Input.Password autoComplete="off" /></Form.Item>
        </div>
        <Form.Item label="模型" htmlFor="aiModel">
          <Flex gap={10}>
            <Form.Item name="aiModel" noStyle>
              <AutoComplete placeholder="搜索或手动输入模型名" style={{ flex: 1, minWidth: 0 }}
                onFocus={() => {
                  if (!models && canFetchModels) fetchModels(false)
                }}
                notFoundContent={models === 'loading' ? '正在获取模型…' : null}
                showSearch={{ onSearch: setModelQuery, filterOption: false }}
                onBlur={() => setModelQuery('')} onSelect={() => setModelQuery('')}
                options={Array.isArray(models) ? models
                  .filter(id => id.toLowerCase().includes(modelQuery.toLowerCase()))
                  .map(value => ({ value })) : []} />
            </Form.Item>
            <Button icon={<ReloadOutlined />} loading={models === 'loading'}
              disabled={!canFetchModels} onClick={() => fetchModels(true)}>
              {Array.isArray(models) ? '刷新模型' : '获取模型'}
            </Button>
          </Flex>
        </Form.Item>
        <Form.Item name="aiPrompt" label="自定义分类提示词"><Input.TextArea rows={3} /></Form.Item>
        <Flex gap={12} align="center">
          <Button loading={testing === 'text'} disabled={testing === 'image'} onClick={() => testAi()}>
            测试连接
          </Button>
          <Button loading={testing === 'image'} disabled={testing === 'text'} onClick={chooseTestImage}>
            测试图片识别
          </Button>
          {result && <Alert type={result.type} title={result.text} showIcon />}
        </Flex>
      </Card>
      {imageTest && (
        <Modal open centered title={`图片识别结果（${imageTest.elapsedMs} ms）`} width={780}
          footer={null} onCancel={() => setImageTest(undefined)}>
          <Flex gap={24} align="center">
            <Image src={imageTest.preview.url} alt="发给 AI 的图片" width={340}
              styles={{ image: { maxHeight: '58vh', objectFit: 'contain' } }} />
            <Descriptions column={1} size="small" colon={false} style={{ flex: 1, minWidth: 0, userSelect: 'text' }}
              items={[
                { label: '模型', children: imageTest.model },
                { label: '图片', children: imageTest.preview.frameCount > 1
                  ? `GIF · 抽取 ${imageTest.preview.frameCount} 帧` : '单帧' },
                { label: '标题', children: imageTest.classification.title },
                { label: '分类', children: imageTest.classification.category },
                { label: '标签', children: imageTest.classification.tags.join('、') },
                { label: '关键词', children: imageTest.classification.keywordsEn.join(', ') },
                { label: '描述', children: imageTest.classification.description },
              ]} />
          </Flex>
        </Modal>
      )}
    </Form>
  )
}
