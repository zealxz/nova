import React, { useEffect, useId, useState } from 'react';
import mermaid from 'mermaid';
import { Check, Copy, Maximize2 } from 'lucide-react';
import type { Dict } from '../i18n';

interface MermaidDiagramProps {
  code: string;
  theme: 'dark' | 'light';
  dict?: Dict;
  onOpenArtifact?: (code: string) => void;
}

export const MermaidDiagram: React.FC<MermaidDiagramProps> = ({
  code,
  theme,
  dict,
  onOpenArtifact,
}) => {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, '');
  const [svg, setSvg] = useState<string>('');
  const [error, setError] = useState<string>('');
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let active = true;
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: 'strict',
      theme: theme === 'dark' ? 'dark' : 'default',
      themeVariables:
        theme === 'dark'
          ? {
              darkMode: true,
              background: '#0b0e15',
              primaryColor: '#132a2e',
              primaryTextColor: '#f4f4f6',
              primaryBorderColor: '#2dd4bf',
              lineColor: '#5eead4',
              secondaryColor: '#171d2b',
              tertiaryColor: '#1e293b',
            }
          : {
              darkMode: false,
              background: '#ffffff',
              primaryColor: '#e6f7f5',
              primaryTextColor: '#151821',
              primaryBorderColor: '#0d9488',
              lineColor: '#0f766e',
              secondaryColor: '#f5f3ee',
              tertiaryColor: '#eef2f6',
            },
    });

    (async () => {
      try {
        const renderId = `mmd_${uid}_${Date.now()}`;
        const out = await mermaid.render(renderId, code.trim());
        if (active) {
          setSvg(out.svg);
          setError('');
        }
      } catch (err) {
        if (active) {
          setSvg('');
          setError(err instanceof Error ? err.message : dict?.diagramRenderFailed ?? 'Diagram render failed');
        }
      }
    })();

    return () => {
      active = false;
    };
  }, [code, theme, uid]);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // ignore clipboard errors
    }
  };

  return (
    <div
      className="my-3 overflow-hidden rounded-xl border hairline"
      style={{ backgroundColor: 'var(--code-bg)' }}
    >
      <div className="flex items-center justify-between border-b hairline px-3 py-1.5 text-[11px]">
        <span className="font-mono font-medium uppercase" style={{ color: 'var(--accent)' }}>
          {dict?.mermaidTitle ?? 'Mermaid Diagram'}
        </span>
        <div className="flex items-center gap-1.5">
          {onOpenArtifact && (
            <button
              type="button"
              aria-label={dict?.expandToCanvas ?? 'Open in Canvas'}
              title={dict?.expandToCanvas ?? 'Open in Canvas'}
              onClick={() => onOpenArtifact(code)}
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 transition hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              <Maximize2 className="h-3 w-3" />
            </button>
          )}
          <button
            type="button"
            aria-label={dict?.copy ?? 'Copy'}
            title={dict?.copy ?? 'Copy'}
            onClick={handleCopy}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 transition hover:bg-white/10"
            style={{ color: 'var(--text-secondary)' }}
          >
            {copied ? <Check className="h-3 w-3" style={{ color: 'var(--accent)' }} /> : <Copy className="h-3 w-3" />}
          </button>
        </div>
      </div>

      {svg ? (
        <div
          className="mermaid-svg-wrap overflow-x-auto p-4"
          dangerouslySetInnerHTML={{ __html: svg }}
        />
      ) : (
        <div className="p-3">
          {error && (
            <div className="mb-2 text-[11px]" style={{ color: 'var(--amber)' }}>
              {error}
            </div>
          )}
          <pre
            className="overflow-x-auto font-mono text-xs leading-6"
            style={{ color: 'var(--text-secondary)' }}
          >
            {code}
          </pre>
        </div>
      )}
    </div>
  );
};
