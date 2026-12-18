import { clsx } from 'clsx';
import { ChevronDown } from 'lucide-react';
import { useId, useState, type ComponentProps, type ReactNode } from 'react';
import { Menu, MenuItem } from './Menu';

// Without corners: a single line is a capsule, more lines are a box.
const BOX =
  'w-full border border-line-strong bg-transparent px-3 placeholder:text-ink-faint focus:border-accent focus:outline-none disabled:opacity-50';

interface FieldProps {
  label: string;
  hint?: ReactNode;
  className?: string | undefined;
}

export function TextField({
  label,
  hint,
  className,
  ...props
}: ComponentProps<'input'> & FieldProps) {
  const id = useId();
  return (
    <div className={className}>
      <label htmlFor={id} className="mb-1 block text-small font-medium text-ink-soft">
        {label}
      </label>
      <input
        id={id}
        type="text"
        autoComplete="off"
        spellCheck={false}
        aria-describedby={hint ? `${id}-hint` : undefined}
        className={clsx(BOX, 'h-9 rounded-control')}
        {...props}
      />
      {hint && (
        <p id={`${id}-hint`} className="mt-1 text-small text-pretty text-ink-faint">
          {hint}
        </p>
      )}
    </div>
  );
}

export function TextArea({
  label,
  hint,
  className,
  ...props
}: ComponentProps<'textarea'> & FieldProps) {
  const id = useId();
  return (
    <div className={className}>
      <label htmlFor={id} className="mb-1 block text-small font-medium text-ink-soft">
        {label}
      </label>
      <textarea id={id} rows={4} className={clsx(BOX, 'resize-y rounded-box py-2')} {...props} />
      {hint && <p className="mt-1 text-small text-pretty text-ink-faint">{hint}</p>}
    </div>
  );
}

export interface Choice<Value extends string> {
  value: Value;
  label: string;
}

interface SelectProps<Value extends string> {
  label: string;
  /** Keeps the label for screen readers only. */
  bare?: boolean;
  value: Value;
  options: readonly Choice<Value>[];
  onChange: (value: Value) => void;
  /** Without a border of its own, for a row that already has one. */
  plain?: boolean;
  className?: string;
}

/** A choice of one, in VELORA's own menu rather than the system's list. */
export function Select<Value extends string>(props: SelectProps<Value>) {
  const id = useId();
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const current = props.options.find((option) => option.value === props.value);
  return (
    <div className={props.className}>
      <label
        htmlFor={id}
        className={props.bare ? 'sr-only' : 'mb-1 block text-small font-medium text-ink-soft'}
      >
        {props.label}
      </label>
      <button
        id={id}
        type="button"
        // Read like the system's own list: a field that shows its choice and opens to the others.
        role="combobox"
        aria-haspopup="menu"
        aria-expanded={anchor !== null}
        aria-describedby={`${id}-value`}
        onClick={(event) => {
          const field = event.currentTarget;
          setAnchor((was) => (was ? null : field));
        }}
        onKeyDown={(event) => {
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            setAnchor(event.currentTarget);
          }
        }}
        className={clsx(
          'flex h-9 w-full min-w-0 items-center gap-2 text-left focus:outline-none disabled:opacity-50',
          props.plain
            ? 'focus-visible:text-accent'
            : 'rounded-control border border-line-strong bg-raised pr-2.5 pl-3.5 hover:border-ink-faint focus-visible:border-accent aria-expanded:border-accent',
        )}
      >
        <span id={`${id}-value`} className="min-w-0 flex-1 truncate">
          {current?.label}
        </span>
        <ChevronDown
          size={15}
          strokeWidth={2}
          aria-hidden
          className="shrink-0 text-ink-faint transition-transform duration-200 in-aria-expanded:rotate-180"
        />
      </button>
      {anchor && (
        <Menu label={props.label} anchor={anchor} matchWidth onClose={() => setAnchor(null)}>
          {props.options.map((option) => (
            <MenuItem
              key={option.value}
              checked={option.value === props.value}
              onSelect={() => {
                setAnchor(null);
                if (option.value !== props.value) props.onChange(option.value);
              }}
            >
              {option.label}
            </MenuItem>
          ))}
        </Menu>
      )}
    </div>
  );
}
