import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '@/app/App';
import { useNavigation } from '@/app/router/navigation';
import { cancelAutoReply } from '@/features/chat/autoReply';
import { useChat } from '@/features/chat/chatStore';
import { useCompose } from '@/features/compose/composeStore';
import { useGenerate } from '@/features/generate/generateStore';
import { useKept } from '@/features/mail/keptMessage';
import { useToasts } from '@/stores/toasts';
import { viewport } from './setup';

/** Forgets everything that lives outside React between two tests. */
export function resetStores() {
  cancelAutoReply();
  viewport.width = 1280;
  viewport.dark = false;
  useNavigation.setState(useNavigation.getInitialState(), true);
  useCompose.setState(useCompose.getInitialState(), true);
  useChat.setState(useChat.getInitialState(), true);
  useGenerate.setState(useGenerate.getInitialState(), true);
  useToasts.setState(useToasts.getInitialState(), true);
  useKept.setState({ message: null });
}

/** Starts the application and waits for the first messages. */
export async function start() {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('navigation', { name: 'Main' });
  await screen.findAllByRole('option');
  return user;
}

export const openedSubject = async () =>
  (await screen.findByRole('article')).getAttribute('aria-label');

/** Picks a choice of a field, through its menu. */
export async function choose(
  user: { click: (element: Element) => Promise<void> },
  field: HTMLElement,
  name: string,
) {
  await user.click(field);
  await user.click(await screen.findByRole('menuitemcheckbox', { name }));
}
