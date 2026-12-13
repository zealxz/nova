import React, { useMemo, useState } from 'react';
import hljs from 'highlight.js/lib/common';
import { Check, Copy } from 'lucide-react';
import type { Dict } from '../i18n';
import { MermaidDiagram } from './MermaidDiagram';

interface MarkdownArticleProps {
  markdown: string;
  theme?: 'dark' | 'light';
  dict?: Dict;
  editorial?: boolean;
  onOpenMermaid?: (code: string) => void;
}

const CodeFenceBlock: React.FC<{ lang: string; code: string; dict?: Dict }> = ({ lang, code, dict }) => {
  const [copied, setCopied] = useState(false);

  const highlighted = useMemo(() => {
    try {
      if (lang && hljs.getLanguage(lang)) {
        return hljs.highlight(code, { language: lang }).value;
      }
      return hljs.highlightAuto(code).value;
    } catch {
      return code
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;');
    }
  }, [code, lang]);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // ignore clipboard restriction
    }
  };

  return (
    <div
      className="my-3 overflow-hidden rounded-xl border hairline"
      style={{ backgroundColor: 'var(--code-bg)' }}
    >
      <div className="flex items-center justify-between border-b hairline px-3 py-1.5 text-[11px]">
        <span className="font-mono uppercase" style={{ color: 'var(--text-muted)' }}>
          {lang || 'code'}
        </span>
        <button
          type="button"
          onClick={handleCopy}
          className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] transition hover:bg-white/10"
          style={{ color: 'var(--text-secondary)' }}
        >
          {copied ? (
            <>
              <Check className="h-3 w-3" style={{ color: 'var(--accent)' }} />
              <span>{dict?.copied ?? 'Copied'}</span>
            </>
          ) : (
            <>
              <Copy className="h-3 w-3" />
              <span>{dict?.copy ?? 'Copy'}</span>
            </>
          )}
        </button>
      </div>
      <pre className="overflow-x-auto p-3.5 font-mono text-xs leading-6">
        <code className="hljs" dangerouslySetInnerHTML={{ __html: highlighted }} />
      </pre>
    </div>
  );
};

