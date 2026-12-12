export type Locale = 'en' | 'zh';

export interface Dict {
  brandSub: string;
  navWorkspace: string;
  navBrain: string;
  navReader: string;
  navSettings: string;
  searchShortcut: string;
  liveConnected: string;
  reconnecting: string;
  mainTimeline: string;
  newBranch: string;
  renameThread: string;
  deleteThread: string;
  thinkingLabel: string;
  thinkingAuto: string;
  thinkingLow: string;
  thinkingMedium: string;
  thinkingHigh: string;
  thinkingOff: string;
  thinkingLockedHint: string;
  composerPlaceholder: string;
  send: string;
  stop: string;
  attachFile: string;
  copy: string;
  copied: string;
  regenerate: string;
  thinkingProgress: string;
  streamingReply: string;
  welcomeTitle: string;
  welcomeBody: string;
  setupModelCta: string;
  tryBrainCta: string;
  canvasTitle: string;
  canvasEmpty: string;
  openCanvas: string;
  close: string;
  preview: string;
  source: string;
  pendingApprovals: string;
  approve: string;
  reject: string;
  pendingProposals: string;
  mergeInto: string;
  dismiss: string;
  xrayToggle: string;
  xrayMemoryUsed: string;
  xrayNoMemory: string;
  xrayCacheHit: string;
  brainHeadline: string;
  brainSub: string;
  recallPlaceholder: string;
  runRecall: string;
  searching: string;
  addMemory: string;
  runConsolidate: string;
  consolidating: string;
  statMemories: string;
  statScenes: string;
  statHistory: string;
  statIndexed: string;
  statusInstant: string;
  statusMatched: string;
  statusNoMatch: string;
  memoryMatchesTitle: string;
  nodeInspector: string;
  nodeInspectorEmpty: string;
  pinnedSafeguard: string;
  edit: string;
  save: string;
  cancel: string;
  delete: string;
  historyLogTitle: string;
  historyLogEmpty: string;
  hotEditorTitle: string;
  hotEditorSub: string;
  savedToast: string;
  readerTitle: string;
  readerEmpty: string;
  settingsModelsTitle: string;
  settingsModelsSub: string;
  addModel: string;
  testConnection: string;
  testing: string;
  ready: string;
  keyNeeded: string;
  localNoKey: string;
  settingsMcpTitle: string;
  settingsMcpSub: string;
  addMcp: string;
  inspectTools: string;
  settingsSchedulerTitle: string;
  runNow: string;
  enabled: string;
  paused: string;
  settingsSkillsTitle: string;
  settingsSandboxTitle: string;
  settingsTracesTitle: string;
  onboardingTitle: string;
  onboardingSub: string;
  onboardingSkip: string;
  onboardingSave: string;
  cmdPlaceholder: string;
  unlockTitle: string;
  unlockSub: string;
  unlockButton: string;
  passwordPlaceholder: string;
  dragHint: string;
  resetView: string;
  devXrayMode: string;
}

