import { create } from 'zustand';

export interface Toast {
  id: number;
  message: string;
  tone: 'neutral' | 'danger';
  /** How long it stays, in milliseconds. */
  duration: number;
  action?: { label: string; run: () => void };
}

interface ToastState {
  toast: Toast | null;
  show: (message: string, options?: Partial<Pick<Toast, 'tone' | 'action' | 'duration'>>) => void;
  dismiss: () => void;
}

let nextId = 0;

/** One toast at a time: a newer message replaces the older one. */
export const useToasts = create<ToastState>((set) => ({
  toast: null,
  show: (message, options) =>
    set({
      toast: {
        id: (nextId += 1),
        message,
        tone: 'neutral',
        duration: options?.tone === 'danger' ? 9000 : 5000,
        ...options,
      },
    }),
  dismiss: () => set({ toast: null }),
}));
