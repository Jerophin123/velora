import { useState } from 'react';
import { timeChoices, localInput, type TimeChoice } from '@/lib/utilities/times';
import { whenTime } from '@/lib/utilities/format';
import { Button } from './Button';
import { MenuItem, MenuLine } from './Menu';

interface TimeMenuProps {
  action: string;
  choices?: TimeChoice[];
  onChoose: (at: number) => void;
}

/** Menu content for choosing a moment in the future. */
export function TimeMenu({ action, choices, onChoose }: TimeMenuProps) {
  const [now] = useState(() => new Date());
  const offered = choices ?? timeChoices(now);
  const [custom, setCustom] = useState(() => localInput(offered[0]!.at));
  const chosen = new Date(custom).getTime();
  return (
    <>
      {offered.map((choice) => (
        <MenuItem
          key={choice.label}
          detail={whenTime(choice.at)}
          onSelect={() => onChoose(choice.at.getTime())}
        >
          {choice.label}
        </MenuItem>
      ))}
      <MenuLine />
      <form
        className="flex items-center gap-2 p-1.5"
        onSubmit={(event) => {
          event.preventDefault();
          if (chosen > Date.now()) onChoose(chosen);
        }}
      >
        <input
          type="datetime-local"
          aria-label="Date and time"
          value={custom}
          min={localInput(now)}
          onChange={(event) => setCustom(event.target.value)}
          className="h-8 min-w-0 flex-1 rounded-control border border-line-strong bg-transparent px-2 text-small focus:border-accent focus:outline-none"
        />
        <Button type="submit" disabled={!(chosen > now.getTime())}>
          {action}
        </Button>
      </form>
    </>
  );
}
