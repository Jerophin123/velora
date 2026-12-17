import { Focus } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/Button';
import { MenuItem, MenuLine } from '@/components/ui/Menu';
import { MenuButton } from '@/components/ui/MenuButton';
import { shortTime } from '@/lib/utilities/format';
import { minutesLabel, type FocusMode } from './focusMode';

const LENGTHS = [25, 50, 90, 120];

/** Chooses how long to focus. */
export function FocusMenu({ focus }: { focus: FocusMode }) {
  const [minutes, setMinutes] = useState('45');
  const chosen = Number(minutes);
  return (
    <MenuButton icon={Focus} label="Focus Mode">
      {(close) => {
        const start = (length: number) => {
          close();
          focus.start(length);
        };
        return (
          <>
            <p className="max-w-[260px] px-2.5 pt-1 pb-2 text-small text-pretty text-ink-faint">
              Shows priority mail only and keeps other mail from interrupting. Problems with an
              account or with sending are still announced.
            </p>
            {LENGTHS.map((length) => (
              <MenuItem key={length} onSelect={() => start(length)}>
                {minutesLabel(length)}
              </MenuItem>
            ))}
            <MenuLine />
            <form
              className="flex items-center gap-2 p-1.5"
              onSubmit={(event) => {
                event.preventDefault();
                if (chosen >= 1) start(chosen);
              }}
            >
              <input
                type="number"
                aria-label="Minutes"
                min={1}
                max={1440}
                value={minutes}
                onChange={(event) => setMinutes(event.target.value)}
                className="h-8 w-20 rounded-control border border-line-strong bg-transparent px-2 text-small focus:border-accent focus:outline-none"
              />
              <span className="mr-auto text-small text-ink-faint">minutes</span>
              <Button type="submit" disabled={!(chosen >= 1 && chosen <= 1440)}>
                Start
              </Button>
            </form>
          </>
        );
      }}
    </MenuButton>
  );
}

/** Takes the place of the other parts of the sidebar while Focus Mode is on. */
export function FocusCard({ focus }: { focus: FocusMode }) {
  return (
    <div className="mb-3 rounded-control bg-accent-soft p-3">
      <p className="flex items-center gap-2 font-medium">
        <Focus size={15} strokeWidth={1.75} className="text-accent" aria-hidden />
        Focus until {shortTime(focus.until, new Date())}
      </p>
      <Button className="mt-2.5 w-full" onClick={focus.stop}>
        End Focus Mode
      </Button>
    </div>
  );
}
