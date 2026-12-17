import { useId, useLayoutEffect, useRef } from 'react';

interface SegmentedProps<Value extends string> {
  value: Value;
  options: readonly { value: Value; label: string }[];
  onChange: (value: Value) => void;
  labelledBy?: string;
  label?: string;
}

/** A radio group drawn as joined segments. Native radios supply the keyboard behaviour. */
export function Segmented<Value extends string>(props: SegmentedProps<Value>) {
  const name = useId();
  const group = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLSpanElement>(null);

  useLayoutEffect(() => {
    const [box, mark] = [group.current, pill.current];
    const chosen = box?.querySelector<HTMLElement>('label:has(:checked)');
    if (!box || !mark || !chosen) return;
    const place = (glide: boolean) => {
      const left = chosen.offsetLeft;
      const before = Number.parseFloat(mark.style.left);
      // The first position, and a change of size, are no movement.
      if (glide && before !== left) mark.dataset['glide'] = left > before ? 'right' : 'left';
      else if (!glide) delete mark.dataset['glide'];
      mark.style.left = `${left}px`;
      mark.style.right = `${box.clientWidth - left - chosen.offsetWidth}px`;
    };
    place(mark.style.left !== '');
    const width = box.clientWidth;
    const observer = new ResizeObserver(() => {
      if (box.clientWidth !== width) place(false);
    });
    observer.observe(box);
    return () => observer.disconnect();
  }, [props.value]);

  return (
    <div
      ref={group}
      role="radiogroup"
      aria-label={props.label}
      aria-labelledby={props.labelledBy}
      className="relative inline-flex shrink-0 rounded-control bg-hover p-[3px]"
    >
      <span
        ref={pill}
        aria-hidden
        className="segment-pill absolute inset-y-[3px] rounded-[6px] bg-raised shadow-panel"
      />
      {props.options.map((option) => (
        <label
          key={option.value}
          className="relative rounded-[6px] px-2.5 py-0.5 text-small font-medium text-ink-soft transition-colors duration-150 hover:text-ink has-checked:text-ink has-focus-visible:outline-2 has-focus-visible:outline-accent"
        >
          <input
            type="radio"
            name={name}
            value={option.value}
            checked={option.value === props.value}
            onChange={() => props.onChange(option.value)}
            className="sr-only"
          />
          {option.label}
        </label>
      ))}
    </div>
  );
}
