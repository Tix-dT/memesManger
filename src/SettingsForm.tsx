import { FolderOpenOutlined, ReloadOutlined, SaveOutlined } from '@ant-design/icons'
import { Alert, App, AutoComplete, Button, Card, Flex, Form, Input, InputNumber, Radio, Select, Switch } from 'antd'
import { useEffect, useRef, useState } from 'react'
import { invoke, testAiConnection } from './api'
import type { Settings } from './types/contract'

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
  const [testing, setTesting] = useState(false)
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

  function testConnection() {
    setTesting(true)
    setResult(undefined)
    const values = form.getFieldsValue()
    void testAiConnection({
      aiBaseUrl: values.aiBaseUrl, aiApiKey: values.aiApiKey, aiModel: values.aiModel,
    }).then(
      response => setResult({ type: 'success', text: `${response.message}（${response.elapsedMs} ms）` }),
      error => setResult({ type: 'error', text: String(error) }),
    ).finally(() => setTesting(false))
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
          <Button loading={testing} onClick={testConnection}>测试连接</Button>
          {result && <Alert type={result.type} title={result.text} showIcon />}
        </Flex>
      </Card>
    </Form>
  )
}
