import React, { useMemo, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  Activity,
  BookOpen,
  Brain,
  CheckCircle2,
  Cpu,
  Globe,
  MessageSquare,
  Moon,
  Plus,
  Search,
  Sparkles,
  Sun,
  X,
  XCircle,
} from 'lucide-react';
import { api } from '../api';
import type { Dict, Locale } from '../i18n';
import type { ModelProfileStatus, ProviderKind, ProviderTemplate, ProviderTestResult } from '../types';

export interface CommandItem {
  id: string;
  label: string;
  group: string;
  icon: React.ReactNode;
  action: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  models: ModelProfileStatus[];
  theme: 'dark' | 'light';
  locale: Locale;
  showXRay: boolean;
  dict: Dict;
  onJumpTab: (tab: 'workspace' | 'brain' | 'reader' | 'system') => void;
  onSelectModel: (id: string) => void;
  onToggleTheme: () => void;
  onToggleLocale: () => void;
  onToggleXRay: () => void;
  onNewThread: () => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  onClose,
  models,
  theme,
  locale,
  showXRay,
  dict,
  onJumpTab,
  onSelectModel,
  onToggleTheme,
  onToggleLocale,
  onToggleXRay,
  onNewThread,
}) => {
  const [query, setQuery] = useState('');

  const items = useMemo<CommandItem[]>(() => {
    const base: CommandItem[] = [
      {
        id: 'nav-chat',
        label: dict.navWorkspace,
        group: dict.cmdGroupNavigate,
        icon: <MessageSquare className="h-3.5 w-3.5" />,
        action: () => onJumpTab('workspace'),
      },
      {
        id: 'nav-brain',
        label: dict.navBrain,
        group: dict.cmdGroupNavigate,
        icon: <Brain className="h-3.5 w-3.5" />,
        action: () => onJumpTab('brain'),
      },
      {
        id: 'nav-reader',
        label: dict.navReader,
        group: dict.cmdGroupNavigate,
        icon: <BookOpen className="h-3.5 w-3.5" />,
        action: () => onJumpTab('reader'),
      },
      {
        id: 'nav-settings',
        label: dict.navSettings,
        group: dict.cmdGroupNavigate,
        icon: <Activity className="h-3.5 w-3.5" />,
        action: () => onJumpTab('system'),
      },
      {
        id: 'act-branch',
        label: dict.newBranch,
        group: dict.cmdGroupActions,
        icon: <Plus className="h-3.5 w-3.5" />,
        action: onNewThread,
      },
      {
        id: 'act-theme',
        label: theme === 'dark' ? dict.cmdSwitchToLight : dict.cmdSwitchToDark,
        group: dict.cmdGroupPrefs,
        icon: theme === 'dark' ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />,
        action: onToggleTheme,
      },
      {
        id: 'act-locale',
        label: locale === 'zh' ? 'Switch UI to English' : '切换界面为简体中文',
        group: dict.cmdGroupPrefs,
        icon: <Globe className="h-3.5 w-3.5" />,
        action: onToggleLocale,
      },
      {
        id: 'act-xray',
        label: `${dict.devXrayMode}: ${showXRay ? dict.cmdOnToOff : dict.cmdOffToOn}`,
        group: dict.cmdGroupPrefs,
        icon: <Sparkles className="h-3.5 w-3.5" />,
        action: onToggleXRay,
      },
    ];
    for (const m of models) {
      base.push({
        id: `model-${m.id}`,
        label: `${dict.cmdSwitchModelPrefix} ${m.label}`,
        group: dict.cmdGroupModels,
        icon: <Cpu className="h-3.5 w-3.5" />,
        action: () => onSelectModel(m.id),
      });
    }
    return base;
  }, [dict, locale, models, onJumpTab, onNewThread, onSelectModel, onToggleLocale, onToggleTheme, onToggleXRay, showXRay, theme]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (i) => i.label.toLowerCase().includes(q) || i.group.toLowerCase().includes(q)
    );
  }, [items, query]);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onClick={onClose}
          className="fixed inset-0 z-50 flex items-start justify-center bg-black/60 p-4 pt-20 backdrop-blur-xs"
        >
          <motion.div
            initial={{ opacity: 0, scale: 0.96, y: -10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: -10 }}
            transition={{ type: 'spring', stiffness: 420, damping: 34 }}
            onClick={(e) => e.stopPropagation()}
            className="nova-surface w-full max-w-lg overflow-hidden rounded-2xl shadow-2xl"
          >
            <div className="flex items-center gap-2.5 border-b hairline px-4 py-3">
              <Search className="h-4 w-4" style={{ color: 'var(--accent)' }} />
              <input
                autoFocus
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Escape') onClose();
                  if (e.key === 'Enter' && filtered[0]) {
                    filtered[0].action();
                    onClose();
                  }
                }}
                placeholder={dict.cmdPlaceholder}
                className="flex-1 bg-transparent text-sm outline-none"
                style={{ color: 'var(--text-primary)' }}
              />
              <button
                type="button"
                onClick={onClose}
                className="rounded-md p-1 hover:bg-white/10"
                style={{ color: 'var(--text-muted)' }}
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="scrollbar-thin max-h-80 overflow-y-auto p-2">
              {filtered.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => {
                    item.action();
                    onClose();
                  }}
                  className="flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-xs transition hover:bg-white/10"
                  style={{ color: 'var(--text-primary)' }}
                >
                  <span className="flex items-center gap-2.5">
                    <span style={{ color: 'var(--accent)' }}>{item.icon}</span>
                    <span>{item.label}</span>
                  </span>
                  <span className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                    {item.group}
                  </span>
                </button>
              ))}
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

