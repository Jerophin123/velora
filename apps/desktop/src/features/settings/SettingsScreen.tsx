import { useNavigation, type SettingsSection } from '@/app/router/navigation';
import { Glyph, type GlyphName } from '@/components/ui/Glyph';
import { AccountsSection } from '@/features/accounts/AccountsSection';
import { LegalSection } from '@/features/legal/LegalSection';
import { AboutSection } from './AboutSection';
import { AssistantSection } from './AssistantSection';
import { GeneralSection } from './GeneralSection';
import { LabelsSection } from './LabelsSection';
import { NotificationsSection } from './NotificationsSection';
import { SecuritySection } from './SecuritySection';
import { ShortcutsSection } from './ShortcutsSection';
import { StorageSection } from './StorageSection';
import { WorkspaceSection } from './WorkspaceSection';

interface Place {
  title: string;
  /** One line under the title, about what is decided here. */
  blurb: string;
  glyph: GlyphName;
  content: () => React.ReactNode;
}

const SECTIONS: Record<SettingsSection, Place> = {
  accounts: {
    title: 'Accounts',
    blurb: 'The mail accounts on this computer, how they sign in, and who you write as.',
    glyph: 'accounts',
    content: () => <AccountsSection />,
  },
  general: {
    title: 'General',
    blurb: 'How VELORA looks, how it sends, and what it does in the background.',
    glyph: 'general',
    content: () => <GeneralSection />,
  },
  workspace: {
    title: 'Workspace',
    blurb: 'What you see first, and how mail is sorted for you.',
    glyph: 'workspace',
    content: () => <WorkspaceSection />,
  },
  notifications: {
    title: 'Notifications',
    blurb: 'Which mail announces itself, and what you can do from a notification.',
    glyph: 'bell',
    content: () => <NotificationsSection />,
  },
  shortcuts: {
    title: 'Shortcuts',
    blurb: 'Keys for everything you do often.',
    glyph: 'keyboard',
    content: () => <ShortcutsSection />,
  },
  labels: {
    title: 'Labels',
    blurb: 'Your own names for groups of messages.',
    glyph: 'tag',
    content: () => <LabelsSection />,
  },
  assistant: {
    title: 'Assistant',
    blurb: 'The language model that helps you read and write, and what it may see.',
    glyph: 'sparkles',
    content: () => <AssistantSection />,
  },
  security: {
    title: 'Encryption and privacy',
    blurb: 'OpenPGP keys, remote content and what leaves this computer.',
    glyph: 'shield',
    content: () => <SecuritySection />,
  },
  storage: {
    title: 'Storage and backup',
    blurb: 'What is kept on this computer, its health, and copies of it.',
    glyph: 'database',
    content: () => <StorageSection />,
  },
  legal: {
    title: 'Legal',
    blurb: 'Terms, privacy and the licences of the parts VELORA is built from.',
    glyph: 'scale',
    content: () => <LegalSection />,
  },
  about: {
    title: 'About',
    blurb: 'This version of VELORA, and its updates.',
    glyph: 'info',
    content: () => <AboutSection />,
  },
};

const GROUPS: readonly { title: string; sections: SettingsSection[] }[] = [
  { title: 'Mail', sections: ['accounts', 'labels', 'notifications'] },
  { title: 'App', sections: ['general', 'workspace', 'shortcuts', 'assistant'] },
  { title: 'Data', sections: ['security', 'storage'] },
  { title: 'VELORA', sections: ['about', 'legal'] },
];

export function SettingsScreen() {
  const { section, openSettings } = useNavigation();
  const { title, blurb, glyph, content } = SECTIONS[section];
  return (
    <div className="min-w-0 flex-1 overflow-y-auto">
      <div className="mx-auto flex max-w-[980px] flex-wrap gap-x-10 gap-y-6 px-6 pt-8 pb-16">
        <nav aria-label="Settings" className="w-[212px] shrink-0 max-md:w-full">
          <div className="sticky top-8 flex flex-col gap-4 max-md:flex-row max-md:flex-wrap max-md:gap-1">
            {GROUPS.map((group) => (
              <div key={group.title} className="max-md:contents">
                <h2 className="mb-1 px-2.5 text-micro font-medium tracking-[0.08em] text-ink-faint uppercase max-md:hidden">
                  {group.title}
                </h2>
                <ul className="flex flex-col gap-px max-md:contents">
                  {group.sections.map((name) => (
                    <li key={name}>
                      <button
                        type="button"
                        aria-current={name === section ? 'page' : undefined}
                        onClick={() => openSettings(name)}
                        className="group flex h-9 w-full items-center gap-2.5 rounded-control px-2 text-left text-ink-soft transition duration-150 hover:bg-hover hover:text-ink aria-[current]:bg-selected aria-[current]:font-medium aria-[current]:text-ink"
                      >
                        <span className="grid size-5 shrink-0 place-items-center text-ink-faint transition duration-150 group-hover:text-ink group-aria-[current]:text-accent">
                          <Glyph name={SECTIONS[name].glyph} size={17} />
                        </span>
                        <span className="truncate">{SECTIONS[name].title}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </nav>
        <div className="min-w-[300px] flex-1">
          <header className="mb-7 flex items-start gap-3.5">
            <span key={section} className="glyph-play mt-[3px] shrink-0 text-accent">
              <Glyph name={glyph} size={24} />
            </span>
            <div className="min-w-0">
              <h1 className="text-title font-semibold">{title}</h1>
              <p className="text-pretty text-ink-faint">{blurb}</p>
            </div>
          </header>
          <div key={section} className="settings-enter">
            {content()}
          </div>
        </div>
      </div>
    </div>
  );
}
