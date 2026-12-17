import type { LucideIcon } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { IconButton } from './IconButton';
import { Menu } from './Menu';

interface MenuButtonProps {
  icon: LucideIcon;
  label: string;
  shortcut?: string;
  disabled?: boolean;
  className?: string;
  /** Opens the menu from elsewhere, such as a keyboard shortcut. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  children: (close: () => void) => ReactNode;
}

/** An icon button that opens a menu. */
export function MenuButton({ open, onOpenChange, children, ...button }: MenuButtonProps) {
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null);
  const [own, setOwn] = useState(false);
  const isOpen = open ?? own;
  const change = onOpenChange ?? setOwn;
  return (
    <>
      <IconButton
        ref={setAnchor}
        aria-haspopup="menu"
        aria-expanded={isOpen}
        onClick={() => change(!isOpen)}
        {...button}
      />
      {isOpen && (
        <Menu label={button.label} anchor={anchor} onClose={() => change(false)}>
          {children(() => change(false))}
        </Menu>
      )}
    </>
  );
}
