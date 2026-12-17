import { Search, type LucideIcon } from 'lucide-react';

interface SearchInputProps {
  label: string;
  icon?: LucideIcon;
  value: string;
  onChange: (value: string) => void;
  className?: string;
}

/** A field that narrows what is on a page. */
export function SearchInput(props: SearchInputProps) {
  const { icon: Icon = Search } = props;
  return (
    <div className={`relative ${props.className ?? 'flex-1'}`}>
      <Icon
        size={15}
        aria-hidden
        className="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-ink-faint"
      />
      <input
        type="text"
        role="searchbox"
        autoComplete="off"
        spellCheck={false}
        aria-label={props.label}
        placeholder={props.label}
        value={props.value}
        onChange={(event) => props.onChange(event.target.value)}
        className="h-9 w-full rounded-control border border-line-strong bg-transparent pr-3 pl-8 placeholder:text-ink-faint focus:border-accent focus:outline-none"
      />
    </div>
  );
}
