import { useNavigation, type SettingsSection } from '@/app/router/navigation';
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

const SECTIONS: Record<SettingsSection, { title: string; content: () => React.ReactNode }> = {
  accounts: { title: 'Accounts', content: () => <AccountsSection /> },
  general: { title: 'General', content: () => <GeneralSection /> },
  workspace: { title: 'Workspace', content: () => <WorkspaceSection /> },
  notifications: { title: 'Notifications', content: () => <NotificationsSection /> },
  shortcuts: { title: 'Shortcuts', content: () => <ShortcutsSection /> },
  labels: { title: 'Labels', content: () => <LabelsSection /> },
  assistant: { title: 'Assistant', content: () => <AssistantSection /> },
  security: { title: 'Encryption and privacy', content: () => <SecuritySection /> },
  storage: { title: 'Storage and backup', content: () => <StorageSection /> },
  legal: { title: 'Legal', content: () => <LegalSection /> },
  about: { title: 'About', content: () => <AboutSection /> },
};

export function SettingsScreen() {
  const { section, openSettings } = useNavigation();
  const { title, content } = SECTIONS[section];
  return (
    <div className="min-w-0 flex-1 overflow-y-auto">
      <div className="mx-auto flex max-w-[940px] flex-wrap gap-x-10 gap-y-6 px-6 pt-10 pb-16">
        <nav aria-label="Settings" className="w-[180px] shrink-0 max-md:w-full">
          <ul className="sticky top-10 flex flex-col gap-px max-md:flex-row max-md:flex-wrap">
            {(Object.keys(SECTIONS) as SettingsSection[]).map((name) => (
              <li key={name}>
                <button
                  type="button"
                  aria-current={name === section ? 'page' : undefined}
                  onClick={() => openSettings(name)}
                  className="h-8 w-full rounded-control px-2.5 text-left text-ink-soft transition duration-150 hover:bg-hover hover:text-ink aria-[current]:bg-selected aria-[current]:font-medium aria-[current]:text-ink"
                >
                  {SECTIONS[name].title}
                </button>
              </li>
            ))}
          </ul>
        </nav>
        <div className="min-w-[300px] flex-1">
          <h1 className="mb-6 text-title font-semibold">{title}</h1>
          {content()}
        </div>
      </div>
    </div>
  );
}
