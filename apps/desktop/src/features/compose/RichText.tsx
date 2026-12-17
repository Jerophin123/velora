import { Placeholder } from '@tiptap/extension-placeholder';
import { EditorContent, useEditor, useEditorState, type Editor } from '@tiptap/react';
import { StarterKit } from '@tiptap/starter-kit';
import {
  Bold,
  Code,
  Italic,
  Link2,
  List,
  ListOrdered,
  RemoveFormatting,
  Strikethrough,
  TextQuote,
  Underline,
  type LucideIcon,
} from 'lucide-react';
import { useState, type Ref, useImperativeHandle } from 'react';
import { Button } from '@/components/ui/Button';
import { IconButton } from '@/components/ui/IconButton';
import { MOD_LABEL } from '@/constants/platform';

const EXTENSIONS = [
  StarterKit.configure({
    heading: { levels: [2, 3] },
    link: {
      openOnClick: false,
      defaultProtocol: 'https',
      protocols: ['mailto'],
      HTMLAttributes: { target: null, rel: null },
    },
  }),
  Placeholder.configure({ placeholder: 'Write your message' }),
];

export interface RichTextHandle {
  /** Replaces everything, as if it had been typed. */
  replace: (html: string) => void;
}

interface RichTextProps {
  initial: string;
  autoFocus: boolean;
  onChange: (html: string) => void;
  ref: Ref<RichTextHandle>;
}

export function RichText({ initial, autoFocus, onChange, ref }: RichTextProps) {
  const editor = useEditor({
    extensions: EXTENSIONS,
    content: initial,
    autofocus: autoFocus ? 'start' : false,
    // The content security policy allows no injected styles. They are in global.css.
    injectCSS: false,
    editorProps: {
      attributes: { role: 'textbox', 'aria-multiline': 'true', 'aria-label': 'Message' },
    },
    onUpdate: ({ editor }) => onChange(editor.getHTML()),
  });
  useImperativeHandle(
    ref,
    () => ({ replace: (html) => void editor.commands.setContent(html, { emitUpdate: true }) }),
    [editor],
  );
  return (
    <>
      <EditorContent editor={editor} className="rich-text min-h-0 flex-1 overflow-y-auto" />
      <Formatting editor={editor} />
    </>
  );
}

function Formatting({ editor }: { editor: Editor }) {
  const [link, setLink] = useState<string | null>(null);
  const active = useEditorState({
    editor,
    selector: ({ editor }) => ({
      bold: editor.isActive('bold'),
      italic: editor.isActive('italic'),
      underline: editor.isActive('underline'),
      strike: editor.isActive('strike'),
      bulletList: editor.isActive('bulletList'),
      orderedList: editor.isActive('orderedList'),
      blockquote: editor.isActive('blockquote'),
      code: editor.isActive('code'),
      link: editor.isActive('link'),
    }),
  });
  const focused = () => editor.chain().focus();
  const button = (
    name: keyof typeof active,
    icon: LucideIcon,
    label: string,
    run: () => void,
    key?: string,
  ) => (
    <IconButton
      icon={icon}
      label={label}
      aria-pressed={active[name]}
      {...(key && { shortcut: `${MOD_LABEL} ${key}` })}
      // Keeps the selection in the text.
      onPointerDown={(event) => event.preventDefault()}
      onClick={run}
      className="size-7! aria-pressed:bg-selected aria-pressed:text-ink"
    />
  );

  if (link !== null) {
    const done = (href: string) => {
      if (href) {
        const full = /^[a-z]+:/i.test(href) ? href : `https://${href}`;
        focused().extendMarkRange('link').setLink({ href: full }).run();
      } else focused().extendMarkRange('link').unsetLink().run();
      setLink(null);
    };
    return (
      <form
        className="flex items-center gap-2 px-4 py-1"
        onKeyDown={(event) => {
          if (event.key !== 'Escape') return;
          event.stopPropagation();
          setLink(null);
        }}
        onSubmit={(event) => {
          event.preventDefault();
          done(link.trim());
        }}
      >
        <input
          autoFocus
          type="text"
          aria-label="Link address"
          placeholder="https://"
          value={link}
          onChange={(event) => setLink(event.target.value)}
          className="h-7 min-w-0 flex-1 rounded-control border border-line-strong bg-transparent px-2 text-small focus:border-accent focus:outline-none"
        />
        <Button type="submit" className="h-7">
          {link.trim() || !active.link ? 'Set link' : 'Remove link'}
        </Button>
      </form>
    );
  }

  return (
    <div role="toolbar" aria-label="Formatting" className="flex flex-wrap px-4 py-1">
      {button('bold', Bold, 'Bold', () => focused().toggleBold().run(), 'B')}
      {button('italic', Italic, 'Italic', () => focused().toggleItalic().run(), 'I')}
      {button('underline', Underline, 'Underline', () => focused().toggleUnderline().run(), 'U')}
      {button('strike', Strikethrough, 'Strike through', () => focused().toggleStrike().run())}
      {button('bulletList', List, 'List', () => focused().toggleBulletList().run())}
      {button('orderedList', ListOrdered, 'Numbered list', () =>
        focused().toggleOrderedList().run(),
      )}
      {button('blockquote', TextQuote, 'Quote', () => focused().toggleBlockquote().run())}
      {button('code', Code, 'Code', () => focused().toggleCode().run())}
      {button('link', Link2, 'Link', () => {
        setLink((editor.getAttributes('link')['href'] as string | undefined) ?? '');
      })}
      <IconButton
        icon={RemoveFormatting}
        label="Clear formatting"
        className="size-7!"
        onPointerDown={(event) => event.preventDefault()}
        onClick={() => focused().unsetAllMarks().clearNodes().run()}
      />
    </div>
  );
}
