import { create } from 'zustand';

/** Whether the form that writes a new email is open, outside of any draft. */
export const useGenerate = create<{ open: boolean; setOpen: (open: boolean) => void }>((set) => ({
  open: false,
  setOpen: (open) => set({ open }),
}));