interface OnboardingModalProps {
  open: boolean;
  templates: ProviderTemplate[];
  dict: Dict;
  onClose: () => void;
  onComplete: (profileId: string) => Promise<void>;
}

export const OnboardingModal: React.FC<OnboardingModalProps> = ({
  open,
  templates,
  dict,
  onClose,
  onComplete,
}) => {
  const [preset, setPreset] = useState('openai');
  const [kind, setKind] = useState<ProviderKind>('openai_responses');
  const [baseUrl, setBaseUrl] = useState('https://api.openai.com/v1');
  const [model, setModel] = useState('gpt-6.3-astra');
  const [keyEnv, setKeyEnv] = useState('NOVA_OPENAI_API_KEY');
  const [apiKey, setApiKey] = useState('');
  const [allowOff, setAllowOff] = useState(true);
  const [testRes, setTestRes] = useState<ProviderTestResult | null>(null);
  const [busy, setBusy] = useState(false);

  const pickTpl = (tpl: ProviderTemplate) => {
    setPreset(tpl.id);
    setKind(tpl.kind);
    setBaseUrl(tpl.default_base_url);
    setModel(tpl.suggested_models[0] ?? '');
    setKeyEnv(tpl.default_api_key_env);
    setAllowOff(tpl.allow_disable_thinking);
    setTestRes(null);
  };

  const handleTest = async () => {
    setBusy(true);
    try {
      const res = await api.testModel({
        kind,
        base_url: baseUrl,
        model,
        api_key: apiKey || undefined,
        api_key_env: keyEnv,
      });
      setTestRes(res);
    } catch (err) {
      setTestRes({
        ok: false,
        latency_ms: 0,
        status_code: 0,
        detail: err instanceof Error ? err.message : 'Test failed',
      });
    } finally {
      setBusy(false);
    }
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      await api.upsertModel({
        id: 'primary',
        label: `${model} (Primary)`,
        provider_preset: preset,
        kind,
        base_url: baseUrl.trim(),
        api_key_env: keyEnv.trim(),
        api_key: apiKey.trim() || undefined,
        model: model.trim(),
        allow_disable_thinking: allowOff,
        preserve_reasoning_content: preset === 'zai' && !allowOff,
        supports_vision: true,
      });
      await onComplete('primary');
    } finally {
      setBusy(false);
    }
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-xs"
        >
          <motion.form
            initial={{ opacity: 0, scale: 0.95, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.95, y: 10 }}
            onSubmit={handleSave}
            className="nova-surface w-full max-w-lg space-y-4 rounded-2xl p-6 shadow-2xl"
          >
            <div className="flex items-start justify-between gap-2">
              <div>
                <h2 className="text-base font-semibold" style={{ color: 'var(--text-primary)' }}>
                  {dict.onboardingTitle}
                </h2>
                <p className="mt-1 text-xs leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                  {dict.onboardingSub}
                </p>
              </div>
              <button
                type="button"
                onClick={onClose}
                className="rounded-lg p-1 hover:bg-white/10"
                style={{ color: 'var(--text-muted)' }}
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {templates.map((tpl) => (
                <button
                  key={tpl.id}
                  type="button"
                  onClick={() => pickTpl(tpl)}
                  className="rounded-lg border px-2.5 py-1 text-xs font-medium transition"
                  style={{
                    borderColor: preset === tpl.id ? 'var(--accent)' : 'var(--border-hairline)',
                    backgroundColor: preset === tpl.id ? 'var(--accent-soft)' : 'transparent',
                    color: preset === tpl.id ? 'var(--accent)' : 'var(--text-secondary)',
                  }}
                >
                  {tpl.name}
                </button>
              ))}
            </div>

            <div className="space-y-2.5 text-xs">
              <input
                value={model}
                onChange={(e) => setModel(e.target.value)}
                placeholder={dict.onboardModelPlaceholder}
                required
                className="w-full rounded-xl border hairline px-3 py-2 font-mono text-xs outline-none focus:border-teal-400"
                style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
              />
              <input
                value={baseUrl}
                onChange={(e) => setBaseUrl(e.target.value)}
                placeholder={dict.onboardBaseUrlPlaceholder}
                required
                className="w-full rounded-xl border hairline px-3 py-2 font-mono text-xs outline-none focus:border-teal-400"
                style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
              />
              {preset !== 'ollama' && (
                <input
                  type="password"
                  value={apiKey}
                  onChange={(e) => setApiKey(e.target.value)}
                  placeholder={dict.onboardApiKeyPlaceholder}
                  className="w-full rounded-xl border hairline px-3 py-2 font-mono text-xs outline-none focus:border-teal-400"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              )}
            </div>

            {testRes && (
              <div
                className="flex items-center gap-2 rounded-xl border px-3 py-2 text-xs"
                style={{
                  borderColor: testRes.ok ? 'var(--accent)' : 'var(--rose)',
                  color: testRes.ok ? 'var(--accent)' : 'var(--rose)',
                }}
              >
                {testRes.ok ? (
                  <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
                ) : (
                  <XCircle className="h-3.5 w-3.5 shrink-0" />
                )}
                <span>{testRes.detail}</span>
              </div>
            )}

            <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
              <button
                type="button"
                onClick={onClose}
                className="rounded-xl border hairline px-3.5 py-2 text-xs hover:bg-white/10"
                style={{ color: 'var(--text-secondary)' }}
              >
                {dict.onboardingSkip}
              </button>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => void handleTest()}
                  disabled={busy}
                  className="rounded-xl border hairline px-3.5 py-2 text-xs font-medium hover:bg-white/10"
                  style={{ color: 'var(--text-primary)' }}
                >
                  {busy ? dict.testing : dict.testConnection}
                </button>
                <button
                  type="submit"
                  disabled={busy}
                  className="rounded-xl px-4 py-2 text-xs font-semibold transition hover:opacity-90"
                  style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                >
                  {dict.onboardingSave}
                </button>
              </div>
            </div>
          </motion.form>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
