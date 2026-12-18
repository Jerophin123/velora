import { useQuery } from '@tanstack/react-query';
import { ArrowLeft, ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { SearchInput } from '@/components/ui/SearchInput';
import { Section } from '@/features/settings/Section';
import { attempt } from '@/lib/api/attempt';
import { call } from '@/lib/tauri/bridge';
import { plural } from '@/lib/utilities/format';
import licence from '../../../../../LICENSE?raw';
import { DOCUMENTS, loadThirdParty, type DocumentName, type ThirdParty } from './documents';
import { LegalText } from './LegalText';

const ABOUT: Record<DocumentName | 'licences', string> = {
  privacy: 'What is stored, what leaves this computer, and where it goes.',
  terms: 'The rules for using VELORA.',
  ai: 'What the assistant does by itself, what it asks, and where it can be wrong.',
  licences: 'Every library and font in VELORA, with the text of its licence.',
};
const LICENCES = 'Open-source licences';

/** Everything legal in one place. */
export function LegalSection() {
  const [open, setOpen] = useState<DocumentName | 'licences' | null>(null);
  if (open === null) {
    const entries = [
      ...(Object.keys(DOCUMENTS) as DocumentName[]).map((name) => [name, DOCUMENTS[name].title]),
      ['licences', LICENCES],
    ] as [DocumentName | 'licences', string][];
    return (
      <>
        <Section title="Documents">
          <ul className="divide-y divide-line">
            {entries.map(([name, title]) => (
              <li key={name}>
                <button
                  type="button"
                  onClick={() => setOpen(name)}
                  className="-mx-2 flex w-[calc(100%+16px)] items-center gap-4 rounded-box px-2 py-3 text-left transition duration-150 hover:bg-hover"
                >
                  <span className="mr-auto">
                    <span className="block font-medium">{title}</span>
                    <span className="block text-small text-ink-faint">{ABOUT[name]}</span>
                  </span>
                  <ChevronRight size={16} className="shrink-0 text-ink-faint" aria-hidden />
                </button>
              </li>
            ))}
          </ul>
        </Section>
        <Section title="Copyright">
          <p className="selectable py-3 text-pretty text-ink-soft">
            Copyright © 2026 the VELORA authors.
          </p>
          <details className="py-2">
            <summary className="cursor-pointer">Apache License, Version 2.0</summary>
            <pre className="selectable mt-3 text-small whitespace-pre-wrap wrap-anywhere text-ink-soft">
              {licence}
            </pre>
          </details>
          <p className="py-3 text-small text-pretty text-ink-faint">
            Gmail, Outlook, OpenRouter, Hugging Face, OpenAI, Anthropic and other names belong to
            their owners. VELORA is not connected with them.
          </p>
        </Section>
      </>
    );
  }
  return (
    <>
      <Button variant="ghost" className="mb-4 -ml-3" autoFocus onClick={() => setOpen(null)}>
        <ArrowLeft size={15} aria-hidden />
        All documents
      </Button>
      <h2 className="mb-4 text-title font-semibold">
        {open === 'licences' ? LICENCES : DOCUMENTS[open].title}
      </h2>
      {open === 'licences' ? <Licences /> : <LegalText key={open} name={open} onOpen={setOpen} />}
    </>
  );
}

function Licences() {
  const [search, setSearch] = useState('');
  const { data, error } = useQuery({
    queryKey: ['thirdParty'],
    queryFn: loadThirdParty,
    staleTime: Infinity,
    gcTime: 60_000,
  });
  if (error) return <p role="alert">The list could not be read.</p>;
  if (!data) return <p role="status">Reading the list…</p>;
  const wanted = search.trim().toLowerCase();
  const found = data.packages.filter(({ name, licence }) =>
    `${name} ${licence}`.toLowerCase().includes(wanted),
  );
  return (
    <>
      <p className="mb-4 text-pretty text-ink-soft">
        VELORA is built with the work of many people. Some entries are only part of the versions for
        macOS or Linux. SQLite is in the public domain.
      </p>
      <SearchInput label="Find a library or licence" value={search} onChange={setSearch} />
      <p role="status" className="my-2 text-small text-ink-faint">
        {plural(found.length, 'entry', 'entries')}
      </p>
      <ul className="divide-y divide-line border-y border-line">
        {found.map((one) => (
          <Package key={`${one.name}@${one.version}`} one={one} texts={data.texts} />
        ))}
      </ul>
    </>
  );
}

interface PackageProps {
  one: ThirdParty['packages'][number];
  texts: string[];
}

function Package({ one, texts }: PackageProps) {
  const [open, setOpen] = useState(false);
  return (
    <li>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="-mx-2 flex w-[calc(100%+16px)] items-baseline gap-2 rounded-box px-2 py-2 text-left hover:bg-hover"
      >
        <span className="font-medium wrap-anywhere">{one.name}</span>
        <span className="text-small text-ink-faint">{one.version}</span>
        <span className="ml-auto text-right text-small text-ink-soft">{one.licence}</span>
      </button>
      {open && (
        <div className="flex flex-col gap-3 pb-4 text-small">
          <p>
            <TextButton onClick={() => void attempt(call('link_open', { url: one.url }))}>
              {one.url}
            </TextButton>
          </p>
          {one.texts.length === 0 && (
            <p className="text-ink-soft">
              This package came without a separate licence text. It names its licence as{' '}
              {one.licence}
              {one.authors &&
                one.authors.length > 0 &&
                ` and its authors as ${one.authors.join(', ')}`}
              .
            </p>
          )}
          {one.texts.map((index) => (
            <pre
              key={index}
              className="selectable max-h-72 overflow-y-auto rounded-box bg-hover p-3 font-mono whitespace-pre-wrap"
            >
              {texts[index]}
            </pre>
          ))}
        </div>
      )}
    </li>
  );
}
