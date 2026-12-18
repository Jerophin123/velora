import { useQueryClient } from '@tanstack/react-query';
import { lazy, Suspense, useState, type ComponentType } from 'react';
import { PLACES, openPlace } from '@/app/router/places';
import { useNavigation, useScreen, type Screen } from '@/app/router/navigation';
import { Sidebar } from '@/components/navigation/Sidebar';
import { CommandPalette } from '@/components/overlays/CommandPalette';
import { ShortcutsDialog } from '@/components/overlays/ShortcutsDialog';
import { ComposePanel } from '@/features/compose/ComposePanel';
import { useCompose } from '@/features/compose/composeStore';
import { useChat } from '@/features/chat/chatStore';
import { NewGenerateDialog } from '@/features/generate/GenerateDialog';
import { useGenerate } from '@/features/generate/generateStore';
import { useFocusEnd, useFocusMode } from '@/features/focus/focusMode';
import { HomeScreen } from '@/features/home/HomeScreen';
import { MailScreen } from '@/features/inbox/MailScreen';
import { byKey, useKeys } from '@/features/shortcuts/shortcuts';
import { useShortcuts } from '@/hooks/useShortcuts';
import { attempt } from '@/lib/api/attempt';
import { accountsQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';

const ChatPanel = lazy(() =>
  import('@/features/chat/ChatPanel').then((m) => ({ default: m.ChatPanel })),
);

// Only the two start screens have to be there at once.
const SCREENS: Record<Screen, ComponentType> = {
  home: HomeScreen,
  mail: MailScreen,
  followUps: lazy(() =>
    import('@/features/followUps/FollowUpsScreen').then((m) => ({ default: m.FollowUpsScreen })),
  ),
  drafts: lazy(() =>
    import('@/features/drafts/DraftsScreen').then((m) => ({ default: m.DraftsScreen })),
  ),
  scheduled: lazy(() =>
    import('@/features/drafts/ScheduledScreen').then((m) => ({ default: m.ScheduledScreen })),
  ),
  attachments: lazy(() =>
    import('@/features/attachments/AttachmentsScreen').then((m) => ({
      default: m.AttachmentsScreen,
    })),
  ),
  people: lazy(() =>
    import('@/features/people/PeopleScreen').then((m) => ({ default: m.PeopleScreen })),
  ),
  newsletters: lazy(() =>
    import('@/features/newsletters/NewslettersScreen').then((m) => ({
      default: m.NewslettersScreen,
    })),
  ),
  timeline: lazy(() =>
    import('@/features/timeline/TimelineScreen').then((m) => ({ default: m.TimelineScreen })),
  ),
  rules: lazy(() =>
    import('@/features/rules/RulesScreen').then((m) => ({ default: m.RulesScreen })),
  ),
  diagnostics: lazy(() =>
    import('@/features/accounts/DiagnosticsScreen').then((m) => ({
      default: m.DiagnosticsScreen,
    })),
  ),
  settings: lazy(() =>
    import('@/features/settings/SettingsScreen').then((m) => ({ default: m.SettingsScreen })),
  ),
};

export function AppShell() {
  const screen = useScreen();
  const reading = useNavigation((state) => state.reading && state.messageId !== null);
  const { openSettings, openSearch } = useNavigation.getState();
  const start = useCompose((state) => state.start);
  const client = useQueryClient();
  const keys = useKeys();
  const focus = useFocusMode();
  const [overlay, setOverlay] = useState<'shortcuts' | 'palette' | null>(null);
  useFocusEnd(focus);

  const sync = () => {
    void attempt(call('sync_now', { account: null })).then(() =>
      client.invalidateQueries({ queryKey: accountsQuery.queryKey }),
    );
  };
  const go = (id: string) => () => {
    const place = PLACES.find((place) => place.id === id);
    if (place) openPlace(place);
  };
  const { open: chatting, setOpen: setChatting } = useChat();
  const { open: generating, setOpen: setGenerating } = useGenerate();
  const toggleFocus = () => (focus.active ? focus.stop() : focus.start(50));

  useShortcuts(
    byKey(keys, {
      compose: () => void start('new'),
      generate: () => setGenerating(true),
      ask: () => setChatting(!chatting),
      shortcuts: () => setOverlay('shortcuts'),
      settings: () => openSettings('general'),
      palette: () => setOverlay('palette'),
      searchAll: () => openSearch(),
      focusMode: toggleFocus,
      sync,
      home: go('home'),
      inbox: go('inbox'),
      priority: go('priority'),
      followUps: go('followUps'),
    }),
  );

  const Content = SCREENS[screen];
  return (
    <div className="flex h-full gap-2.5 p-2.5">
      {!(screen === 'mail' && reading) && (
        <Sidebar focus={focus} onShowShortcuts={() => setOverlay('shortcuts')} />
      )}
      <main
        data-tour="content"
        className="flex min-w-0 flex-1 overflow-hidden rounded-panel bg-sheet shadow-panel"
      >
        <Suspense>
          {/* Keyed, so each screen settles in when it is opened. */}
          <div key={screen} className="screen-enter flex min-w-0 flex-1">
            <Content />
          </div>
        </Suspense>
      </main>
      {chatting && (
        <Suspense>
          <ChatPanel />
        </Suspense>
      )}
      <ComposePanel />
      {generating && <NewGenerateDialog onClose={() => setGenerating(false)} />}
      {overlay === 'shortcuts' && <ShortcutsDialog onClose={() => setOverlay(null)} />}
      {overlay === 'palette' && (
        <CommandPalette
          focus={focus}
          onClose={() => setOverlay(null)}
          onSync={sync}
          onShowShortcuts={() => setOverlay('shortcuts')}
        />
      )}
    </div>
  );
}
