import { FilePenLine } from 'lucide-react';
import { useState } from 'react';
import { Banner, TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import {
  DOCUMENTS,
  isUnfinished,
  parseDocument,
  type DocumentName,
  type Inline,
} from './documents';

interface LegalTextProps {
  name: DocumentName;
  onOpen: (name: DocumentName) => void;
}

export function LegalText({ name, onOpen }: LegalTextProps) {
  const { source } = DOCUMENTS[name];
  const show = (parts: Inline[]) =>
    parts.map((part, index) => {
      switch (part.kind) {
        case 'text':
          return part.text;
        case 'strong':
          return (
            <strong key={index} className="font-semibold text-ink">
              {part.text}
            </strong>
          );
        case 'gap':
          return (
            <mark key={index} className="rounded-[4px] bg-selected px-1 text-small text-ink">
              {part.text}
            </mark>
          );
        case 'link':
          return (
            <TextButton key={index} onClick={() => onOpen(part.to)}>
              {part.text}
            </TextButton>
          );
      }
    });
  return (
    <div className="flex flex-col gap-3">
      {isUnfinished(source) && (
        <Banner icon={FilePenLine}>
          This is a draft. The marked places have to be filled in by the publisher, and a lawyer has
          not checked it yet.
        </Banner>
      )}
      <div className="selectable flex max-w-[68ch] flex-col gap-3 text-read text-pretty text-ink-soft">
        {parseDocument(source).map((block, index) => {
          if (block.kind === 'heading') {
            return (
              <h3 key={index} className="mt-4 font-semibold text-ink">
                {show(block.parts)}
              </h3>
            );
          }
          if (block.kind === 'list') {
            return (
              <ul key={index} className="flex list-disc flex-col gap-1.5 pl-5">
                {block.items.map((item, at) => (
                  <li key={at}>{show(item)}</li>
                ))}
              </ul>
            );
          }
          return <p key={index}>{show(block.parts)}</p>;
        })}
      </div>
    </div>
  );
}

/** Links to the documents from places outside of the settings. */
export function LegalLinks() {
  const [open, setOpen] = useState<DocumentName | null>(null);
  return (
    <>
      <span className="flex flex-wrap gap-x-4 gap-y-1 text-small">
        {(Object.keys(DOCUMENTS) as DocumentName[]).map((name) => (
          <TextButton key={name} onClick={() => setOpen(name)}>
            {DOCUMENTS[name].title}
          </TextButton>
        ))}
      </span>
      {open && (
        <Dialog title={DOCUMENTS[open].title} wide onClose={() => setOpen(null)}>
          <LegalText key={open} name={open} onOpen={setOpen} />
          <div className="mt-5 flex justify-end">
            <Button onClick={() => setOpen(null)}>Close</Button>
          </div>
        </Dialog>
      )}
    </>
  );
}