const EN: Dict = {
  brandSub: 'Personal AI Companion',
  navWorkspace: 'Chat',
  navBrain: 'Memory',
  navReader: 'Library',
  navSettings: 'Settings',
  searchShortcut: 'Quick actions',
  liveConnected: 'Live sync active',
  reconnecting: 'Reconnecting…',
  mainTimeline: 'Main Timeline',
  newBranch: 'New branch',
  renameThread: 'Rename',
  deleteThread: 'Delete branch',
  thinkingLabel: 'Reasoning',
  thinkingAuto: 'Auto',
  thinkingLow: 'Light',
  thinkingMedium: 'Balanced',
  thinkingHigh: 'Deep',
  thinkingOff: 'Off',
  thinkingLockedHint: 'This model keeps deep reasoning enabled.',
  composerPlaceholder: 'Message Nova… (Enter to send, Shift+Enter for new line)',
  send: 'Send',
  stop: 'Stop',
  attachFile: 'Attach image or file',
  copy: 'Copy',
  copied: 'Copied',
  regenerate: 'Regenerate',
  thinkingProgress: 'Reasoning carefully…',
  streamingReply: 'Nova is writing…',
  welcomeTitle: 'Hello, I am Nova.',
  welcomeBody:
    'Your single-binary personal companion. Ask anything — relevant context and personal safeguards surface automatically while everyday greetings stay instant and lightweight.',
  setupModelCta: 'Connect a model',
  tryBrainCta: 'Explore Memory Graph',
  canvasTitle: 'Artifacts & Approvals',
  canvasEmpty:
    'Diagrams, interactive HTML drafts, and long-form outputs generated in chat open side-by-side here with live preview and source toggle.',
  openCanvas: 'Canvas',
  close: 'Close',
  preview: 'Preview',
  source: 'Source',
  pendingApprovals: 'Action Confirmation',
  approve: 'Approve',
  reject: 'Decline',
  pendingProposals: 'Memory Update Suggestions',
  mergeInto: 'Apply to',
  dismiss: 'Dismiss',
  xrayToggle: 'Insights',
  xrayMemoryUsed: 'recalled',
  xrayNoMemory: 'Direct reply',
  xrayCacheHit: 'Cache',
  brainHeadline: 'Living Memory Graph',
  brainSub: 'Drag nodes, zoom freely, or test how Nova surfaces context for any question.',
  recallPlaceholder: 'Try a question to watch relevant memories light up…',
  runRecall: 'Simulate Recall',
  searching: 'Recalling…',
  addMemory: 'New Memory',
  runConsolidate: 'Consolidate',
  consolidating: 'Consolidating memories…',
  statMemories: 'Active Memories',
  statScenes: 'Context Scenes',
  statHistory: 'Superseded Log',
  statIndexed: 'Indexed Records',
  statusInstant: 'Instant reply · zero context overhead',
  statusMatched: 'Relevant memories surfaced',
  statusNoMatch: 'No prior memory needed',
  memoryMatchesTitle: 'Context surfaced for this prompt',
  nodeInspector: 'Memory Details',
  nodeInspectorEmpty: 'Click any node in the graph to inspect, pin as a safeguard, edit, or delete it.',
  pinnedSafeguard: 'Pinned Safeguard',
  edit: 'Edit',
  save: 'Save',
  cancel: 'Cancel',
  delete: 'Delete',
  historyLogTitle: 'Decision & Fact Evolution',
  historyLogEmpty: 'No superseded decisions yet.',
  hotEditorTitle: 'Companion Persona & Core Profile',
  hotEditorSub: 'Directly customize SOUL.md, USER.md, and MEMORY.md with instant reload.',
  savedToast: 'Saved and reloaded',
  readerTitle: 'Saved Library',
  readerEmpty: 'No saved articles yet.',
  settingsModelsTitle: 'Models & Providers',
  settingsModelsSub: 'Switch between cloud providers or local Ollama anytime with zero restart.',
  addModel: 'Add Model',
  testConnection: 'Test',
  testing: 'Testing…',
  ready: 'Ready',
  keyNeeded: 'API key needed',
  localNoKey: 'Local',
  settingsMcpTitle: 'Lazy MCP Integrations',
  settingsMcpSub: 'Servers stay at 0 MiB idle and start strictly on demand.',
  addMcp: 'Add MCP Server',
  inspectTools: 'Inspect Tools',
  settingsSchedulerTitle: 'Scheduled Routines',
  runNow: 'Run now',
  enabled: 'Active',
  paused: 'Paused',
  settingsSkillsTitle: 'Installed Skills',
  settingsSandboxTitle: 'Runtime & Security Sandbox',
  settingsTracesTitle: 'Recent Runs & Cache Efficiency',
  onboardingTitle: 'Connect your AI model',
  onboardingSub: 'Pick any provider below — keys are stored locally in ~/.nova/.env (0600) and never leave your machine.',
  onboardingSkip: 'Explore Demo First',
  onboardingSave: 'Save & Start Chatting',
  cmdPlaceholder: 'Type a command, switch model, or jump to a section…',
  unlockTitle: 'Nova Studio',
  unlockSub: 'Enter your private passcode to unlock your companion workspace.',
  unlockButton: 'Unlock',
  passwordPlaceholder: 'Passcode',
  dragHint: 'Drag nodes · Scroll to zoom',
  resetView: 'Reset view',
  devXrayMode: 'Developer X-Ray',
};

