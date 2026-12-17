import { clsx } from 'clsx';
import { useId, type ComponentProps, type ReactNode } from 'react';

const BOX =
  'w-full rounded-control border border-line-strong bg-transparent px-3 placeholder:text-ink-faint focus:border-accent focus:outline-none disabled:opacity-50';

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
        className={clsx(BOX, 'h-9')}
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
      <textarea id={id} rows={4} className={clsx(BOX, 'resize-y py-2')} {...props} />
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
  className?: string;
}

export function Select<Value extends string>(props: SelectProps<Value>) {
  const id = useId();
  return (
    <div className={props.className}>
      <label
        htmlFor={id}
        className={props.bare ? 'sr-only' : 'mb-1 block text-small font-medium text-ink-soft'}
      >
        {props.label}
      </label>
      <select
        id={id}
        value={props.value}
        onChange={(event) => props.onChange(event.target.value as Value)}
        className={clsx(BOX, 'h-9 bg-raised px-2')}
      >
        {props.options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </div>
  );
}
