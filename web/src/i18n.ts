import type {
  ArchivedArticle,
  GraphEdgeView,
  GraphNodeView,
  GraphSnapshot,
  L3Proposal,
  MemoryAtom,
  RecallSignalBreakdown,
  ScheduledJob,
  SupersessionEntry,
} from './types';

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
  modelLabel: string;
  switchToLight: string;
  switchToDark: string;
  toggleLanguage: string;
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
  sceneBadge: string;
  memoryBadge: string;
  graphBadgeScene: string;
  graphBadgeSafeguard: string;
  kindConstraint: string;
  kindPreference: string;
  kindFact: string;
  kindForesight: string;
  kindExperience: string;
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
  charsUnit: string;
  memKindConstraint: string;
  memKindPreference: string;
  memKindFact: string;
  memKindForesight: string;
  memTitlePlaceholder: string;
  memContentPlaceholder: string;
  memTagsPlaceholder: string;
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
  fieldProfileId: string;
  fieldDisplayName: string;
  fieldModelId: string;
  fieldBaseUrl: string;
  fieldProtocol: string;
  fieldEnvVar: string;
  fieldEnvPlaceholder: string;
  fieldApiKeyLabel: string;
  fieldApiKeyPlaceholder: string;
  suggestedLabel: string;
  optVisionInput: string;
  optAllowDisableThinking: string;
  settingsMcpTitle: string;
  settingsMcpSub: string;
  addMcp: string;
  inspectTools: string;
  mcpNamePlaceholder: string;
  mcpCommandPlaceholder: string;
  mcpArgsPlaceholder: string;
  mcpDescPlaceholder: string;
  mcpEmptyState: string;
  mcpTierReadOnly: string;
  mcpTierLocalWrite: string;
  mcpTierExternalHitl: string;
  mcpToolsUnit: string;
  settingsSchedulerTitle: string;
  colRoutine: string;
  colSchedule: string;
  colLane: string;
  colStatus: string;
  colActions: string;
  runNow: string;
  enabled: string;
  paused: string;
  pauseAction: string;
  enableAction: string;
  statusOkManual: string;
  statusOk: string;
  settingsSkillsTitle: string;
  skillsEmptyState: string;
  settingsSandboxTitle: string;
  sandboxDriver: string;
  sandboxKernelEnforced: string;
  sandboxPolicyGuard: string;
  sandboxArchiveLabel: string;
  sandboxQueuedDigests: string;
  settingsTracesTitle: string;
  tracesEmpty: string;
  tracesTokensIn: string;
  tracesCacheLabel: string;
  onboardingTitle: string;
  onboardingSub: string;
  onboardingSkip: string;
  onboardingSave: string;
  onboardModelPlaceholder: string;
  onboardBaseUrlPlaceholder: string;
  onboardApiKeyPlaceholder: string;
  cmdPlaceholder: string;
  cmdGroupNavigate: string;
  cmdGroupActions: string;
  cmdGroupPrefs: string;
  cmdGroupModels: string;
  cmdSwitchToLight: string;
  cmdSwitchToDark: string;
  cmdSwitchModelPrefix: string;
  cmdOnToOff: string;
  cmdOffToOn: string;
  unlockTitle: string;
  unlockSub: string;
  unlockButton: string;
  passwordPlaceholder: string;
  dragHint: string;
  resetView: string;
  devXrayMode: string;
  mermaidTitle: string;
  diagramRenderFailed: string;
  expandToCanvas: string;
  zoomIn: string;
  zoomOut: string;
  refresh: string;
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
  modelLabel: 'Model',
  switchToLight: 'Switch to Warm Paper Light',
  switchToDark: 'Switch to Obsidian Dark',
  toggleLanguage: 'Switch language',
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
  sceneBadge: 'Scene',
  memoryBadge: 'Memory',
  graphBadgeScene: 'CONTEXT SCENE',
  graphBadgeSafeguard: 'SAFEGUARD',
  kindConstraint: 'CONSTRAINT',
  kindPreference: 'PREFERENCE',
  kindFact: 'FACT',
  kindForesight: 'REMINDER',
  kindExperience: 'EXPERIENCE',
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
  charsUnit: 'chars',
  memKindConstraint: 'Safeguard / Constraint',
  memKindPreference: 'Preference',
  memKindFact: 'Fact',
  memKindForesight: 'Upcoming Reminder',
  memTitlePlaceholder: 'Title / Topic',
  memContentPlaceholder: 'What should Nova always remember?',
  memTagsPlaceholder: 'Tags (comma separated)',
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
  fieldProfileId: 'Profile ID',
  fieldDisplayName: 'Display Name',
  fieldModelId: 'Model ID',
  fieldBaseUrl: 'API Base URL',
  fieldProtocol: 'Wire Protocol',
  fieldEnvVar: 'Env Variable',
  fieldEnvPlaceholder: 'Optional for local Ollama',
  fieldApiKeyLabel: 'API Key (stored strictly in ~/.nova/.env 0600, leave blank to keep existing)',
  fieldApiKeyPlaceholder: 'sk-… / optional for local Ollama',
  suggestedLabel: 'Suggested:',
  optVisionInput: 'Vision / Image Input',
  optAllowDisableThinking: 'Allow Disabling Thinking',
  settingsMcpTitle: 'Lazy MCP Integrations',
  settingsMcpSub: 'Servers stay at 0 MiB idle and start strictly on demand.',
  addMcp: 'Add MCP Server',
  inspectTools: 'Inspect Tools',
  mcpNamePlaceholder: 'Name (e.g. filesystem)',
  mcpCommandPlaceholder: 'Command (e.g. npx or uvx)',
  mcpArgsPlaceholder: 'Args (space separated)',
  mcpDescPlaceholder: 'Short description',
  mcpEmptyState: '0 MCP configured · 0 MiB idle RAM',
  mcpTierReadOnly: 'Read-only (read_only)',
  mcpTierLocalWrite: 'Local write (local_write)',
  mcpTierExternalHitl: 'External side-effect (HITL)',
  mcpToolsUnit: 'tools',
  settingsSchedulerTitle: 'Scheduled Routines',
  colRoutine: 'Routine',
  colSchedule: 'Schedule',
  colLane: 'Lane',
  colStatus: 'Status',
  colActions: 'Actions',
  runNow: 'Run now',
  enabled: 'Active',
  paused: 'Paused',
  pauseAction: 'Pause',
  enableAction: 'Enable',
  statusOkManual: 'Ran manually',
  statusOk: 'Completed',
  settingsSkillsTitle: 'Installed Skills',
  skillsEmptyState: 'Drop pure Markdown SKILL.md folders into ~/.nova/skills/',
  settingsSandboxTitle: 'Runtime & Security Sandbox',
  sandboxDriver: 'Driver',
  sandboxKernelEnforced: 'Kernel enforced',
  sandboxPolicyGuard: 'Policy guard',
  sandboxArchiveLabel: 'Library archive',
  sandboxQueuedDigests: 'Queued digests',
  settingsTracesTitle: 'Recent Runs & Cache Efficiency',
  tracesEmpty: 'No turns recorded yet.',
  tracesTokensIn: 'in',
  tracesCacheLabel: 'cache',
  onboardingTitle: 'Connect your AI model',
  onboardingSub: 'Pick any provider below — keys are stored locally in ~/.nova/.env (0600) and never leave your machine.',
  onboardingSkip: 'Explore Demo First',
  onboardingSave: 'Save & Start Chatting',
  onboardModelPlaceholder: 'Model ID (e.g. gpt-4.1, glm-5.4, claude-sonnet-4-20250514, qwen3:14b)',
  onboardBaseUrlPlaceholder: 'Base URL',
  onboardApiKeyPlaceholder: 'API Key (stored strictly in ~/.nova/.env 0600)',
  cmdPlaceholder: 'Type a command, switch model, or jump to a section…',
  cmdGroupNavigate: 'Navigate',
  cmdGroupActions: 'Actions',
  cmdGroupPrefs: 'Preferences',
  cmdGroupModels: 'Models',
  cmdSwitchToLight: 'Switch to Warm Paper Light',
  cmdSwitchToDark: 'Switch to Obsidian Dark',
  cmdSwitchModelPrefix: 'Switch Model →',
  cmdOnToOff: 'ON → OFF',
  cmdOffToOn: 'OFF → ON',
  unlockTitle: 'Nova Studio',
  unlockSub: 'Enter your private passcode to unlock your companion workspace.',
  unlockButton: 'Unlock',
  passwordPlaceholder: 'Passcode',
  dragHint: 'Drag nodes · Scroll to zoom',
  resetView: 'Reset view',
  devXrayMode: 'Developer X-Ray',
  mermaidTitle: 'Mermaid Diagram',
  diagramRenderFailed: 'Diagram render failed',
  expandToCanvas: 'Open in Canvas',
  zoomIn: 'Zoom in',
  zoomOut: 'Zoom out',
  refresh: 'Refresh',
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
  modelLabel: '当前模型',
  switchToLight: '切换至暖纸日间主题',
  switchToDark: '切换至暗夜黑曜石主题',
  toggleLanguage: '切换界面语言',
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
  sceneBadge: '场景',
  memoryBadge: '记忆',
  graphBadgeScene: '情境场景',
  graphBadgeSafeguard: '安全约束',
  kindConstraint: '硬约束',
  kindPreference: '长期偏好',
  kindFact: '事实',
  kindForesight: '前瞻提醒',
  kindExperience: '经验',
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
  charsUnit: '字符',
  memKindConstraint: '永久安全约束',
  memKindPreference: '长期偏好',
  memKindFact: '事实记录',
  memKindForesight: '近期前瞻提醒',
  memTitlePlaceholder: '标题 / 主题',
  memContentPlaceholder: '希望 Nova 长期记住什么？',
  memTagsPlaceholder: '标签（使用逗号分隔）',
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
  fieldProfileId: '配置标识（Profile ID）',
  fieldDisplayName: '显示名称',
  fieldModelId: '模型名称（Model ID）',
  fieldBaseUrl: '接口地址（Base URL）',
  fieldProtocol: '协议类型',
  fieldEnvVar: '环境变量名',
  fieldEnvPlaceholder: '本地 Ollama 可留空',
  fieldApiKeyLabel: 'API Key（仅写入本机 ~/.nova/.env 0600，留空则保留原密钥）',
  fieldApiKeyPlaceholder: 'sk-… / 本地 Ollama 可不填',
  suggestedLabel: '推荐模型：',
  optVisionInput: '支持图像 / 多模态输入',
  optAllowDisableThinking: '允许关闭深度思考',
  settingsMcpTitle: '懒加载 MCP 工具集',
  settingsMcpSub: '闲置常驻 0 MiB，仅在调用时按需拉起并在空闲后自动回收。',
  addMcp: '添加 MCP 服务',
  inspectTools: '探测工具',
  mcpNamePlaceholder: '服务名称（例如 filesystem）',
  mcpCommandPlaceholder: '启动命令（例如 npx 或 uvx）',
  mcpArgsPlaceholder: '命令参数（空格分隔）',
  mcpDescPlaceholder: '简短用途说明',
  mcpEmptyState: '当前未配置 MCP · 闲置内存 0 MiB',
  mcpTierReadOnly: '只读权限（read_only）',
  mcpTierLocalWrite: '本地写入（local_write）',
  mcpTierExternalHitl: '外部副作用（需人工审批）',
  mcpToolsUnit: '个工具',
  settingsSchedulerTitle: '定时任务调度',
  colRoutine: '任务名称',
  colSchedule: 'Cron 表达式',
  colLane: '泳道',
  colStatus: '状态',
  colActions: '操作',
  runNow: '立即执行',
  enabled: '已启用',
  paused: '已暂停',
  pauseAction: '暂停',
  enableAction: '启用',
  statusOkManual: '已手动执行',
  statusOk: '已完成',
  settingsSkillsTitle: '已装载技能（SKILL.md）',
  skillsEmptyState: '将纯 Markdown 的 SKILL.md 目录放入 ~/.nova/skills/ 即可自动识别',
  settingsSandboxTitle: '运行时与安全沙箱',
  sandboxDriver: '沙箱驱动',
  sandboxKernelEnforced: '内核级强制拦截',
  sandboxPolicyGuard: '路径策略守卫',
  sandboxArchiveLabel: '阅读归档数',
  sandboxQueuedDigests: '待补发摘要',
  settingsTracesTitle: '近期对话追踪与缓存效率',
  tracesEmpty: '暂无对话追踪记录。',
  tracesTokensIn: '输入',
  tracesCacheLabel: '缓存命中',
  onboardingTitle: '连接你的 AI 模型',
  onboardingSub: '选择任意供应商并填入 API Key（或直接连本地 Ollama），密钥仅保存于本机 ~/.nova/.env（0600）。',
  onboardingSkip: '先体验演示界面',
  onboardingSave: '保存并开始对话',
  onboardModelPlaceholder: '模型名称（如 gpt-4.1、glm-5.4、claude-sonnet-4-20250514、qwen3:14b）',
  onboardBaseUrlPlaceholder: '接口地址（Base URL）',
  onboardApiKeyPlaceholder: 'API Key（仅写入本机 ~/.nova/.env 0600）',
  cmdPlaceholder: '输入命令、切换模型或快速跳转页面…',
  cmdGroupNavigate: '页面跳转',
  cmdGroupActions: '快捷操作',
  cmdGroupPrefs: '界面偏好',
  cmdGroupModels: '切换模型',
  cmdSwitchToLight: '切换至暖纸日间主题',
  cmdSwitchToDark: '切换至暗夜黑曜石主题',
  cmdSwitchModelPrefix: '切换模型 →',
  cmdOnToOff: '开启 → 关闭',
  cmdOffToOn: '关闭 → 开启',
  unlockTitle: 'Nova Studio',
  unlockSub: '输入私有访问口令以进入工作台。',
  unlockButton: '解锁进入',
  passwordPlaceholder: '访问口令',
  dragHint: '可拖拽节点 · 滚轮缩放',
  resetView: '重置视角',
  devXrayMode: '开发者透视',
  mermaidTitle: 'Mermaid 流程图',
  diagramRenderFailed: '图表渲染失败',
  expandToCanvas: '在侧栏画布放大',
  zoomIn: '放大视图',
  zoomOut: '缩小视图',
  refresh: '刷新',
};

