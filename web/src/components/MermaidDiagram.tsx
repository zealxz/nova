import React, { useEffect, useId, useState } from 'react';
import mermaid from 'mermaid';
import { Check, Copy, Maximize2, X } from 'lucide-react';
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
  const [lightboxOpen, setLightboxOpen] = useState(false);

  useEffect(() => {
    let active = true;
    // Use `theme: 'base'` so Mermaid honors our Obsidian Dark & Warm Paper Light design tokens
    // rather than falling back to Mermaid's stock lavender flowchart palette.
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: 'strict',
      theme: 'base',
      flowchart: {
        curve: 'basis',
        nodeSpacing: 34,
        rankSpacing: 46,
        padding: 14,
        useMaxWidth: true,
        htmlLabels: true,
      },
      themeVariables:
        theme === 'dark'
          ? {
              darkMode: true,
              fontFamily:
                '-apple-system, BlinkMacSystemFont, "Inter", "PingFang SC", "Noto Sans SC", sans-serif',
              fontSize: '13px',
              background: '#0a0d14',
              mainBkg: '#111826',
              primaryColor: '#111f29',
              primaryTextColor: '#f3f5f8',
              primaryBorderColor: '#2dd4bf',
              secondaryColor: '#151c2c',
              secondaryTextColor: '#e2e8f0',
              secondaryBorderColor: '#334155',
              tertiaryColor: '#1b2232',
              tertiaryTextColor: '#f3f5f8',
              tertiaryBorderColor: '#f59e0b',
              lineColor: '#5eead4',
              textColor: '#e2e8f0',
              edgeLabelBackground: '#0c111b',
              clusterBkg: '#0d1320',
              clusterBorder: '#1f2d42',
            }
          : {
              darkMode: false,
              fontFamily:
                '-apple-system, BlinkMacSystemFont, "Inter", "PingFang SC", "Noto Sans SC", sans-serif',
              fontSize: '13px',
              background: '#f7f3eb',
              mainBkg: '#fffdf9',
              primaryColor: '#edf7f5',
              primaryTextColor: '#18191f',
              primaryBorderColor: '#0f766e',
              secondaryColor: '#f6f1e7',
              secondaryTextColor: '#18191f',
              secondaryBorderColor: '#cbd5e1',
              tertiaryColor: '#fdf6ea',
              tertiaryTextColor: '#18191f',
              tertiaryBorderColor: '#b45309',
              lineColor: '#0f766e',
              textColor: '#18191f',
              edgeLabelBackground: '#f8f5ef',
              clusterBkg: '#f4efe6',
              clusterBorder: '#d6cfc2',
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
  }, [code, theme, uid, dict?.diagramRenderFailed]);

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
    <>
      <div
        className="my-5 overflow-hidden rounded-2xl border hairline"
        style={{ backgroundColor: 'var(--code-bg)', boxShadow: 'var(--shadow-card)' }}
      >
        <div className="flex items-center justify-between border-b hairline px-3.5 py-2 text-[11px]">
          <span
            className="font-mono font-semibold tracking-wider uppercase"
            style={{ color: 'var(--accent)' }}
          >
            {dict?.mermaidTitle ?? 'Mermaid Diagram'}
          </span>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              aria-label={dict?.expandToCanvas ?? 'Expand diagram'}
              title={dict?.expandToCanvas ?? 'Expand diagram'}
              onClick={() => {
                if (onOpenArtifact) onOpenArtifact(code);
                else setLightboxOpen(true);
              }}
              className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 transition hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              <Maximize2 className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              aria-label={dict?.copy ?? 'Copy'}
              title={dict?.copy ?? 'Copy'}
              onClick={handleCopy}
              className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 transition hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              {copied ? (
                <Check className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
              ) : (
                <Copy className="h-3.5 w-3.5" />
              )}
            </button>
          </div>
        </div>

        {svg ? (
          <div
            className="mermaid-svg-wrap cursor-zoom-in overflow-x-auto px-5 py-6"
            onClick={() => setLightboxOpen(true)}
            dangerouslySetInnerHTML={{ __html: svg }}
          />
        ) : (
          <div className="p-4">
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

      {lightboxOpen && svg && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-6 backdrop-blur-sm"
          onClick={() => setLightboxOpen(false)}
        >
          <div
            className="nova-glass-island relative max-h-[90vh] w-full max-w-5xl overflow-auto rounded-2xl p-6"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="mb-4 flex items-center justify-between border-b hairline pb-3">
              <span
                className="font-mono text-xs font-semibold tracking-wider uppercase"
                style={{ color: 'var(--accent)' }}
              >
                {dict?.mermaidTitle ?? 'Mermaid Diagram'}
              </span>
              <button
                type="button"
                aria-label={dict?.close ?? 'Close'}
                onClick={() => setLightboxOpen(false)}
                className="rounded-lg p-1.5 transition hover:bg-white/10"
                style={{ color: 'var(--text-secondary)' }}
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div
              className="mermaid-svg-wrap py-4"
              dangerouslySetInnerHTML={{ __html: svg }}
            />
          </div>
        </div>
      )}
    </>
  );
};
