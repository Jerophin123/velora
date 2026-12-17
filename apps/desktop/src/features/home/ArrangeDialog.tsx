import { ArrowDown, ArrowUp } from 'lucide-react';
import { useId } from 'react';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { IconButton } from '@/components/ui/IconButton';
import { Switch } from '@/components/ui/Switch';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';
import type { HomeSection } from '@/types/generated/HomeSection';
import { ALL_SECTIONS, SECTION_TITLES } from './sections';

/** Order and choice of what the Command Centre shows. Every change applies at once. */
export function ArrangeDialog({ onClose }: { onClose: () => void }) {
  const { homeSections: shown } = useSettings();
  const update = useUpdateSettings();
  const set = (homeSections: HomeSection[]) => update({ homeSections });
  const move = (index: number, offset: number) => {
    const next = [...shown];
    const [section] = next.splice(index, 1);
    if (section) next.splice(index + offset, 0, section);
    set(next);
  };
  const hidden = ALL_SECTIONS.filter((section) => !shown.includes(section));
  return (
    <Dialog title="Arrange the Command Centre" onClose={onClose}>
      <p className="mb-3 text-pretty text-ink-soft">The first ones stand at the top.</p>
      <ul className="divide-y divide-line border-y border-line">
        {shown.map((section, index) => (
          <Entry key={section} section={section} on onToggle={() => set(shown.toSpliced(index, 1))}>
            <IconButton
              icon={ArrowUp}
              label={`Move ${SECTION_TITLES[section]} up`}
              disabled={index === 0}
              onClick={() => move(index, -1)}
            />
            <IconButton
              icon={ArrowDown}
              label={`Move ${SECTION_TITLES[section]} down`}
              disabled={index === shown.length - 1}
              onClick={() => move(index, 1)}
            />
          </Entry>
        ))}
        {hidden.map((section) => (
          <Entry
            key={section}
            section={section}
            on={false}
            onToggle={() => set([...shown, section])}
          />
        ))}
      </ul>
      <div className="mt-5 flex justify-end">
        <Button variant="primary" onClick={onClose}>
          Done
        </Button>
      </div>
    </Dialog>
  );
}

interface EntryProps {
  section: HomeSection;
  on: boolean;
  onToggle: () => void;
  children?: React.ReactNode;
}

function Entry({ section, on, onToggle, children }: EntryProps) {
  const id = useId();
  return (
    <li className="flex h-11 items-center gap-1">
      <span id={id} className={`mr-auto ${on ? '' : 'text-ink-faint'}`}>
        {SECTION_TITLES[section]}
      </span>
      {children}
      <span className="ml-2">
        <Switch labelledBy={id} checked={on} onChange={onToggle} />
      </span>
    </li>
  );
}
