import { CircleAlert } from 'lucide-react';
import { Button } from '@/components/ui/Button';

interface ErrorStateProps {
  title: string;
  message: string;
  onRetry?: (() => void) | undefined;
}

export function ErrorState({ title, message, onRetry }: ErrorStateProps) {
  return (
    <div role="alert" className="max-w-[400px]">
      <CircleAlert size={26} strokeWidth={1.25} className="mb-4 text-danger" aria-hidden />
      <h1 className="text-title font-semibold">{title}</h1>
      <p className="selectable mt-2 text-pretty text-ink-soft">{message}</p>
      {onRetry && (
        <Button variant="primary" className="mt-5" onClick={onRetry}>
          Try again
        </Button>
      )}
    </div>
  );
}
