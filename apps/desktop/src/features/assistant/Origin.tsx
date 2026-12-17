import { Cloud, HardDrive } from 'lucide-react';

/** Says where text is processed. */
export function Origin({ local, origin }: { local: boolean; origin: string }) {
  const Icon = local ? HardDrive : Cloud;
  return (
    <span className="inline-flex items-center gap-1.5 text-small text-ink-faint">
      <Icon size={14} strokeWidth={1.75} aria-hidden />
      {local ? 'Local, on this computer' : 'External'} · {origin}
    </span>
  );
}
