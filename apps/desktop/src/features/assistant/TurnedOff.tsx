import type { ReactNode } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { Button } from '@/components/ui/Button';

interface TurnedOffProps {
  children: ReactNode;
  /** Called before the settings open. */
  onLeave?: () => void;
}

/** Says why something needs the assistant, and leads to where it is turned on. */
export function TurnedOff({ children, onLeave }: TurnedOffProps) {
  const openSettings = useNavigation((state) => state.openSettings);
  return (
    <div className="flex flex-col items-start gap-4 text-pretty text-ink-soft">
      <p>{children}</p>
      <p>
        You can use a model that runs on this computer, or a service such as OpenRouter, Hugging
        Face, OpenAI or Anthropic with a key of your own.
      </p>
      <Button
        variant="primary"
        onClick={() => {
          onLeave?.();
          openSettings('assistant');
        }}
      >
        Set up the assistant
      </Button>
    </div>
  );
}
