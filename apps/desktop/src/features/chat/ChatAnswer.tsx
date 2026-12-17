import { marked, type MarkedToken, type Token } from 'marked';
import { Fragment, useMemo, useState, type ReactNode } from 'react';
import { Confirm } from '@/components/ui/Confirm';
import { useActions } from '@/features/mail/useActions';
import { attempt } from '@/lib/api/attempt';
import { call } from '@/lib/tauri/bridge';
import { nameOf } from '@/lib/utilities/format';
import { useChat } from './chatStore';

/** Render the built-in Markdown tokens as React elements. Never insert model-authored HTML. */
export function ChatAnswer({ text }: { text: string }) {
  const messages = useChat((state) => state.messages);
  const actions = useActions();
  const [url, setUrl] = useState<string | null>(null);
  const tokens = useMemo(() => {
    try {
      return marked.lexer(text, { gfm: true, breaks: true });
    } catch {
      return null;
    }
  }, [text]);

  function references(value: string) {
    return value.split(/\[(m\d+)\]/g).map((part, i) => {
      if (i % 2 === 0) return part;
      const message = messages[part];
      if (!message) return '[' + part + ']';
      return (
        <button
          type="button"
          key={i}
          title={nameOf(message.from)}
          onClick={() => void actions.showId(message.id)}
        >
          {message.subject || 'No subject'}
        </button>
      );
    });
  }
  function render(items: Token[], depth = 0): ReactNode {
    if (depth > 32) return items.map((t) => t.raw).join('');
    const children = (parts: Token[]) => render(parts, depth + 1);
    // No extensions are registered, so only built-in tokens are possible.
    function element(t: MarkedToken): ReactNode {
      switch (t.type) {
        case 'space':
        case 'def':
          return null;
        case 'heading':
          return t.depth === 1 ? <h3>{children(t.tokens)}</h3> : <h4>{children(t.tokens)}</h4>;
        case 'paragraph':
          return <p>{children(t.tokens)}</p>;
        case 'strong':
          return <strong>{children(t.tokens)}</strong>;
        case 'em':
          return <em>{children(t.tokens)}</em>;
        case 'del':
          return <del>{children(t.tokens)}</del>;
        case 'br':
          return <br />;
        case 'hr':
          return <hr />;
        case 'blockquote':
          return <blockquote>{children(t.tokens)}</blockquote>;
        case 'list':
          return t.ordered ? (
            <ol start={t.start || 1}>{children(t.items)}</ol>
          ) : (
            <ul>{children(t.items)}</ul>
          );
        case 'list_item':
          return <li>{children(t.tokens)}</li>;
        case 'checkbox':
          return t.checked ? '☑ ' : '☐ ';
        case 'codespan':
          return <code>{t.text}</code>;
        case 'code':
          return (
            <pre>
              <code>{t.text}</code>
            </pre>
          );
        case 'table':
          return (
            <div className="overflow-x-auto">
              <table>
                <thead>
                  <tr>
                    {t.header.map((cell, i) => (
                      <th key={i}>{children(cell.tokens)}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {t.rows.map((row, j) => (
                    <tr key={j}>
                      {row.map((cell, i) => (
                        <td key={i}>{children(cell.tokens)}</td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          );
        case 'link': {
          if (!/^https?:\/\//i.test(t.href) || !URL.canParse(t.href)) return t.text;
          const destination = new URL(t.href);
          if (destination.username || destination.password) return t.text;
          return (
            <button type="button" title={destination.href} onClick={() => setUrl(destination.href)}>
              {t.text}
            </button>
          );
        }
        case 'image':
        case 'escape':
          return t.text;
        case 'html':
          return t.raw;
        case 'text':
          return t.tokens ? children(t.tokens) : references(t.text);
      }
    }
    return items.map((token, i) => <Fragment key={i}>{element(token as MarkedToken)}</Fragment>);
  }
  return (
    <>
      <div className="chat-answer selectable min-w-0 wrap-anywhere">
        {tokens ? render(tokens) : text}
      </div>
      {url && (
        <Confirm
          title="Open this link in your browser?"
          action="Open link"
          onClose={() => setUrl(null)}
          onConfirm={() => attempt(call('link_open', { url }))}
        >
          <p className="selectable wrap-anywhere">{url}</p>
        </Confirm>
      )}
    </>
  );
}