function renderInline(text: string): React.ReactNode[] {
  const parts: React.ReactNode[] = [];
  const regex = /(\*\*[^*]+\*\*|~~[^~]+~~|`[^`]+`|\[[^\]]+\]\(https?:\/\/[^)]+\))/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let key = 0;

  while ((match = regex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      parts.push(text.slice(lastIndex, match.index));
    }
    const token = match[0];
    if (token.startsWith('**') && token.endsWith('**')) {
      parts.push(
        <strong key={`b-${key++}`} className="font-semibold" style={{ color: 'var(--text-primary)' }}>
          {token.slice(2, -2)}
        </strong>
      );
    } else if (token.startsWith('~~') && token.endsWith('~~')) {
      parts.push(
        <del key={`d-${key++}`} className="line-through opacity-75">
          {token.slice(2, -2)}
        </del>
      );
    } else if (token.startsWith('`') && token.endsWith('`')) {
      parts.push(
        <code
          key={`c-${key++}`}
          className="rounded px-1.5 py-0.5 font-mono text-[12px]"
          style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
        >
          {token.slice(1, -1)}
        </code>
      );
    } else if (token.startsWith('[')) {
      const m = token.match(/^\[([^\]]+)\]\((https?:\/\/[^)]+)\)$/);
      if (m) {
        parts.push(
          <a
            key={`a-${key++}`}
            href={m[2]}
            target="_blank"
            rel="noopener noreferrer"
            className="underline decoration-dotted underline-offset-4 hover:opacity-80"
            style={{ color: 'var(--accent)' }}
          >
            {m[1]}
          </a>
        );
      } else {
        parts.push(token);
      }
    }
    lastIndex = match.index + token.length;
  }

  if (lastIndex < text.length) {
    parts.push(text.slice(lastIndex));
  }
  return parts;
}

export const MarkdownArticle: React.FC<MarkdownArticleProps> = ({
  markdown,
  theme = 'dark',
  dict,
  editorial = false,
  onOpenMermaid,
}) => {
  const lines = markdown.replace(/\r\n/g, '\n').split('\n');
  const blocks: React.ReactNode[] = [];
  let i = 0;
  let blockKey = 0;

  while (i < lines.length) {
    const trimmed = lines[i].trim();
    if (!trimmed) {
      i += 1;
      continue;
    }

    if (trimmed.startsWith('```')) {
      const lang = trimmed.slice(3).trim().toLowerCase();
      const codeLines: string[] = [];
      i += 1;
      while (i < lines.length && !lines[i].trim().startsWith('```')) {
        codeLines.push(lines[i]);
        i += 1;
      }
      if (i < lines.length) i += 1;
      const body = codeLines.join('\n');
      if (lang === 'mermaid') {
        blocks.push(
          <MermaidDiagram
            key={`mmd-${blockKey++}`}
            code={body}
            theme={theme}
            dict={dict}
            onOpenArtifact={onOpenMermaid}
          />
        );
      } else {
        blocks.push(<CodeFenceBlock key={`code-${blockKey++}`} lang={lang} code={body} dict={dict} />);
      }
      continue;
    }

    if (trimmed.startsWith('### ')) {
      blocks.push(
        <h3
          key={`h3-${blockKey++}`}
          className="mt-5 mb-2 text-base font-semibold"
          style={{ color: 'var(--text-primary)' }}
        >
          {renderInline(trimmed.slice(4))}
        </h3>
      );
      i += 1;
      continue;
    }
    if (trimmed.startsWith('## ')) {
      blocks.push(
        <h2
          key={`h2-${blockKey++}`}
          className={`mt-7 mb-3 font-semibold ${editorial ? 'font-editorial text-xl tracking-tight' : 'text-lg'}`}
          style={{ color: 'var(--text-primary)' }}
        >
          {renderInline(trimmed.slice(3))}
        </h2>
      );
      i += 1;
      continue;
    }
    if (trimmed.startsWith('# ')) {
      blocks.push(
        <h2
          key={`h1-${blockKey++}`}
          className={`mt-6 mb-3.5 font-semibold ${editorial ? 'font-editorial text-2xl tracking-tight' : 'text-xl'}`}
          style={{ color: 'var(--text-primary)' }}
        >
          {renderInline(trimmed.slice(2))}
        </h2>
      );
      i += 1;
      continue;
    }

    if (trimmed.startsWith('>')) {
      const quoteLines: string[] = [];
      while (i < lines.length && lines[i].trim().startsWith('>')) {
        quoteLines.push(lines[i].trim().replace(/^>\s?/, ''));
        i += 1;
      }
      blocks.push(
        <blockquote
          key={`q-${blockKey++}`}
          className={`my-5 rounded-r-xl border-l-2 px-5 py-3.5 leading-8 ${editorial ? 'font-editorial text-base italic' : 'text-sm'}`}
          style={{
            borderColor: 'var(--accent)',
            backgroundColor: 'var(--accent-soft)',
            color: 'var(--text-primary)',
          }}
        >
          {renderInline(quoteLines.join(' '))}
        </blockquote>
      );
      continue;
    }

    if (/^[-*]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*]\s+/, ''));
        i += 1;
      }
      blocks.push(
        <ul
          key={`ul-${blockKey++}`}
          className="my-2.5 list-disc space-y-1.5 pl-5 text-sm leading-7"
          style={{ color: 'var(--text-secondary)' }}
        >
          {items.map((item, idx) => (
            <li key={idx}>{renderInline(item)}</li>
          ))}
        </ul>
      );
      continue;
    }

    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ''));
        i += 1;
      }
      blocks.push(
        <ol
          key={`ol-${blockKey++}`}
          className="my-2.5 list-decimal space-y-1.5 pl-5 text-sm leading-7"
          style={{ color: 'var(--text-secondary)' }}
        >
          {items.map((item, idx) => (
            <li key={idx}>{renderInline(item)}</li>
          ))}
        </ol>
      );
      continue;
    }

    const paraLines: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() !== '' &&
      !lines[i].trim().startsWith('#') &&
      !lines[i].trim().startsWith('>') &&
      !lines[i].trim().startsWith('```') &&
      !/^[-*]\s+/.test(lines[i].trim()) &&
      !/^\d+\.\s+/.test(lines[i].trim())
    ) {
      paraLines.push(lines[i].trim());
      i += 1;
    }
    blocks.push(
      <p
        key={`p-${blockKey++}`}
        className={`my-3 ${editorial ? 'text-[15.5px] leading-8' : 'text-sm leading-7'}`}
        style={{ color: 'var(--text-primary)' }}
      >
        {renderInline(paraLines.join(' '))}
      </p>
    );
  }

  return <div className="space-y-0.5">{blocks}</div>;
};
