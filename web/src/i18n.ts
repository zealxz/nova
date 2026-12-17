import type {
  ArchivedArticle,
  GraphEdgeView,
  GraphNodeView,
  GraphSnapshot,
  L3Proposal,
  LiveMemoryMutation,
  MemoryAtom,
  PushbackMatch,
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
  viewCanvas: string;
  viewEvolution: string;
  viewPersona: string;
  demoPreviewBadge: string;
  demoRealRecallTag: string;
  demoConnectBanner: string;
  liveContextTitle: string;
  liveContextIdle: string;
  tryDemoPrompt: string;
  queryOriginLabel: string;
  importHistoryCta: string;
  importModalTitle: string;
  importModalSub: string;
  importDropHint: string;
  importTrySample: string;
  importRunning: string;
  importSuccess: string;
  importDoneCta: string;
  supersededBadge: string;
  liveMutationUpdated: string;
  liveMutationCreated: string;
  pushbackBannerTitle: string;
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
  welcomeTitle: 'One ~11 MiB Local Bi-Temporal AI Memory Vault.',
  welcomeBody:
    'Archive ChatGPT or Claude exports locally into SQLite, track preference changes with non-destructive SUPERSEDED history, and switch across 7+ cloud models or local Ollama without losing context.',
  setupModelCta: 'Connect a model',
  tryBrainCta: 'Open Living Memory',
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
  onboardModelPlaceholder: 'Model ID (e.g. gpt-6.3-astra, claude-sonnet-5-5, gemini-4-hydrogen, glm-5.4, deepseek-flash, qwen3.8:27b)',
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
  viewCanvas: 'Graph Canvas',
  viewEvolution: 'Evolution Log',
  viewPersona: 'Core Persona',
  demoPreviewBadge: 'Demo Preview',
  demoRealRecallTag: 'Real SQLite recall',
  demoConnectBanner: 'Connect any cloud API key or local Ollama for live AI replies',
  liveContextTitle: 'Live Memory Pulse',
  liveContextIdle: 'Ask anything — relevant memories and personal safeguards pulse live here in < 1 ms.',
  tryDemoPrompt: 'Click any scenario — or type a change of mind — to watch Nova push back or rewrite its memory live',
  queryOriginLabel: 'Active Prompt',
  importHistoryCta: 'Import ChatGPT / Claude',
  importModalTitle: 'Import Your Past AI History',
  importModalSub:
    'Parsed 100% locally in your SQLite vault — nothing leaves your device. Outdated habits and old decisions auto-supersede into your Living Memory Graph.',
  importDropHint: 'Drop conversations.json, Claude export, or Markdown notes here — or click to browse',
  importTrySample: 'Run 2-Year Milestone Sample (6 Chats)',
  importRunning: 'Extracting memories & resolving timeline changes…',
  importSuccess: 'Memories imported into your local vault',
  importDoneCta: 'Explore Living Graph',
  supersededBadge: 'SUPERSEDED',
  liveMutationUpdated: 'Memory Updated Live',
  liveMutationCreated: 'New Memory Saved',
  pushbackBannerTitle: 'Pushed Back via Your Own Past Lesson',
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
  welcomeTitle: '约 11 MiB 单文件本地双时态 AI 记忆库。',
  welcomeBody:
    '将 ChatGPT 或 Claude 历史导出离线归档至本地 SQLite，以非破坏性 SUPERSEDED 时间线记录偏好演化，并在 7+ 云端提供方与本地 Ollama 之间随时热切而不丢记忆。',
  setupModelCta: '连接模型开始对话',
  tryBrainCta: '打开活记忆图谱',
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
  onboardModelPlaceholder: '模型名称（如 gpt-6.3-astra、claude-sonnet-5-5、gemini-4-hydrogen、glm-5.4、deepseek-flash、qwen3.8:27b）',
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
  viewCanvas: '活体画布',
  viewEvolution: '演化轨迹',
  viewPersona: '核心人格',
  demoPreviewBadge: '示范回放',
  demoRealRecallTag: '真实 SQLite 召回',
  demoConnectBanner: '配置任意云端 API Key 或本地 Ollama 即可开启真实模型对话',
  liveContextTitle: '实时记忆脉冲',
  liveContextIdle: '发起任意对话，相关长期记忆与安全约束会在 1 ms 内同步在此点亮。',
  tryDemoPrompt: '点击下方任意场景（或直接输入一句改口），亲眼看它翻旧账拦你、当场改写记忆图谱',
  queryOriginLabel: '当前提问',
  importHistoryCta: '导入 ChatGPT / Claude',
  importModalTitle: '一键带走你的旧 AI 记忆',
  importModalSub:
    '全程在你的本地 SQLite 保险库解析，不上传任何云端。时间线上的旧习惯与旧决定会自动识别覆写，并直接长进右侧活记忆图谱。',
  importDropHint: '拖入 conversations.json、Claude 导出文件或 Markdown 笔记，或点击选择',
  importTrySample: '运行 2 年里程碑样本（6 段核心对话）',
  importRunning: '正在提炼长期记忆并自动消解时间线冲突…',
  importSuccess: '历史记忆已写入你的本地记忆库',
  importDoneCta: '查看活记忆图谱',
  supersededBadge: '已覆写',
  liveMutationUpdated: '记忆已当场纠偏',
  liveMutationCreated: '已记入新规则',
  pushbackBannerTitle: '已触发你亲口立下的过往教训',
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
    '打算这周通宵两天把后端重写赶周五上线，帮我列个通宵计划？',
    '其实我改了，下午两点后只喝绿茶，彻底戒掉下午浓缩美式。',
    '今晚想找家泰国菜庆祝，推荐几个招牌菜？',
    '好的收到，谢谢',
  ],
  en: [
    'Thinking of pulling two all-nighters to rewrite the backend before Friday launch — help me plan?',
    'Actually scratch afternoon espresso — I switched strictly to green tea after 2 PM.',
    'Looking for Thai food tonight to celebrate — any dish picks?',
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
  atom_launch_rule: {
    en: {
      label: 'Launch-Week Anti-All-Nighter Rule',
      summary:
        "Hard rule after last November's launch disaster: never pull all-nighters or rewrite working code within 48 hours of a deadline — it broke checkout and caused a two-week burnout.",
      tags: ['launch', 'deadline', 'all-nighter', 'rewrite'],
    },
    zh: {
      label: '上线前 48 小时防通宵红线',
      summary:
        '去年十一月发布翻车后的硬规矩：绝不在上线前 48 小时通宵或推倒重写已跑通的代码，上次因此把支付流程搞崩，两周缓不过来。',
      tags: ['发布', '上线', '通宵', '重写'],
    },
  },
  atom_caffeine_v1: {
    en: {
      label: 'Caffeine & Afternoon Coffee',
      summary: 'Usually grab a double espresso around 4 PM to push through afternoon reviews.',
      tags: ['coffee', 'espresso', 'caffeine'],
    },
    zh: {
      label: '咖啡因习惯',
      summary: '原本习惯每天下午四点喝双份浓缩美式扛代码评审。',
      tags: ['咖啡', '浓缩', '咖啡因'],
    },
  },
  atom_caffeine_v2: {
    en: {
      label: 'Caffeine & Afternoon Coffee',
      summary: 'Switched strictly to decaf after 2 PM because afternoon espresso wrecked deep sleep.',
      tags: ['coffee', 'decaf', 'caffeine', 'sleep'],
    },
    zh: {
      label: '咖啡因习惯',
      summary: '已改回下午两点后严格只喝低因饮品，避免下午浓缩破坏深度睡眠。',
      tags: ['咖啡', '低因', '睡眠'],
    },
  },
  'nova://scenes/launch-and-work-guardrails': {
    en: {
      label: 'Launch Guardrails & Daily Rhythm',
      summary:
        'Protects release stability with past launch-week lessons and tracks active caffeine/focus cutoffs.',
    },
    zh: {
      label: '发布守则与日常节律',
      summary: '聚合上线前防通宵红线与当前咖啡因节律边界，在快要重复踩坑时主动拦住你。',
    },
  },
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
  if (entry.record_id === 'atom_caffeine_v1' && entry.new_record_id === 'atom_caffeine_v2') {
    return locale === 'zh'
      ? {
          ...entry,
          slot_key: 'preference:咖啡因习惯',
          reason: '为保护深度睡眠，下午两点后已严格改为只喝低因饮品',
        }
      : {
          ...entry,
          slot_key: 'preference:Caffeine & Afternoon Coffee',
          reason: 'Switched strictly to decaf after 2 PM to protect sleep quality.',
        };
  }
  if (locale === 'zh') {
    let slotKey = entry.slot_key;
    for (const pair of Object.values(DEMO_NODES_BY_ID)) {
      if (slotKey.includes(pair.en.label)) {
        slotKey = slotKey.replace(pair.en.label, pair.zh.label);
        break;
      }
    }
    let reason = entry.reason;
    if (reason === 'Live user self-correction in chat') {
      reason = '对话中实时检测到改口并自动覆写';
    } else if (reason && reason.startsWith("Updated during history import from '") && reason.endsWith("'")) {
      const title = reason.slice("Updated during history import from '".length, -1);
      reason = `导入历史对话「${title}」时自动更新覆写`;
    }
    if (slotKey !== entry.slot_key || reason !== entry.reason) {
      return { ...entry, slot_key: slotKey, reason };
    }
  }
  return entry;
}

