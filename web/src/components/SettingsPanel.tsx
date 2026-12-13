import React, { useState } from 'react';
import { motion } from 'framer-motion';
import {
  CheckCircle2,
  Clock,
  Cpu,
  Play,
  Plug,
  Plus,
  RefreshCw,
  Shield,
  Sparkles,
  Trash2,
  Wrench,
  XCircle,
} from 'lucide-react';
import { api } from '../api';
import { localizeJob, type Dict, type Locale } from '../i18n';
import type {
  DeliveryStatusSnapshot,
  HealthResponse,
  McpServerConfigView,
  ModelProfileStatus,
  ProviderKind,
  ProviderTemplate,
  ProviderTestResult,
  ScheduledJob,
  SkillEntry,
  TraceSummary,
} from '../types';

interface SettingsPanelProps {
  health: HealthResponse | null;
  models: ModelProfileStatus[];
  templates: ProviderTemplate[];
  activeModelId: string;
  onSelectModel: (id: string) => void;
  jobs: ScheduledJob[];
  skills: SkillEntry[];
  mcpConfigs: Record<string, McpServerConfigView>;
  delivery: DeliveryStatusSnapshot | null;
  traces: TraceSummary[];
  onRefreshAll: () => Promise<void>;
  locale: Locale;
  dict: Dict;
}

