import type { ReactNode } from 'react';
import { Waiting } from '@/components/feedback/Handoff';
import { TextButton } from '@/components/ui/Banner';
import type { HomeSection } from '@/types/generated/HomeSection';
import { SECTION_TITLES } from './sections';

interface PartProps {
  section: HomeSection;
  more?: () => void;
  /** Said instead of the content when there is none. */
  empty: string | null;
  /** Still being read. */
  pending?: boolean;
  /** Beside the title. */
  aside?: ReactNode;
  /** Something other than lines. */
  figure?: boolean;
  children: ReactNode;
}

const CARD = 'mb-4 break-inside-avoid rounded-panel border border-line px-5';

/** One card of the Command Centre. */
export function Part({ section, more, empty, pending, aside, figure, children }: PartProps) {
  const title = SECTION_TITLES[section];
  // With nothing to show, a section is one quiet line.
  if (empty) {
    return (
      <section aria-label={title} className={`${CARD} flex flex-wrap gap-x-3 py-3`}>
        <h2 className="text-ink-soft">{title}</h2>
        <p className="ml-auto text-ink-faint">{empty}</p>
      </section>
    );
  }
  return (
    <section aria-label={title} className={`${CARD} pt-4 pb-3`}>
      <header className="mb-2 flex min-h-6 flex-wrap items-center gap-x-4 gap-y-1">
        <h2 className="mr-auto font-semibold">{title}</h2>
        {aside}
        {more && <TextButton onClick={more}>Show all</TextButton>}
      </header>
      {pending ? <Waiting /> : figure ? children : <ul>{children}</ul>}
    </section>
  );
}