const ZH: Dict = {
  brandSub: '独立个人 AI 伙伴',
  navWorkspace: '对话',
  navBrain: '记忆',
  navReader: '阅读',
  navSettings: '设置',
  searchShortcut: '快捷命令',
  liveConnected: '实时同步已就绪',
  reconnecting: '连接恢复中…',
  mainTimeline: '主时间线',
  newBranch: '新建分支',
  renameThread: '重命名',
  deleteThread: '删除分支',
  thinkingLabel: '思考深度',
  thinkingAuto: '默认',
  thinkingLow: '轻快',
  thinkingMedium: '均衡',
  thinkingHigh: '深度',
  thinkingOff: '关闭',
  thinkingLockedHint: '该模型始终保持深度思考，仅可调节思考强度。',
  composerPlaceholder: '和 Nova 聊点什么…（Enter 发送，Shift+Enter 换行）',
  send: '发送',
  stop: '停止',
  attachFile: '上传图片或文本文件',
  copy: '复制',
  copied: '已复制',
  regenerate: '重新生成',
  thinkingProgress: '正在思考推演…',
  streamingReply: 'Nova 正在回复…',
  welcomeTitle: '你好，我是 Nova。',
  welcomeBody:
    '你的单二进制个人 AI 伙伴。你可以随时切换云端或本地模型；聊到相关话题时，长期偏好与安全约束会自动浮现，日常寒暄则保持零额外开销。',
  setupModelCta: '连接模型开始对话',
  tryBrainCta: '体验记忆图谱',
  canvasTitle: '画布与确认',
  canvasEmpty: '对话生成的 Mermaid 架构图、交互 HTML 与长文草稿会自动展示在这里，支持实时预览与源码切换。',
  openCanvas: '画布',
  close: '关闭',
  preview: '预览',
  source: '源码',
  pendingApprovals: '操作安全确认',
  approve: '允许执行',
  reject: '拒绝',
  pendingProposals: '核心画像更新建议',
  mergeInto: '合入',
  dismiss: '忽略',
  xrayToggle: '详情',
  xrayMemoryUsed: '条记忆关联',
  xrayNoMemory: '直接回复',
  xrayCacheHit: '缓存命中',
  brainHeadline: '动态记忆图谱',
  brainSub: '可自由拖拽节点、滚轮缩放，或输入任意问题观察记忆如何被自动唤醒。',
  recallPlaceholder: '输入一句话，观察 Nova 自动唤醒哪些记忆与安全约束…',
  runRecall: '模拟唤醒',
  searching: '检索中…',
  addMemory: '新建记忆',
  runConsolidate: '睡眠整理',
  consolidating: '正在整理记忆与衰减权重…',
  statMemories: '活跃记忆',
  statScenes: '情境场景',
  statHistory: '演化审计',
  statIndexed: '全文索引',
  statusInstant: '日常寒暄 · 自动跳过检索，零额外耗时',
  statusMatched: '已自动关联相关记忆',
  statusNoMatch: '无需加载历史记忆',
  memoryMatchesTitle: '本次自动浮现的背景与约束',
  nodeInspector: '记忆详情与编辑',
  nodeInspectorEmpty: '点击图谱中的任意节点，查看详情、锁定为永久安全约束、修改或删除。',
  pinnedSafeguard: '永久安全约束',
  edit: '编辑',
  save: '保存',
  cancel: '取消',
  delete: '删除',
  historyLogTitle: '决策与事实演化轨迹',
  historyLogEmpty: '暂无被新结论取代的历史记录。',
  hotEditorTitle: '人格与核心记忆文件',
  hotEditorSub: '直接在线编辑 SOUL.md / USER.md / MEMORY.md，保存后零重启立即生效。',
  savedToast: '已保存并热生效',
  readerTitle: '归档阅读',
  readerEmpty: '暂无归档文章。',
  settingsModelsTitle: '模型与供应商',
  settingsModelsSub: '内置 7 大主流供应商模板，支持零重启热切换与一键连通性测试。',
  addModel: '添加模型',
  testConnection: '测试连通',
  testing: '测试中…',
  ready: '就绪',
  keyNeeded: '待填 Key',
  localNoKey: '本地免 Key',
  settingsMcpTitle: '懒加载 MCP 工具集',
  settingsMcpSub: '闲置常驻 0 MiB，仅在调用时按需拉起并在空闲后自动回收。',
  addMcp: '添加 MCP 服务',
  inspectTools: '探测工具',
  settingsSchedulerTitle: '定时任务调度',
  runNow: '立即执行',
  enabled: '已启用',
  paused: '已暂停',
  settingsSkillsTitle: '已装载技能（SKILL.md）',
  settingsSandboxTitle: '运行时与安全沙箱',
  settingsTracesTitle: '近期对话追踪与缓存效率',
  onboardingTitle: '连接你的 AI 模型',
  onboardingSub: '选择任意供应商并填入 API Key（或直接连本地 Ollama），密钥仅保存于本机 ~/.nova/.env（0600）。',
  onboardingSkip: '先体验演示界面',
  onboardingSave: '保存并开始对话',
  cmdPlaceholder: '输入命令、切换模型或快速跳转页面…',
  unlockTitle: 'Nova Studio',
  unlockSub: '输入私有访问口令以进入工作台。',
  unlockButton: '解锁进入',
  passwordPlaceholder: '访问口令',
  dragHint: '可拖拽节点 · 滚轮缩放',
  resetView: '重置视角',
  devXrayMode: '开发者透视',
};

export function detectInitialLocale(): Locale {
  const saved = localStorage.getItem('nova_locale');
  if (saved === 'en' || saved === 'zh') return saved;
  return navigator.language.toLowerCase().startsWith('zh') ? 'zh' : 'en';
}

export function getDict(locale: Locale): Dict {
  return locale === 'zh' ? ZH : EN;
}

export const DEMO_RECALL_PRESETS: Record<Locale, string[]> = {
  zh: [
    '今晚想找家泰国菜庆祝，推荐几个招牌菜？',
    '新服务用什么后端框架起手？',
    '给 PostgreSQL 大表加索引迁移 SQL 怎么写？',
    '下周技术分享演讲要提前准备什么？',
    '好的收到',
  ],
  en: [
    'Looking for Thai food tonight to celebrate — any dish picks?',
    'What backend framework should we use for the new service?',
    'How should we write a PostgreSQL index migration for a large table?',
    'What should I prepare for next week tech talk slides?',
    'Got it, thanks',
  ],
};