export const SettingsPanel: React.FC<SettingsPanelProps> = ({
  health,
  models,
  templates,
  activeModelId,
  onSelectModel,
  jobs,
  skills,
  mcpConfigs,
  delivery,
  traces,
  onRefreshAll,
  locale,
  dict,
}) => {
  // Model Editor State
  const [showModelForm, setShowModelForm] = useState(false);
  const [mId, setMId] = useState('');
  const [mLabel, setMLabel] = useState('');
  const [mPreset, setMPreset] = useState('openai');
  const [mKind, setMKind] = useState<ProviderKind>('openai_responses');
  const [mBaseUrl, setMBaseUrl] = useState('https://api.openai.com/v1');
  const [mModel, setMModel] = useState('gpt-6.3-astra');
  const [mKeyEnv, setMKeyEnv] = useState('NOVA_OPENAI_API_KEY');
  const [mApiKey, setMApiKey] = useState('');
  const [mAllowOff, setMAllowOff] = useState(true);
  const [mVision, setMVision] = useState(true);
  const [mSaving, setMSaving] = useState(false);
  const [mFeedback, setMFeedback] = useState('');
  const [testingId, setTestingId] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<Record<string, ProviderTestResult>>({});

  // MCP Form State
  const [showMcpForm, setShowMcpForm] = useState(false);
  const [mcpName, setMcpName] = useState('');
  const [mcpCommand, setMcpCommand] = useState('');
  const [mcpArgs, setMcpArgs] = useState('');
  const [mcpTier, setMcpTier] = useState('read_only');
  const [mcpDesc, setMcpDesc] = useState('');
  const [mcpNotice, setMcpNotice] = useState('');
  const [mcpInspectMap, setMcpInspectMap] = useState<
    Record<string, { ok: boolean; detail: string; tools: string[] }>
  >({});

  // Scheduler feedback
  const [jobNotice, setJobNotice] = useState('');

  const applyTemplate = (tpl: ProviderTemplate) => {
    setMPreset(tpl.id);
    setMKind(tpl.kind);
    setMBaseUrl(tpl.default_base_url);
    setMKeyEnv(tpl.default_api_key_env);
    setMAllowOff(tpl.allow_disable_thinking);
    setMVision(tpl.supports_vision);
    const firstModel = tpl.suggested_models[0] ?? '';
    setMModel(firstModel);
    if (!mId || templates.some((t) => mId.startsWith(`${t.id}_`))) {
      setMId(`${tpl.id}_${(firstModel || 'model').replace(/[^a-zA-Z0-9]/g, '_').toLowerCase()}`);
    }
    setMLabel(`${tpl.name}${firstModel ? ` · ${firstModel}` : ''}`);
  };

  const openEditModel = (prof: ModelProfileStatus) => {
    setShowModelForm(true);
    setMId(prof.id);
    setMLabel(prof.label);
    setMPreset(prof.provider_preset);
    setMKind(prof.kind);
    setMBaseUrl(prof.base_url);
    setMModel(prof.model);
    setMKeyEnv(prof.api_key_env);
    setMApiKey('');
    setMAllowOff(prof.allow_disable_thinking);
    setMVision(prof.supports_vision);
    setMFeedback('');
  };

  const handleSaveModel = async (e: React.FormEvent) => {
    e.preventDefault();
    setMSaving(true);
    setMFeedback('');
    try {
      await api.upsertModel({
        id: mId.trim() || `custom_${Date.now()}`,
        label: mLabel.trim() || mModel.trim(),
        provider_preset: mPreset,
        kind: mKind,
        base_url: mBaseUrl.trim(),
        api_key_env: mKeyEnv.trim(),
        api_key: mApiKey.trim() || undefined,
        model: mModel.trim(),
        allow_disable_thinking: mAllowOff,
        preserve_reasoning_content: mPreset === 'zai' && !mAllowOff,
        supports_vision: mVision,
      });
      setMApiKey('');
      setShowModelForm(false);
      setMFeedback(dict.savedToast);
      await onRefreshAll();
    } catch (err) {
      setMFeedback(err instanceof Error ? err.message : 'Save failed');
    } finally {
      setMSaving(false);
    }
  };

  const handleTestProfile = async (prof: ModelProfileStatus) => {
    setTestingId(prof.id);
    try {
      const res = await api.testModel({ profile_id: prof.id });
      setTestResults((prev) => ({ ...prev, [prof.id]: res }));
    } catch (err) {
      setTestResults((prev) => ({
        ...prev,
        [prof.id]: {
          ok: false,
          latency_ms: 0,
          status_code: 0,
          detail: err instanceof Error ? err.message : 'Test failed',
        },
      }));
    } finally {
      setTestingId(null);
    }
  };

  const handleTestForm = async () => {
    setTestingId('__form__');
    try {
      const res = await api.testModel({
        kind: mKind,
        base_url: mBaseUrl,
        model: mModel,
        api_key: mApiKey || undefined,
        api_key_env: mKeyEnv,
      });
      setTestResults((prev) => ({ ...prev, __form__: res }));
    } catch (err) {
      setTestResults((prev) => ({
        ...prev,
        __form__: {
          ok: false,
          latency_ms: 0,
          status_code: 0,
          detail: err instanceof Error ? err.message : 'Test failed',
        },
      }));
    } finally {
      setTestingId(null);
    }
  };

  const handleDeleteModel = async (id: string) => {
    await api.deleteModel(id);
    await onRefreshAll();
  };

  const handleAddMcp = async (e: React.FormEvent) => {
    e.preventDefault();
    setMcpNotice('');
    try {
      await api.upsertMcp({
        name: mcpName.trim(),
        transport: 'stdio',
        command: mcpCommand.trim(),
        args: mcpArgs
          .split(/\s+/)
          .map((s) => s.trim())
          .filter(Boolean),
        url: '',
        tier: mcpTier,
        idle_ttl_secs: 900,
        description: mcpDesc.trim(),
      });
      setMcpName('');
      setMcpCommand('');
      setMcpArgs('');
      setMcpDesc('');
      setShowMcpForm(false);
      setMcpNotice(dict.savedToast);
      await onRefreshAll();
    } catch (err) {
      setMcpNotice(err instanceof Error ? err.message : 'Failed to save MCP server');
    }
  };

  const handleInspectMcp = async (name: string) => {
    setMcpInspectMap((prev) => ({
      ...prev,
      [name]: { ok: true, detail: dict.testing, tools: [] },
    }));
    try {
      const res = await api.inspectMcp(name);
      setMcpInspectMap((prev) => ({
        ...prev,
        [name]: {
          ok: res.ok,
          detail: res.ok
            ? `${res.tools_count ?? res.tools.length} ${dict.mcpToolsUnit} (${res.latency_ms ?? 0} ms)`
            : res.error || 'Connection failed',
          tools: res.tools.map((t) => t.name || 'tool'),
        },
      }));
      await onRefreshAll();
    } catch (err) {
      setMcpInspectMap((prev) => ({
        ...prev,
        [name]: {
          ok: false,
          detail: err instanceof Error ? err.message : 'Failed',
          tools: [],
        },
      }));
    }
  };

  const handleToggleJob = async (job: ScheduledJob) => {
    await api.toggleJob(job.id, !job.enabled);
    await onRefreshAll();
  };

  const handleRunJob = async (job: ScheduledJob) => {
    const loc = localizeJob(job, locale);
    setJobNotice(`${loc.name}…`);
    try {
      const res = await api.runJobNow(job.id);
      const statusText =
        res.status === 'ok_manual'
          ? dict.statusOkManual
          : res.status === 'ok'
            ? dict.statusOk
            : res.status;
      setJobNotice(`${loc.name}: ${statusText}`);
      await onRefreshAll();
    } catch (err) {
      setJobNotice(err instanceof Error ? err.message : 'Run failed');
    }
  };

  const currentTpl = templates.find((t) => t.id === mPreset);

  return (
    <div className="mx-auto max-w-6xl space-y-5">
      {/* 1. Multi-Model & Provider Manager */}
      <section className="nova-surface rounded-2xl p-4 sm:p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="flex items-center gap-2 text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
              <Cpu className="h-4 w-4" style={{ color: 'var(--accent)' }} />
              <span>{dict.settingsModelsTitle}</span>
            </div>
            <p className="mt-0.5 text-xs" style={{ color: 'var(--text-secondary)' }}>
              {dict.settingsModelsSub}
            </p>
          </div>
          <button
            type="button"
            onClick={() => {
              setShowModelForm((v) => !v);
              if (!showModelForm && templates[0]) applyTemplate(templates[1] ?? templates[0]);
            }}
            className="inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold transition hover:opacity-90"
            style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
          >
            <Plus className="h-3.5 w-3.5" /> {dict.addModel}
          </button>
        </div>

        {mFeedback && (
          <div
            className="mt-3 rounded-xl border px-3 py-2 text-xs"
            style={{
              borderColor: 'var(--accent)',
              backgroundColor: 'var(--accent-soft)',
              color: 'var(--text-primary)',
            }}
          >
            {mFeedback}
          </div>
        )}

        {showModelForm && (
          <motion.form
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            onSubmit={handleSaveModel}
            className="nova-elevated mt-4 space-y-3 rounded-xl p-4 text-xs"
          >
            <div className="flex flex-wrap gap-1.5">
              {templates.map((tpl) => (
                <button
                  key={tpl.id}
                  type="button"
                  onClick={() => applyTemplate(tpl)}
                  className="rounded-lg border px-2.5 py-1 text-[11px] font-medium transition"
                  style={{
                    borderColor: mPreset === tpl.id ? 'var(--accent)' : 'var(--border-hairline)',
                    backgroundColor: mPreset === tpl.id ? 'var(--accent-soft)' : 'transparent',
                    color: mPreset === tpl.id ? 'var(--accent)' : 'var(--text-secondary)',
                  }}
                >
                  {tpl.name}
                </button>
              ))}
            </div>

            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              <label className="space-y-1">
                <span style={{ color: 'var(--text-secondary)' }}>{dict.fieldProfileId}</span>
                <input
                  value={mId}
                  onChange={(e) => setMId(e.target.value)}
                  required
                  className="w-full rounded-lg border hairline px-3 py-2 font-mono text-xs outline-none focus:border-teal-400"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              </label>
              <label className="space-y-1">
                <span style={{ color: 'var(--text-secondary)' }}>{dict.fieldDisplayName}</span>
                <input
                  value={mLabel}
                  onChange={(e) => setMLabel(e.target.value)}
                  className="w-full rounded-lg border hairline px-3 py-2 text-xs outline-none focus:border-teal-400"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              </label>
              <label className="space-y-1">
                <span style={{ color: 'var(--text-secondary)' }}>{dict.fieldModelId}</span>
                <input
                  value={mModel}
                  onChange={(e) => setMModel(e.target.value)}
                  required
                  className="w-full rounded-lg border hairline px-3 py-2 font-mono text-xs outline-none focus:border-teal-400"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              </label>
              <label className="space-y-1 sm:col-span-2">
                <span style={{ color: 'var(--text-secondary)' }}>{dict.fieldBaseUrl}</span>
                <input
                  value={mBaseUrl}
                  onChange={(e) => setMBaseUrl(e.target.value)}
                  required
                  className="w-full rounded-lg border hairline px-3 py-2 font-mono text-xs outline-none focus:border-teal-400"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              </label>
              <label className="space-y-1">
                <span style={{ color: 'var(--text-secondary)' }}>{dict.fieldProtocol}</span>
                <select
                  value={mKind}
                  onChange={(e) => setMKind(e.target.value as ProviderKind)}
                  className="w-full rounded-lg border hairline px-3 py-2 text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                >
                  <option value="openai_chat">OpenAI Chat Completions</option>
                  <option value="anthropic_messages">Anthropic Messages</option>
                  <option value="openai_responses">OpenAI Responses</option>
                </select>
              </label>
              <label className="space-y-1">
                <span style={{ color: 'var(--text-secondary)' }}>{dict.fieldEnvVar}</span>
                <input
                  value={mKeyEnv}
                  onChange={(e) => setMKeyEnv(e.target.value)}
                  placeholder={dict.fieldEnvPlaceholder}
                  className="w-full rounded-lg border hairline px-3 py-2 font-mono text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              </label>
              <label className="space-y-1 sm:col-span-2">
                <span style={{ color: 'var(--text-secondary)' }}>
                  {dict.fieldApiKeyLabel}
                </span>
                <input
                  type="password"
                  value={mApiKey}
                  onChange={(e) => setMApiKey(e.target.value)}
                  placeholder={dict.fieldApiKeyPlaceholder}
                  className="w-full rounded-lg border hairline px-3 py-2 font-mono text-xs outline-none focus:border-teal-400"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              </label>
            </div>

            {currentTpl && currentTpl.suggested_models.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="text-[11px]" style={{ color: 'var(--text-muted)' }}>
                  {dict.suggestedLabel}
                </span>
                {currentTpl.suggested_models.map((sm) => (
                  <button
                    key={sm}
                    type="button"
                    onClick={() => {
                      setMModel(sm);
                      setMLabel(`${currentTpl.name} · ${sm}`);
                    }}
                    className="rounded-md border hairline px-2 py-0.5 font-mono text-[11px] hover:border-teal-400"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {sm}
                  </button>
                ))}
              </div>
            )}

            <div className="flex flex-wrap items-center gap-4">
              <label className="inline-flex items-center gap-1.5" style={{ color: 'var(--text-secondary)' }}>
                <input
                  type="checkbox"
                  checked={mVision}
                  onChange={(e) => setMVision(e.target.checked)}
                />
                {dict.optVisionInput}
              </label>
              <label className="inline-flex items-center gap-1.5" style={{ color: 'var(--text-secondary)' }}>
                <input
                  type="checkbox"
                  checked={mAllowOff}
                  onChange={(e) => setMAllowOff(e.target.checked)}
                />
                {dict.optAllowDisableThinking}
              </label>
            </div>

            {testResults.__form__ && (
              <div
                className="flex items-center gap-2 rounded-lg border px-3 py-2 text-xs"
                style={{
                  borderColor: testResults.__form__.ok ? 'var(--accent)' : 'var(--rose)',
                  color: testResults.__form__.ok ? 'var(--accent)' : 'var(--rose)',
                }}
              >
                {testResults.__form__.ok ? (
                  <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
                ) : (
                  <XCircle className="h-3.5 w-3.5 shrink-0" />
                )}
                <span>{testResults.__form__.detail}</span>
              </div>
            )}

            <div className="flex flex-wrap gap-2">
              <button
                type="submit"
                disabled={mSaving}
                className="rounded-lg px-4 py-2 text-xs font-semibold transition hover:opacity-90"
                style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
              >
                {dict.save}
              </button>
              <button
                type="button"
                onClick={() => void handleTestForm()}
                disabled={testingId === '__form__'}
                className="rounded-lg border hairline px-3.5 py-2 text-xs font-medium hover:bg-white/10"
                style={{ color: 'var(--text-primary)' }}
              >
                {testingId === '__form__' ? dict.testing : dict.testConnection}
              </button>
              <button
                type="button"
                onClick={() => setShowModelForm(false)}
                className="rounded-lg border hairline px-3.5 py-2 text-xs"
                style={{ color: 'var(--text-secondary)' }}
              >
                {dict.cancel}
              </button>
            </div>
          </motion.form>
        )}

        {/* Active Model Cards */}
        <div className="mt-4 grid gap-3 md:grid-cols-2 lg:grid-cols-3">
          {models.map((prof) => {
            const selected = activeModelId === prof.id;
            const tr = testResults[prof.id];
            const isBuiltin = prof.id === 'primary' || prof.id === 'worker' || prof.id === 'fast';
            return (
              <div
                key={prof.id}
                className="nova-elevated flex flex-col justify-between rounded-xl p-3.5 text-xs transition"
                style={{
                  borderColor: selected ? 'var(--accent)' : 'var(--border-hairline)',
                }}
              >
                <div>
                  <div className="flex items-start justify-between gap-2">
                    <button
                      type="button"
                      onClick={() => onSelectModel(prof.id)}
                      className="text-left"
                    >
                      <div className="font-semibold" style={{ color: 'var(--text-primary)' }}>
                        {prof.label}
                      </div>
                      <div className="mt-0.5 font-mono text-[11px]" style={{ color: 'var(--text-muted)' }}>
                        {prof.model}
                      </div>
                    </button>
                    <span
                      className="shrink-0 rounded-full px-2 py-0.5 text-[10px] font-medium"
                      style={{
                        backgroundColor: prof.has_api_key
                          ? 'var(--accent-soft)'
                          : 'var(--amber-soft)',
                        color: prof.has_api_key ? 'var(--accent)' : 'var(--amber)',
                      }}
                    >
                      {!prof.requires_api_key
                        ? dict.localNoKey
                        : prof.has_api_key
                          ? dict.ready
                          : dict.keyNeeded}
                    </span>
                  </div>

                  <div
                    className="mt-2 truncate font-mono text-[10px]"
                    style={{ color: 'var(--text-muted)' }}
                    title={prof.base_url}
                  >
                    {prof.base_url}
                  </div>
                </div>

                {tr && (
                  <div
                    className="mt-2 truncate rounded-md px-2 py-1 text-[10px]"
                    style={{
                      backgroundColor: tr.ok ? 'var(--accent-soft)' : 'rgba(244,63,94,0.12)',
                      color: tr.ok ? 'var(--accent)' : 'var(--rose)',
                    }}
                    title={tr.detail}
                  >
                    {tr.detail}
                  </div>
                )}

                <div className="mt-3 flex flex-wrap items-center gap-1.5 border-t hairline pt-2.5">
                  <button
                    type="button"
                    onClick={() => openEditModel(prof)}
                    className="rounded-md border hairline px-2 py-1 text-[11px] hover:bg-white/10"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {dict.edit}
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleTestProfile(prof)}
                    disabled={testingId === prof.id}
                    className="rounded-md border hairline px-2 py-1 text-[11px] hover:bg-white/10"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {testingId === prof.id ? dict.testing : dict.testConnection}
                  </button>
                  {!isBuiltin && (
                    <button
                      type="button"
                      onClick={() => void handleDeleteModel(prof.id)}
                      className="ml-auto rounded-md p-1 text-rose-400 hover:bg-rose-500/10"
                      aria-label={dict.delete}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* 2. Lazy MCP Integrations & Installed Skills */}
      <div className="grid gap-4 lg:grid-cols-2">
        <section className="nova-surface rounded-2xl p-4 sm:p-5">
          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="flex items-center gap-2 text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
                <Plug className="h-4 w-4" style={{ color: 'var(--accent)' }} />
                <span>{dict.settingsMcpTitle}</span>
              </div>
              <p className="mt-0.5 text-xs" style={{ color: 'var(--text-secondary)' }}>
                {dict.settingsMcpSub}
              </p>
            </div>
            <button
              type="button"
              onClick={() => setShowMcpForm((v) => !v)}
              className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-lg border hairline px-2.5 py-1.5 text-xs hover:bg-white/10"
              style={{ color: 'var(--text-primary)' }}
            >
              <Plus className="h-3.5 w-3.5" /> {dict.addMcp}
            </button>
          </div>

          {mcpNotice && (
            <div className="mt-2 text-xs" style={{ color: 'var(--accent)' }}>
              {mcpNotice}
            </div>
          )}

          {showMcpForm && (
            <form onSubmit={handleAddMcp} className="nova-elevated mt-3 space-y-2.5 rounded-xl p-3 text-xs">
              <div className="grid gap-2 sm:grid-cols-2">
                <input
                  value={mcpName}
                  onChange={(e) => setMcpName(e.target.value)}
                  placeholder={dict.mcpNamePlaceholder}
                  required
                  className="rounded-lg border hairline px-2.5 py-1.5 font-mono text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
                <select
                  value={mcpTier}
                  onChange={(e) => setMcpTier(e.target.value)}
                  className="rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                >
                  <option value="read_only">{dict.mcpTierReadOnly}</option>
                  <option value="local_write">{dict.mcpTierLocalWrite}</option>
                  <option value="external_side_effect">{dict.mcpTierExternalHitl}</option>
                </select>
                <input
                  value={mcpCommand}
                  onChange={(e) => setMcpCommand(e.target.value)}
                  placeholder={dict.mcpCommandPlaceholder}
                  required
                  className="rounded-lg border hairline px-2.5 py-1.5 font-mono text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
                <input
                  value={mcpArgs}
                  onChange={(e) => setMcpArgs(e.target.value)}
                  placeholder={dict.mcpArgsPlaceholder}
                  className="rounded-lg border hairline px-2.5 py-1.5 font-mono text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              </div>
              <input
                value={mcpDesc}
                onChange={(e) => setMcpDesc(e.target.value)}
                placeholder={dict.mcpDescPlaceholder}
                className="w-full rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
                style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
              />
              <div className="flex gap-2">
                <button
                  type="submit"
                  className="rounded-lg px-3 py-1.5 text-xs font-semibold"
                  style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                >
                  {dict.save}
                </button>
                <button
                  type="button"
                  onClick={() => setShowMcpForm(false)}
                  className="rounded-lg border hairline px-3 py-1.5 text-xs"
                  style={{ color: 'var(--text-secondary)' }}
                >
                  {dict.cancel}
                </button>
              </div>
            </form>
          )}

          <div className="mt-3 space-y-2 text-xs">
            {Object.keys(mcpConfigs).length === 0 ? (
              <div className="rounded-xl border border-dashed hairline p-4 text-center" style={{ color: 'var(--text-muted)' }}>
                {dict.mcpEmptyState}
              </div>
            ) : (
              Object.entries(mcpConfigs).map(([name, cfg]) => {
                const probe = mcpInspectMap[name];
                return (
                  <div key={name} className="nova-elevated rounded-xl p-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <span className="font-mono font-semibold" style={{ color: 'var(--text-primary)' }}>
                          {name}
                        </span>
                        <span className="ml-2 font-mono text-[10px]" style={{ color: 'var(--text-muted)' }}>
                          {cfg.command} {cfg.args.join(' ')}
                        </span>
                      </div>
                      <div className="flex items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => void handleInspectMcp(name)}
                          className="rounded-md border hairline px-2 py-0.5 text-[11px] hover:bg-white/10"
                          style={{ color: 'var(--accent)' }}
                        >
                          {dict.inspectTools}
                        </button>
                        <button
                          type="button"
                          onClick={async () => {
                            await api.deleteMcp(name);
                            await onRefreshAll();
                          }}
                          className="rounded-md p-1 text-rose-400 hover:bg-rose-500/10"
                          aria-label={dict.delete}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                    {probe && (
                      <div
                        className="mt-1.5 text-[11px]"
                        style={{ color: probe.ok ? 'var(--accent)' : 'var(--rose)' }}
                      >
                        {probe.detail}
                        {probe.tools.length > 0 && ` — ${probe.tools.slice(0, 6).join(', ')}`}
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>
        </section>

        <section className="nova-surface rounded-2xl p-4 sm:p-5">
          <div className="flex items-center gap-2 text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
            <Wrench className="h-4 w-4" style={{ color: 'var(--accent)' }} />
            <span>
              {dict.settingsSkillsTitle} ({skills.length})
            </span>
          </div>
          <div className="mt-3 max-h-64 space-y-2 overflow-y-auto scrollbar-thin text-xs">
            {skills.length === 0 ? (
              <div className="rounded-xl border border-dashed hairline p-4 text-center" style={{ color: 'var(--text-muted)' }}>
                {dict.skillsEmptyState}
              </div>
            ) : (
              skills.map((sk) => (
                <div key={sk.name} className="nova-elevated rounded-xl px-3 py-2.5">
                  <div className="font-mono font-semibold" style={{ color: 'var(--accent)' }}>
                    {sk.name}
                  </div>
                  <div className="mt-0.5 text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                    {sk.description}
                  </div>
                </div>
              ))
            )}
          </div>
        </section>
      </div>

      {/* 3. Scheduled Routines (Enable / Pause + Run Now) */}
      <section className="nova-surface rounded-2xl p-4 sm:p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
            <Clock className="h-4 w-4" style={{ color: 'var(--amber)' }} />
            <span>{dict.settingsSchedulerTitle}</span>
          </div>
          {jobNotice && (
            <span className="text-xs" style={{ color: 'var(--accent)' }}>
              {jobNotice}
            </span>
          )}
        </div>
        <div className="mt-3 overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead className="border-b hairline text-[11px]" style={{ color: 'var(--text-muted)' }}>
              <tr>
                <th className="py-2 pr-4">{dict.colRoutine}</th>
                <th className="py-2 pr-4">{dict.colSchedule}</th>
                <th className="py-2 pr-4">{dict.colLane}</th>
                <th className="py-2 pr-4">{dict.colStatus}</th>
                <th className="py-2 text-right">{dict.colActions}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/5">
              {jobs.map((rawJob) => {
                const j = localizeJob(rawJob, locale);
                const statusBadge = !j.enabled
                  ? dict.paused
                  : j.last_status === 'ok_manual'
                    ? dict.statusOkManual
                    : j.last_status === 'ok'
                      ? dict.statusOk
                      : j.last_status || dict.enabled;
                return (
                <tr key={j.id}>
                  <td className="py-2.5 pr-4 font-medium" style={{ color: 'var(--text-primary)' }}>
                    {j.name}
                  </td>
                  <td className="py-2.5 pr-4 font-mono text-[11px]" style={{ color: 'var(--text-muted)' }}>
                    {j.cron_expr}
                  </td>
                  <td className="py-2.5 pr-4 font-mono text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                    {j.lane}
                  </td>
                  <td className="py-2.5 pr-4">
                    <span
                      className="rounded-full px-2 py-0.5 text-[10px] font-medium"
                      style={{
                        backgroundColor: j.enabled ? 'var(--accent-soft)' : 'var(--bg-hover)',
                        color: j.enabled ? 'var(--accent)' : 'var(--text-muted)',
                      }}
                    >
                      {statusBadge}
                    </span>
                  </td>
                  <td className="py-2.5 text-right">
                    <div className="inline-flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void handleRunJob(j)}
                        className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-md border hairline px-2 py-1 text-[11px] hover:bg-white/10"
                        style={{ color: 'var(--accent)' }}
                      >
                        <Play className="h-3 w-3" /> {dict.runNow}
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleToggleJob(j)}
                        className="shrink-0 whitespace-nowrap rounded-md border hairline px-2 py-1 text-[11px] hover:bg-white/10"
                        style={{ color: 'var(--text-secondary)' }}
                      >
                        {j.enabled ? dict.pauseAction : dict.enableAction}
                      </button>
                    </div>
                  </td>
                </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </section>

      {/* 4. Security Sandbox & OTel Traces */}
      <div className="grid gap-4 md:grid-cols-2">
        <section className="nova-surface rounded-2xl p-4 text-xs">
          <div className="flex items-center gap-2 font-semibold" style={{ color: 'var(--text-primary)' }}>
            <Shield className="h-4 w-4" style={{ color: 'var(--accent)' }} />
            <span>{dict.settingsSandboxTitle}</span>
          </div>
          <div className="mt-3 space-y-1.5" style={{ color: 'var(--text-secondary)' }}>
            <div>
              {dict.sandboxDriver}:{' '}
              <span className="font-mono font-semibold" style={{ color: 'var(--accent)' }}>
                {health?.sandbox.active_driver}
              </span>{' '}
              ({health?.sandbox.os} · {health?.sandbox.kernel_enforced ? dict.sandboxKernelEnforced : dict.sandboxPolicyGuard})
            </div>
            <div>
              {locale === 'zh' && health?.sandbox.detail
                ? health.sandbox.kernel_enforced
                  ? 'Linux Landlock LSM 与 PR_SET_NO_NEW_PRIVS 内核子进程沙箱已生效'
                  : '应用层规范路径守卫与 taintgate 污点门控已生效（Linux 5.13+/6.8 主机自动启用内核 Landlock）'
                : health?.sandbox.detail}
            </div>
            <div>
              {dict.sandboxArchiveLabel}: {delivery?.articles_count ?? 0} · {dict.sandboxQueuedDigests}:{' '}
              {delivery?.pending_weixin_digests.length ?? 0}
            </div>
          </div>
        </section>

        <section className="nova-surface rounded-2xl p-4 text-xs">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 font-semibold" style={{ color: 'var(--text-primary)' }}>
              <Sparkles className="h-4 w-4" style={{ color: 'var(--accent)' }} />
              <span>{dict.settingsTracesTitle}</span>
            </div>
            <button
              type="button"
              onClick={() => void onRefreshAll()}
              className="rounded-md p-1 hover:bg-white/10"
              style={{ color: 'var(--text-muted)' }}
              aria-label={dict.refresh}
              title={dict.refresh}
            >
              <RefreshCw className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="mt-3 max-h-40 overflow-y-auto scrollbar-thin">
            {traces.length === 0 ? (
              <div style={{ color: 'var(--text-muted)' }}>{dict.tracesEmpty}</div>
            ) : (
              <table className="w-full text-left font-mono text-[11px]">
                <tbody>
                  {traces.slice(0, 8).map((t) => (
                    <tr key={t.trace_id} className="border-b hairline last:border-b-0">
                      <td className="py-1.5 pr-2" style={{ color: 'var(--text-primary)' }}>
                        {t.model_name}
                      </td>
                      <td className="py-1.5 pr-2" style={{ color: 'var(--accent)' }}>
                        {t.status}
                      </td>
                      <td className="py-1.5 pr-2" style={{ color: 'var(--text-muted)' }}>
                        {t.prompt_tokens} {dict.tracesTokensIn}
                      </td>
                      <td className="py-1.5 text-right" style={{ color: 'var(--accent)' }}>
                        {t.cache_hit_pct}% {dict.tracesCacheLabel}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </section>
      </div>
    </div>
  );
};