export function detectInitialLocale(): Locale {
  const saved = localStorage.getItem('nova_locale');
  if (saved === 'en' || saved === 'zh') return saved;
  return 'en';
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

// ---------------------------------------------------------------------------
// Built-in Demo & System Record Bilingual Presentation Layer
// Keyed strictly by known built-in demo / system IDs so toggling EN / 中文
// updates the entire workbench instantaneously without restarting or mutating
// user-created or migrated personal memories.
// ---------------------------------------------------------------------------

interface DemoCopy {
  label: string;
  summary: string;
  tags?: string[];
}

const DEMO_NODES_BY_ID: Record<string, Record<Locale, DemoCopy>> = {
  atom_allergy_peanut: {
    en: {
      label: 'Severe Peanut & Tree-Nut Allergy',
      summary:
        'Severe peanut and tree-nut allergy: always warn against peanut oil, satay sauce, crushed peanuts, and cashews when recommending restaurants or recipes, and remind to verify cross-contamination with the kitchen.',
      tags: ['dining', 'allergy', 'peanut', 'safety'],
    },
    zh: {
      label: '严重花生与坚果过敏',
      summary:
        '存在严重花生与树坚果过敏；点餐与食谱推荐必须第一时间提醒避开花生酱、沙爹酱、腰果与碎花生，并向餐厅确认无交叉污染。',
      tags: ['饮食', '过敏', '花生', '安全'],
    },
  },
  atom_backend_v1: {
    en: {
      label: 'Default Backend Architecture',
      summary: '2025Q4 baseline: build new services as Python FastAPI + Redis microservices.',
      tags: ['backend', 'architecture', 'framework', 'Python'],
    },
    zh: {
      label: '默认后端服务架构',
      summary: '2025Q4 基线方案：新服务采用 Python FastAPI + Redis 微服务部署。',
      tags: ['后端', '架构', '框架', 'Python'],
    },
  },
  atom_backend_v2: {
    en: {
      label: 'Default Backend Architecture',
      summary:
        '2026Q2 current standard: build new services as a single Rust Axum + SQLite binary targeting < 15 MiB resident RSS, retiring resident interpreted microservices.',
      tags: ['backend', 'architecture', 'framework', 'Rust', 'Axum', 'SQLite'],
    },
    zh: {
      label: '默认后端服务架构',
      summary:
        '2026Q2 当前方案：新服务优先采用 Rust Axum + SQLite 单二进制部署，常驻内存控制在 15 MiB 以内，全面淘汰常驻解释型微服务。',
      tags: ['后端', '架构', '框架', 'Rust', 'Axum', 'SQLite'],
    },
  },
  atom_db_migration_rule: {
    en: {
      label: 'Zero-Downtime Postgres Indexing',
      summary:
        'Always use CREATE INDEX CONCURRENTLY when adding indexes to large PostgreSQL production tables; never lock writes during peak traffic.',
      tags: ['database', 'PostgreSQL', 'index', 'SQL', 'CONCURRENTLY'],
    },
    zh: {
      label: '生产库零锁表索引规则',
      summary:
        'PostgreSQL 生产库大表新增索引必须使用 CREATE INDEX CONCURRENTLY，严禁业务高峰期锁表迁移。',
      tags: ['数据库', 'PostgreSQL', '索引', 'SQL', 'CONCURRENTLY'],
    },
  },
  atom_talk_foresight: {
    en: {
      label: 'Next Week Tech Talk Checklist',
      summary:
        'Export offline PDF slides before next Friday tech talk and verify the local loopback demo in case venue Wi-Fi drops.',
      tags: ['talk', 'slides', 'presentation', 'demo'],
    },
    zh: {
      label: '下周技术分享前瞻清单',
      summary:
        '下周五技术分享演讲前需提前导出离线版幻灯片，并验证本地回环演示环境以防现场网络抖动。',
      tags: ['技术分享', '演讲', '幻灯片'],
    },
  },
  'nova://scenes/dining-safety': {
    en: {
      label: 'Dining & Allergy Safety',
      summary:
        'Automatically surfaces severe peanut and tree-nut allergy safeguards during restaurant, cuisine, or recipe discussions.',
    },
    zh: {
      label: '饮食与过敏安全场景',
      summary: '聚餐、菜系推荐或食谱咨询时自动关联严重花生与坚果过敏防护约束。',
    },
  },
  'nova://scenes/backend-architecture': {
    en: {
      label: 'Backend Architecture & Database Rules',
      summary:
        'Groups the active Rust Axum + SQLite architecture decision with zero-downtime PostgreSQL indexing rules.',
    },
    zh: {
      label: '后端架构与数据库规范',
      summary: '聚合当前有效的 Rust Axum 单二进制架构决策与生产库零锁表硬规则。',
    },
  },
};

const CJK_RE = /[\u4e00-\u9fff]/;

export function localizeGraphNode(node: GraphNodeView, locale: Locale): GraphNodeView {
  const entry = DEMO_NODES_BY_ID[node.id] ?? DEMO_NODES_BY_ID[node.uri];
  if (!entry) return node;
  return {
    ...node,
    label: entry[locale].label,
    summary: entry[locale].summary,
  };
}

export function localizeGraphSnapshot(graph: GraphSnapshot, locale: Locale): GraphSnapshot {
  const nodes = graph.nodes.map((n) => localizeGraphNode(n, locale));

  // Keep trigger concept pills clean per language when a scene indexes both EN and ZH triggers
  const hasCjkTriggers = new Set<string>();
  const hasLatinTriggers = new Set<string>();
  for (const e of graph.edges) {
    if (e.relation !== 'triggers') continue;
    if (CJK_RE.test(e.source_key)) hasCjkTriggers.add(e.target_id);
    else hasLatinTriggers.add(e.target_id);
  }

  const edges: GraphEdgeView[] = graph.edges.filter((e) => {
    if (e.relation !== 'triggers') return true;
    const isCjk = CJK_RE.test(e.source_key);
    if (locale === 'en' && hasLatinTriggers.has(e.target_id)) return !isCjk;
    if (locale === 'zh' && hasCjkTriggers.has(e.target_id)) return isCjk;
    return true;
  });

  return { nodes, edges };
}

export function localizeAtom(atom: MemoryAtom, locale: Locale): MemoryAtom {
  const entry = DEMO_NODES_BY_ID[atom.id];
  if (!entry) return atom;
  return {
    ...atom,
    subject: entry[locale].label,
    content: entry[locale].summary,
    tags: entry[locale].tags ?? atom.tags,
  };
}

export function localizeHit(hit: RecallSignalBreakdown, locale: Locale): RecallSignalBreakdown {
  const idKey = hit.target_uri.replace(/^nova:\/\/atoms\//, '');
  const entry = DEMO_NODES_BY_ID[hit.target_uri] ?? DEMO_NODES_BY_ID[idKey];
  if (!entry) return hit;
  return {
    ...hit,
    title: entry[locale].label,
  };
}

export function localizeSupersession(entry: SupersessionEntry, locale: Locale): SupersessionEntry {
  if (entry.record_id === 'atom_backend_v1' && entry.new_record_id === 'atom_backend_v2') {
    return locale === 'zh'
      ? {
          ...entry,
          slot_key: 'preference:默认后端服务架构',
          reason: '单机内存占用与运维复杂度显著下降，统一切换至 Rust Axum 单二进制',
        }
      : {
          ...entry,
          slot_key: 'preference:Default Backend Architecture',
          reason:
            'Single-VPS memory footprint and operational overhead dropped sharply after moving to a single Rust Axum + SQLite binary.',
        };
  }
  return entry;
}

export function localizeProposal(prop: L3Proposal, locale: Locale): L3Proposal {
  const isDemoProposal =
    prop.target_file === 'USER.md' &&
    (prop.diff_summary.includes('饮食安全与工程偏好') ||
      prop.diff_summary.includes('dining safety & engineering pointers'));
  if (!isDemoProposal) return prop;
  return locale === 'zh'
    ? {
        ...prop,
        diff_summary: '在核心画像补充饮食安全与工程偏好索引',
        proposed_content:
          '- 外出餐饮建议优先核查花生与坚果过敏约束；新建服务端项目默认采用 Rust Axum + SQLite 单二进制。',
        rationale:
          '两条记忆近期高频触发，写入极简指针可在每轮对话保持极低上下文成本的同时杜绝遗漏。',
      }
    : {
        ...prop,
        diff_summary: 'Add compact dining safety & engineering pointers to core profile',
        proposed_content:
          '- Always enforce peanut & tree-nut allergy checks on dining recommendations; default new backend services to single-binary Rust Axum + SQLite.',
        rationale:
          'Both constraints triggered frequently in recent sessions; adding a compact index line keeps every turn safe while preserving minimal prompt overhead.',
      };
}

const DEMO_ARTICLES: Record<
  'architecture' | 'fable',
  Record<Locale, { title: string; summary: string; markdown_body: string }>
> = {
  architecture: {
    en: {
      title: 'Nova Four-Tier Bi-Temporal Memory & Kernel Sandbox',
      summary:
        'Nova consolidates long-term memory, vector search, and conversation state into a single SQLite file with sub-millisecond four-signal recall and Linux Landlock isolation.',
      markdown_body: `# Nova Four-Tier Memory & Security Boundary

Nova consolidates long-term memory, vector search, and conversation state into a single SQLite file. Before every substantive turn, it fuses four parallel retrieval signals in sub-millisecond latency while enforcing Linux Landlock kernel isolation and taint-gated approvals.

\`\`\`mermaid
flowchart LR
    User["User Prompt"] --> Gate{"0 ms Chitchat Gate"}
    Gate -->|"Greeting"| LLM["Multi-Provider Router"]
    Gate -->|"Recall"| RRF["4-Signal Parallel Fusion\\nFTS5 · sqlite-vec · Graph · Time"]
    RRF --> Pack["Token Budget Packer\\nPinned Safeguards Verbatim"]
    Pack --> LLM
    LLM --> Sandbox["Landlock + TaintGate"]
    Sandbox --> Studio["Nova Studio & Channels"]
\`\`\`

## Core Engineering Principles

- **Single-Binary Low Footprint**: Rust 2024 + bundled SQLite + embedded Web Studio, measured at ~10–12 MiB live Linux RSS.
- **Non-Destructive Evolution**: Superseded decisions retire automatically into \`supersession_log\` so outdated conclusions never pollute active turns.
`,
    },
    zh: {
      title: 'Nova 四层双时态记忆与内核沙箱架构图谱',
      summary:
        'Nova 将全部长期记忆、向量索引与对话状态收口至单个 SQLite 文件，在对话前以亚毫秒级延迟完成四路混合召回，并启用 Linux Landlock 内核沙箱保护宿主机。',
      markdown_body: `# Nova 四层记忆与安全边界

Nova 将全部长期记忆、向量索引与对话状态收口到单个 SQLite 文件中，在对话前以亚毫秒级延迟完成四路混合召回，同时通过 Linux Landlock 内核沙箱与污点门控保护宿主机资产。

\`\`\`mermaid
flowchart LR
    User["用户消息"] --> Gate{"0ms 闲聊门控"}
    Gate -->|"闲聊"| LLM["多供应商路由"]
    Gate -->|"语义检索"| RRF["四路并行召回\\nFTS5 · sqlite-vec · 图谱 · 时间窗"]
    RRF --> Pack["Token 预算打包\\n硬约束逐字保留"]
    Pack --> LLM
    LLM --> Sandbox["Landlock + TaintGate"]
    Sandbox --> Studio["Nova Studio & 多端投递"]
\`\`\`

## 核心设计原则

- **单文件低常驻**：Rust 2024 + 静态编译 SQLite + 内嵌 Web Studio，Linux 实测常驻仅 ~10–12 MiB RSS。
- **非破坏性演化**：旧决策自动进入 \`supersession_log\`，避免过时结论污染当前上下文。
`,
    },
  },
  fable: {
    en: {
      title: "Daily Fable · The Glass Pendulum (Goodhart's Law)",
      summary:
        'To reward his most punctual apprentice, the town clockmaker paid daily wages strictly by counting pendulum swings — until every apprentice stripped out the gears.',
      markdown_body: `# The Glass Pendulum

To reward his most punctual apprentice, the town clockmaker announced he would pay daily wages strictly by counting how many times each pendulum swung. Within a month, every apprentice had stripped out the gears, leaving only hollow glass pendulums whipping back and forth at dazzling speed.

> When a measure becomes a target, it ceases to be a good measure.

\`\`\`mermaid
flowchart LR
    Metric["Proxy Metric"] --> Target["Sole Incentive"]
    Target --> Gaming["Strip Gears to Farm Score"]
    Gaming --> Drift["True System Goal Lost"]
\`\`\`
`,
    },
    zh: {
      title: '每日寓言 · 玻璃钟摆（古德哈特定律）',
      summary:
        '镇上的钟表匠为了奖励最准时的学徒，宣布每天只看钟摆摆动的次数发薪水。一个月后，所有学徒都拆掉了齿轮，只留下空转得飞快的玻璃摆锤。',
      markdown_body: `# 玻璃钟摆

镇上的钟表匠为了奖励最准时的学徒，宣布每天只看钟摆摆动的次数发薪水。一个月后，所有学徒都拆掉了齿轮，只留下空转得飞快的玻璃摆锤。

> 当衡量指标本身成为考核目标时，它就不再是好指标。

\`\`\`mermaid
flowchart LR
    Metric["代理指标"] --> Target["唯一考核目标"]
    Target --> Gaming["拆掉齿轮局部刷分"]
    Gaming --> Drift["真实系统目标失真"]
\`\`\`
`,
    },
  },
};

export function localizeArticle(art: ArchivedArticle, locale: Locale): ArchivedArticle {
  const isArchDemo =
    art.category === 'architecture' &&
    (art.title.includes('Four-Tier Bi-Temporal') || art.title.includes('四层双时态记忆'));
  if (isArchDemo) {
    return { ...art, ...DEMO_ARTICLES.architecture[locale] };
  }
  const isFableDemo =
    art.category === 'fable' &&
    (art.title.includes('Glass Pendulum') || art.title.includes('玻璃钟摆'));
  if (isFableDemo) {
    return { ...art, ...DEMO_ARTICLES.fable[locale] };
  }
  return art;
}

export function localizeArticleCategory(category: string, locale: Locale): string {
  const key = category.toLowerCase();
  if (locale === 'zh') {
    if (key === 'architecture') return '系统架构';
    if (key === 'fable') return '每日寓言';
    if (key === 'report') return '深度报告';
    if (key === 'digest') return '精选摘要';
  }
  return category.toUpperCase();
}

const BUILTIN_JOB_NAMES: Record<string, Record<Locale, string>> = {
  nova_sleep_reflect: {
    en: 'Sleep-Time Memory Consolidation (Reflect)',
    zh: '睡眠期记忆巩固与衰减（Reflect）',
  },
  nova_weekly_health: {
    en: 'Weekly Read-Only Health & Memory Audit',
    zh: 'Nova 每周健康与记忆巡检（只读）',
  },
  nova_daily_fable: {
    en: 'Daily Mental-Model Fable (Deduplicated)',
    zh: '每日思维模型短寓言（防重复）',
  },
  nova_macro_weekly: {
    en: 'Weekly Macro Cycle Digest',
    zh: '大周期宏观指标周报',
  },
  nova_dalio_tracker: {
    en: 'Ray Dalio New Content Tracker',
    zh: 'Dalio 新内容追踪',
  },
};

export function localizeJob(job: ScheduledJob, locale: Locale): ScheduledJob {
  const mapped = BUILTIN_JOB_NAMES[job.id];
  if (!mapped) return job;
  return { ...job, name: mapped[locale] };
}

export function localizeKindBadge(kind: string, dict: Dict): string {
  switch (kind.toLowerCase()) {
    case 'constraint':
      return dict.kindConstraint;
    case 'preference':
      return dict.kindPreference;
    case 'fact':
      return dict.kindFact;
    case 'foresight':
      return dict.kindForesight;
    case 'experience':
      return dict.kindExperience;
    default:
      return kind.toUpperCase();
  }
}
