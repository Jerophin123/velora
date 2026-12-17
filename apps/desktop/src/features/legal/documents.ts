import ai from '../../../../../docs/legal/ai.md?raw';
import privacy from '../../../../../docs/legal/privacy.md?raw';
import terms from '../../../../../docs/legal/terms.md?raw';

export const DOCUMENTS = {
  privacy: { title: 'Privacy notice', source: privacy },
  terms: { title: 'Terms of use', source: terms },
  ai: { title: 'Notice about the assistant', source: ai },
} as const;
export type DocumentName = keyof typeof DOCUMENTS;

export type Inline = { kind: 'text' | 'strong' | 'gap'; text: string } | LinkPart;
interface LinkPart {
  kind: 'link';
  text: string;
  to: DocumentName;
}
export type Block =
  { kind: 'heading' | 'text'; parts: Inline[] } | { kind: 'list'; items: Inline[][] };

const PARTS = /\*\*(.+?)\*\*|\[([^\]]+)\]\((\w+)\)|\[([^\]]+)\]/g;

/** Bold text, links between the documents, and gaps that the publisher has to fill. */
function inline(line: string): Inline[] {
  const parts: Inline[] = [];
  let at = 0;
  for (const match of line.matchAll(PARTS)) {
    const [whole, strong, linked, to, gap] = match;
    if (match.index > at) parts.push({ kind: 'text', text: line.slice(at, match.index) });
    if (strong) parts.push({ kind: 'strong', text: strong });
    else if (linked && to) parts.push({ kind: 'link', text: linked, to: to as DocumentName });
    else if (gap) parts.push({ kind: 'gap', text: gap });
    at = match.index + whole.length;
  }
  if (at < line.length) parts.push({ kind: 'text', text: line.slice(at) });
  return parts;
}

/** Reads the little Markdown that the documents use. The title is shown elsewhere. */
export function parseDocument(source: string): Block[] {
  return source
    .replaceAll('\r\n', '\n')
    .split(/\n{2,}/)
    .flatMap((part): Block[] => {
      const text = part.trim();
      if (!text || text.startsWith('# ')) return [];
      if (text.startsWith('## ')) return [{ kind: 'heading', parts: inline(text.slice(3)) }];
      if (text.startsWith('- ')) {
        return [{ kind: 'list', items: text.split('\n').map((line) => inline(line.slice(2))) }];
      }
      return [{ kind: 'text', parts: inline(text) }];
    });
}

/** Whether something in it is still missing. */
export const isUnfinished = (source: string) =>
  parseDocument(source).some((block) =>
    (block.kind === 'list' ? block.items.flat() : block.parts).some(({ kind }) => kind === 'gap'),
  );

export interface ThirdParty {
  packages: {
    name: string;
    version: string;
    kind: 'Rust' | 'JavaScript' | 'Font';
    licence: string;
    url: string;
    /** Where no text came with the package. */
    authors?: string[];
    texts: number[];
  }[];
  texts: string[];
}

/** Large, so it is only read when somebody looks at it. Made by scripts/licences.mjs. */
export const loadThirdParty = async (): Promise<ThirdParty> =>
  JSON.parse((await import('./thirdParty.json?raw')).default) as ThirdParty;