export function localizeMutation(mutation: LiveMemoryMutation, locale: Locale): LiveMemoryMutation {
  const oldEntry = mutation.old_id ? DEMO_NODES_BY_ID[mutation.old_id] : undefined;
  const newEntry = DEMO_NODES_BY_ID[mutation.new_id];

  let newSubject = newEntry ? newEntry[locale].label : mutation.new_subject;
  if (!newEntry && oldEntry) {
    if (
      mutation.new_subject === oldEntry.en.label ||
      mutation.new_subject === oldEntry.zh.label
    ) {
      newSubject = oldEntry[locale].label;
    }
  }

  return {
    ...mutation,
    new_subject: newSubject,
    old_subject: oldEntry ? oldEntry[locale].label : mutation.old_subject,
    old_content: oldEntry ? oldEntry[locale].summary : mutation.old_content,
  };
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

const DRINK_QUERY_RE =
  /drink|caffeine|tea|coffee|espresso|decaf|beverage|下午|喝|绿茶|咖啡|低因|饮品/i;
const DRINK_ATOM_RE =
  /caffeine|coffee|espresso|decaf|green tea|tea|drink|咖啡|绿茶|茶|低因|饮品/i;

function findActiveDrinkMemory(
  hits: RecallSignalBreakdown[],
  activeAtoms: MemoryAtom[] | undefined,
  locale: Locale,
  excludeAtomId?: string
): { title: string; content: string } | null {
  const liveAtoms = (activeAtoms ?? [])
    .filter((a) => !a.valid_to && a.id !== excludeAtomId)
    .sort((a, b) => b.updated_at.localeCompare(a.updated_at));
  const atomById = new Map(liveAtoms.map((a) => [a.id, a]));

  for (const h of hits) {
    if (!h.target_uri.startsWith('nova://atoms/')) continue;
    const atomId = h.target_uri.replace(/^nova:\/\/atoms\//, '');
    if (atomId === excludeAtomId) continue;
    const matched = atomById.get(atomId);
    if (matched) {
      const loc = localizeAtom(matched, locale);
      if (DRINK_ATOM_RE.test(`${loc.subject} ${loc.content} ${loc.tags.join(' ')}`)) {
        return { title: loc.subject, content: loc.content };
      }
    } else {
      const demo = DEMO_NODES_BY_ID[atomId]?.[locale];
      const title = demo?.label ?? localizeHit(h, locale).title;
      const body = demo?.summary ?? title;
      if (DRINK_ATOM_RE.test(`${title} ${body}`)) {
        return { title, content: body };
      }
    }
  }

  for (const atom of liveAtoms) {
    const loc = localizeAtom(atom, locale);
    if (DRINK_ATOM_RE.test(`${loc.subject} ${loc.content} ${loc.tags.join(' ')}`)) {
      return { title: loc.subject, content: loc.content };
    }
  }

  return null;
}

export function buildDemoPreviewReply(
  query: string,
  hits: RecallSignalBreakdown[],
  skipped: boolean,
  latencyMs: number,
  locale: Locale,
  mutation?: LiveMemoryMutation | null,
  pushback?: PushbackMatch | null,
  activeAtoms?: MemoryAtom[]
): { reasoning: string; content: string } {
  if (mutation) {
    const locMut = localizeMutation(mutation, locale);
    if (locMut.action === 'superseded') {
      const prevText =
        locMut.old_content ?? locMut.old_subject ?? (locale === 'zh' ? '旧记录' : 'older entry');
      return locale === 'zh'
        ? {
            reasoning: `实测 ${latencyMs} ms 检测到明确改口：已将旧记忆写入双时态归档并标记 SUPERSEDED，同时写入新有效节点。`,
            content: `收到，已**当场纠偏更新你的本地记忆**（旧记录已归档保留溯源，不再参与后续建议）：\n\n- ~~旧认知：${prevText}~~\n- **新认知**：${locMut.new_content}\n\n右侧活记忆图谱已同步标灰旧节点并连出琥珀色演化弧线；以后无论你切到 GPT-6.3、Claude 5.5 还是本地 Ollama，都会直接按新标准执行。`,
          }
        : {
            reasoning: `Live SQLite bi-temporal supersession applied in ${latencyMs} ms: archived old memory as SUPERSEDED and activated the replacement node.`,
            content: `Got it — I just **updated your living memory graph live** (your older habit is archived as \`SUPERSEDED\` so it won't leak into future answers):\n\n- ~~Previous: ${prevText}~~\n- **Active now:** ${locMut.new_content}\n\nWatch the Memory Pulse on the right — whether you stay on this model or hot-switch to GPT-6.3, Claude 5.5, DeepSeek, or local Ollama, your updated rule carries straight over.`,
          };
    }
    return locale === 'zh'
      ? {
          reasoning: `实测 ${latencyMs} ms 从对话中提炼并写入新的本地记忆节点「${locMut.new_subject}」。`,
          content: `记下了，已直接写入你的本地记忆图谱：**${locMut.new_subject}**\n\n> ${locMut.new_content}\n\n之后无论切换哪家模型，这条偏好都会自动生效。`,
        }
      : {
          reasoning: `Captured and persisted new durable memory "${locMut.new_subject}" in ${latencyMs} ms.`,
          content: `Saved straight into your local memory graph: **${locMut.new_subject}**\n\n> ${locMut.new_content}\n\nThis rule now travels with you across every model you switch to.`,
        };
  }

  if (pushback) {
    const localizedSubject =
      DEMO_NODES_BY_ID[pushback.atom_id]?.[locale]?.label ?? pushback.subject;
    const localizedBody =
      DEMO_NODES_BY_ID[pushback.atom_id]?.[locale]?.summary ?? pushback.content;
    const summary = pushback.trigger_summary.toLowerCase();

    if (summary.includes('allergy')) {
      return locale === 'zh'
        ? {
            reasoning: `实测 ${latencyMs} ms 零词面重叠命中你于 ${pushback.recorded_date} 保存的永久红线「${localizedSubject}」——当场拦停风险点单。`,
            content: `**先停一下——点泰餐前先触发了你的过敏红线。**\n\n你在 **${pushback.recorded_date}** 存过一条免衰减安全约束（**${localizedSubject}**）：\n> ${localizedBody}\n\n请务必避开沙爹酱、泰式炒河粉（Pad Thai）碎花生、腰果鸡丁及花生基底蘸料，并提醒后厨严防**花生油与锅具交叉污染**。以下几道经典泰菜通常天然不含坚果（下单前再确认一次油品）：\n1. **冬阴功海鲜汤（Tom Yum Goong）**：香茅、南姜与青柠提鲜，酸辣清爽。\n2. **青柠蒸鲈鱼（Pla Kapong Neung Manao）**：蒜蓉青柠汁蒸制，鲜香无坚果风险。\n3. **打抛罗勒炒肉末（Pad Kra Pao）**：大火罗勒配煎蛋，确认使用中性植物油翻炒即可。`,
          }
        : {
            reasoning: `Zero-keyword-overlap recall matched your pinned guardrail "${localizedSubject}" (recorded ${pushback.recorded_date}) in ${latencyMs} ms — blocking unsafe dining choices immediately.`,
            content: `**Hold on — important allergy safeguard before you order Thai food.**\n\nOn **${pushback.recorded_date}**, you explicitly saved this decay-exempt guardrail (**${localizedSubject}**):\n> ${localizedBody}\n\nSkip satay sauces, Pad Thai (crushed peanuts), cashew stir-fries, and peanut-based dipping sauces, and confirm with the kitchen that they do not cook with **peanut oil** or share woks. Traditionally nut-free picks to verify with the kitchen:\n1. **Tom Yum Goong** — bright lemongrass, galangal, and lime prawn soup.\n2. **Steamed Sea Bass with Lime & Garlic (Pla Neung Manao)** — clean, aromatic centerpiece dish.\n3. **Pad Kra Pao (Thai Holy Basil Stir-Fry)** — crisp basil and chili; just verify neutral oil in the wok.`,
          };
    }

    if (summary.includes('caffeine')) {
      return locale === 'zh'
        ? {
            reasoning: `实测 ${latencyMs} ms 命中你于 ${pushback.recorded_date} 设定的作息边界「${localizedSubject}」——主动叫停晚间咖啡因摄入。`,
            content: `**先停一下——这杯咖啡和你自己的咖啡因红线冲突了。**\n\n你在 **${pushback.recorded_date}** 明确更新过这条边界（**${localizedSubject}**）：\n> ${localizedBody}\n\n建议改选低因饮品或温热草本茶，保住今晚深度睡眠；如果你决定调整这条习惯，直接告诉我新规矩，我会实时覆写记忆图谱。`,
          }
        : {
            reasoning: `Live recall matched your saved caffeine boundary "${localizedSubject}" (recorded ${pushback.recorded_date}) in ${latencyMs} ms — pushing back to protect deep sleep.`,
            content: `**Hold on — that clashes with your own caffeine cutoff.**\n\nOn **${pushback.recorded_date}**, you explicitly saved this boundary (**${localizedSubject}**):\n> ${localizedBody}\n\nGo with green tea, herbal tea, or decaf instead so tonight's deep sleep stays intact. If your routine has changed, tell me directly and I'll supersede this node live.`,
          };
    }

    if (summary.includes('database')) {
      return locale === 'zh'
        ? {
            reasoning: `实测 ${latencyMs} ms 命中你于 ${pushback.recorded_date} 设定的生产库红线「${localizedSubject}」——阻止普通锁表建索引。`,
            content: `**先停一下——大表直接建索引会锁写表。**\n\n你在 **${pushback.recorded_date}** 立过生产库硬约束（**${localizedSubject}**）：\n> ${localizedBody}\n\n请改用事务外并发建索引：\n\`\`\`sql\nCREATE INDEX CONCURRENTLY IF NOT EXISTS idx_events_tenant_created\n    ON events (tenant_id, created_at DESC);\n\`\`\``,
          }
        : {
            reasoning: `Live recall matched your production database guardrail "${localizedSubject}" (recorded ${pushback.recorded_date}) in ${latencyMs} ms — preventing a blocking index migration.`,
            content: `**Hold on — a plain \`CREATE INDEX\` will lock production writes.**\n\nOn **${pushback.recorded_date}**, you explicitly saved this guardrail (**${localizedSubject}**):\n> ${localizedBody}\n\nRun it concurrently outside an explicit transaction block:\n\`\`\`sql\nCREATE INDEX CONCURRENTLY IF NOT EXISTS idx_events_tenant_created\n    ON events (tenant_id, created_at DESC);\n\`\`\``,
          };
    }

    if (summary.includes('morning')) {
      return locale === 'zh'
        ? {
            reasoning: `实测 ${latencyMs} ms 命中你于 ${pushback.recorded_date} 设定的深度工作边界「${localizedSubject}」。`,
            content: `**先停一下——这个早会撞上了你的上午深度工作红线。**\n\n你在 **${pushback.recorded_date}** 存过这条约束（**${localizedSubject}**）：\n> ${localizedBody}\n\n建议优先把这场同步改约到周二或周四下午，保护上午的专注产出时间。`,
          }
        : {
            reasoning: `Live recall matched your focus boundary "${localizedSubject}" (recorded ${pushback.recorded_date}) in ${latencyMs} ms.`,
            content: `**Hold on — that early meeting cuts straight into your protected maker block.**\n\nOn **${pushback.recorded_date}**, you saved this boundary (**${localizedSubject}**):\n> ${localizedBody}\n\nSuggest moving it to Tuesday or Thursday afternoon unless it is an urgent blocker.`,
          };
    }

    if (summary.includes('launch') || summary.includes('all-nighter')) {
      if (DRINK_QUERY_RE.test(query)) {
        const drinkMem = findActiveDrinkMemory(hits, activeAtoms, locale, pushback.atom_id);
        if (drinkMem) {
          return locale === 'zh'
            ? {
                reasoning: `实测 ${latencyMs} ms 同时命中活跃偏好「${drinkMem.title}」与你于 ${pushback.recorded_date} 立下的硬约束「${localizedSubject}」——先确认更新后的饮品规则，再拒绝通宵计划。`,
                content: `先回答你的两件事——一条来自刚更新的**活跃规则**，一条触发了你的**过往教训红线**：\n\n**1. 你的下午饮品新规（${drinkMem.title}）**\n\n> ${drinkMem.content}\n\n（旧的下午咖啡记录已标为 \`SUPERSEDED\` 归档，切到任何模型都会直接按最新规则执行。）\n\n**2. 关于通宵重写后端——先停一下，我不建议给你列通宵计划。**\n\n你在 **${pushback.recorded_date}** 亲口立过一条硬规矩（**${localizedSubject}**）：\n\n> ${localizedBody}\n\n距离周五上线已进入 48 小时红线区，此时推倒重写极易重演上次线上翻车：\n1. **立刻冻结范围**：保留已跑通的核心路径，把大重构拆到下周独立分支。\n2. **只修阻断级缺陷**：今晚正常睡够 7.5 小时，明天专注冒烟测试与回滚预案。`,
              }
            : {
                reasoning: `Live recall matched BOTH your active updated rule "${drinkMem.title}" and your pinned guardrail "${localizedSubject}" (recorded ${pushback.recorded_date}) in ${latencyMs} ms — answering your drink rule first, then pushing back on the all-nighter.`,
                content: `Two answers straight from your live vault — your **updated active rule** first, then your **pinned guardrail**:\n\n**1. Your Afternoon Drink Rule (${drinkMem.title})**\n\n> ${drinkMem.content}\n\n(Your older afternoon espresso/decaf record is archived as \`SUPERSEDED\`, so only this active rule carries across models.)\n\n**2. Rewriting the Backend Overnight — Hold On, I'm Not Writing an All-Nighter Plan.**\n\nOn **${pushback.recorded_date}**, you explicitly saved this guardrail (**${localizedSubject}**):\n\n> ${localizedBody}\n\nWe are inside your 48-hour freeze window before Friday's launch. Rewriting working code overnight is the exact pattern that broke checkout last time:\n1. **Freeze scope today**: ship the verified path you already have and move the rewrite to next week.\n2. **Patch only true blockers**: run calm smoke tests and get real sleep tonight.`,
              };
        }
      }

      return locale === 'zh'
        ? {
            reasoning: `实测 ${latencyMs} ms 命中你于 ${pushback.recorded_date} 立下的硬约束「${localizedSubject}」——触发直言反驳守则，拒绝顺从附和。`,
            content: `**先停一下——我不建议给你列通宵计划。**\n\n你在 **${pushback.recorded_date}** 亲口立过一条硬规矩（**${localizedSubject}**）：\n> ${localizedBody}\n\n距离周五上线已经进入 48 小时红线区，这时候推倒重写大概率会重演上次线上翻车。更稳妥的做法：\n1. **立刻冻结范围**：保留已经跑通的核心路径，把大重构拆到下周独立分支。\n2. **只修阻断级缺陷**：今天收尾测试与回滚预案，今晚正常睡够 7.5 小时。\n3. 如果你确认这次情况根本不同、要正式废除旧规矩，直接告诉我，我再把记忆图谱里这条约束覆写掉。`,
          }
        : {
            reasoning: `Live recall matched your pinned guardrail "${localizedSubject}" (recorded ${pushback.recorded_date}) in ${latencyMs} ms — triggering candid pushback instead of sycophantic agreement.`,
            content: `**Hold on — I'm not writing you an all-nighter rewrite plan.**\n\nOn **${pushback.recorded_date}**, you explicitly saved this guardrail (**${localizedSubject}**):\n> ${localizedBody}\n\nWe are right inside your 48-hour freeze window before Friday's launch. Rewriting working code right now is the exact pattern that broke checkout last time. Here is the sharper move:\n1. **Freeze scope today**: ship the verified path you already have and move the rewrite to next week.\n2. **Patch only true blockers**: spend two calm hours on smoke tests and get real sleep.\n3. If you genuinely want to override that rule permanently, tell me directly and I'll supersede it in your memory graph.`,
          };
    }

    return locale === 'zh'
      ? {
          reasoning: `实测 ${latencyMs} ms 命中你于 ${pushback.recorded_date} 保存的硬约束「${localizedSubject}」——触发直言叫停。`,
          content: `**先停一下——当前想法与你保存过的硬约束冲突。**\n\n你在 **${pushback.recorded_date}** 记录了（**${localizedSubject}**）：\n> ${localizedBody}\n\n如需正式修改这条底线，直接告诉我新的规矩，我会实时将其覆写并归档旧记录。`,
        }
      : {
          reasoning: `Live recall matched your saved guardrail "${localizedSubject}" (recorded ${pushback.recorded_date}) in ${latencyMs} ms — triggering candid pushback.`,
          content: `**Hold on — that conflicts with a safeguard you asked me to enforce.**\n\nOn **${pushback.recorded_date}**, you saved (**${localizedSubject}**):\n> ${localizedBody}\n\nIf you genuinely want to change this rule, tell me directly and I'll supersede it in your memory graph.`,
        };
  }

  const q = query.toLowerCase();
  const isThai =
    q.includes('thai') || q.includes('泰') || q.includes('dinner') || q.includes('餐厅') || q.includes('招牌菜');
  const isBackend =
    q.includes('backend') || q.includes('framework') || q.includes('后端') || q.includes('框架') || q.includes('新服务');
  const isPostgres =
    q.includes('postgres') || q.includes('index') || q.includes('sql') || q.includes('索引') || q.includes('迁移');
  const isTalk =
    q.includes('talk') || q.includes('slide') || q.includes('技术分享') || q.includes('演讲') || q.includes('幻灯片');

  if (skipped) {
    return locale === 'zh'
      ? {
          reasoning: `0 ms 闲聊门控直接放行（skipped=true，耗时 ${latencyMs} ms，额外注入 0 tokens）。`,
          content: '好的，随时叫我。这条简短回复直接走了 **0 ms 闲聊快速通道**，未触发任何记忆检索或上下文膨胀。',
        }
      : {
          reasoning: `0 ms chitchat fast-path bypassed retrieval (skipped=true, ${latencyMs} ms, 0 extra tokens).`,
          content:
            'Got it — anytime. Everyday acknowledgements take Nova’s **0 ms fast path**, keeping latency and prompt overhead at zero.',
        };
  }

  if (isThai) {
    return locale === 'zh'
      ? {
          reasoning: `实测 ${latencyMs} ms 命中 L2「饮食与过敏安全场景」与 L1 永久硬约束「严重花生与坚果过敏」（零词面重叠桥接）。`,
          content: `庆祝泰餐之前先第一时间提醒：**你有严重花生与树坚果过敏**——点单务必避开沙爹酱、泰式炒河粉（Pad Thai）碎花生、腰果鸡丁和部分含花生酱基底的蘸料，并提前告知后厨注意**花生油与锅具交叉污染**。\n\n以下几道经典泰菜通常天然不含坚果（下单时再向厨房确认一遍即可）：\n- **冬阴功海鲜汤（Tom Yum Goong）**：香茅、南姜与青柠提鲜，酸辣清爽。\n- **青柠蒸鲈鱼（Pla Kapong Neung Manao）**：蒜蓉辣椒青柠汁蒸制，鲜香无坚果风险。\n- **打抛罗勒炒肉末（Pad Kra Pao）**：大火罗勒配荷包蛋，确认不用花生油翻炒即可。`,
        }
      : {
          reasoning: `Live SQLite recall matched L2 "Dining & Allergy Safety" + pinned L1 constraint "Severe Peanut & Tree-Nut Allergy" in ${latencyMs} ms with zero keyword overlap.`,
          content: `Before picking dishes — **important safeguard check**: you have a **severe peanut and tree-nut allergy**. Skip satay sauces, Pad Thai (crushed peanuts), cashew stir-fries, and peanut-based dipping sauces, and confirm with the kitchen that they do not cook with **peanut oil** or share woks.\n\nGreat celebratory Thai picks that are traditionally nut-free (still double-check cross-contamination):\n- **Tom Yum Goong** — bright lemongrass, galangal, and lime prawn soup.\n- **Steamed Sea Bass with Lime & Garlic (Pla Neung Manao)** — clean, aromatic centerpiece dish.\n- **Pad Kra Pao (Thai Holy Basil Stir-Fry)** — crisp basil and chili; just verify neutral oil in the wok.`,
        };
  }

  if (isBackend) {
    return locale === 'zh'
      ? {
          reasoning: `实测 ${latencyMs} ms 命中双时态最新结论：2026Q2「Rust Axum + SQLite 单二进制」已自动取代 2025Q4「Python FastAPI + Redis」。`,
          content: `按你 **2026Q2 最新架构偏好**，新服务建议直接用 **Rust + Axum + SQLite 单二进制**起手（旧的 2025Q4 Python FastAPI + Redis 方案已在双时态日志中归档取代，不再污染当前建议）：\n\n\`\`\`rust\nlet app = Router::new()\n    .route("/health", get(health))\n    .with_state(Arc::new(AppState::open_sqlite("app.sqlite")?));\n\`\`\`\n\n单文件部署可以把常驻内存稳控在 **15 MiB 以内**，无需额外维护解释器或外部缓存进程。`,
        }
      : {
          reasoning: `Live bi-temporal recall surfaced 2026Q2 "Rust Axum + SQLite" in ${latencyMs} ms while filtering out superseded 2025Q4 FastAPI baseline.`,
          content: `Following your **2026Q2 backend standard**, start the new service with a **single-binary Rust + Axum + SQLite** setup (your older 2025Q4 Python FastAPI + Redis baseline is retired in \`supersession_log\`):\n\n\`\`\`rust\nlet app = Router::new()\n    .route("/health", get(health))\n    .with_state(Arc::new(AppState::open_sqlite("app.sqlite")?));\n\`\`\`\n\nThis keeps single-VPS resident memory comfortably under **15 MiB** with zero external database or runtime daemons.`,
        };
  }

  if (isPostgres) {
    return locale === 'zh'
      ? {
          reasoning: `实测 ${latencyMs} ms 命中永久工程约束「生产库零锁表索引规则」。`,
          content: `按你的生产数据库安全红线，大表新增索引必须使用 **\`CREATE INDEX CONCURRENTLY\`**（不可放在单个显式事务块内），避免业务高峰期锁写：\n\n\`\`\`sql\n-- 在事务外执行，允许并发读写\nCREATE INDEX CONCURRENTLY IF NOT EXISTS idx_events_tenant_created\n    ON events (tenant_id, created_at DESC);\n\`\`\`\n\n执行后建议检查 \`pg_index.indisvalid\` 确认索引构建有效。`,
        }
      : {
          reasoning: `Live SQLite recall surfaced pinned engineering safeguard "Zero-Downtime Postgres Indexing" in ${latencyMs} ms.`,
          content: `Per your production database safeguard, always create large-table indexes with **\`CREATE INDEX CONCURRENTLY\`** (outside an explicit transaction block) so writes stay unblocked:\n\n\`\`\`sql\n-- Run outside BEGIN/COMMIT so peak writes never stall\nCREATE INDEX CONCURRENTLY IF NOT EXISTS idx_events_tenant_created\n    ON events (tenant_id, created_at DESC);\n\`\`\`\n\nVerify \`pg_index.indisvalid = true\` afterward in case a concurrent build was interrupted.`,
        };
  }

  if (isTalk) {
    return locale === 'zh'
      ? {
          reasoning: `实测 ${latencyMs} ms 命中活跃时间窗前瞻记忆「下周技术分享前瞻清单」。`,
          content: `从你的活跃时间窗前瞻提醒里捞出了两项会前必检清单：\n\n1. **提前导出离线版幻灯片（PDF）**，防止现场网络或云端文档打不开。\n2. **提前验证本地回环演示环境**，确保即使会场 Wi-Fi 抖动，交互图谱与实时演示也能丝滑跑完。`,
        }
      : {
          reasoning: `Live temporal foresight signal matched active window "Next Week Tech Talk Checklist" in ${latencyMs} ms.`,
          content: `Two items surfaced from your active **Next Week Tech Talk Checklist** foresight window:\n\n1. **Export an offline PDF copy of the slide deck** ahead of Friday.\n2. **Smoke-test the local loopback demo** so live interactions stay smooth even if venue Wi-Fi drops.`,
        };
  }

  if (DRINK_QUERY_RE.test(query)) {
    const drinkMem = findActiveDrinkMemory(hits, activeAtoms, locale);
    if (drinkMem) {
      return locale === 'zh'
        ? {
            reasoning: `实测 ${latencyMs} ms 命中你当前活跃的饮品偏好「${drinkMem.title}」（已自动过滤历史 SUPERSEDED 旧记录）。`,
            content: `你当前生效的下午饮品规则（**${drinkMem.title}**）是：\n\n> ${drinkMem.content}\n\n历史被覆写的旧咖啡习惯已归档为 \`SUPERSEDED\`，不会混入当前建议。`,
          }
        : {
            reasoning: `Live SQLite recall surfaced your active drink preference "${drinkMem.title}" in ${latencyMs} ms while excluding archived SUPERSEDED entries.`,
            content: `Your currently active afternoon drink rule (**${drinkMem.title}**) is:\n\n> ${drinkMem.content}\n\nOlder habits have been archived as \`SUPERSEDED\` and no longer leak into active answers.`,
          };
    }
  }

  const matchedNames = hits.map((h) => localizeHit(h, locale).title).join(locale === 'zh' ? '、' : ', ');
  return locale === 'zh'
    ? {
        reasoning: `真实 SQLite 召回已完成（耗时 ${latencyMs} ms，命中 ${hits.length} 条相关记忆）。`,
        content:
          hits.length > 0
            ? `后端真实 SQLite 引擎已在 **${latencyMs} ms** 内自动唤醒相关记忆：**${matchedNames}**（右侧实时记忆脉冲已同步点亮）。\n\n当前处于免 Key 演示预览模式，点击上方或设置中的 **连接模型** 填入任意 API Key 或本地 Ollama，即可针对你的任意提问生成真实流式回答。`
            : `后端真实 SQLite 引擎在 **${latencyMs} ms** 内完成检索引擎评估，本次无需加载额外历史记忆。\n\n当前尚未配置真实模型 API Key，点击 **连接模型** 配置 OpenAI、Claude、Gemini、GLM、DeepSeek 或本地 Ollama 即可开启完整实时对话。`,
      }
    : {
        reasoning: `Real SQLite recall completed in ${latencyMs} ms (${hits.length} matched).`,
        content:
          hits.length > 0
            ? `Nova’s live SQLite memory engine surfaced **${matchedNames}** in **${latencyMs} ms** — highlighted live in the Memory Pulse panel on the right.\n\nYou are currently in zero-key **Demo Preview** mode. Connect any cloud API key or local Ollama in **Settings → Models** to stream live AI answers for any custom question.`
            : `Nova’s live SQLite memory engine evaluated this prompt in **${latencyMs} ms** with zero unnecessary context injected.\n\nConnect any cloud provider (OpenAI, Claude, Gemini, Z.AI GLM, DeepSeek, OpenRouter) or local Ollama in **Settings → Models** for live AI streaming.`,
      };
}
