import { useInfiniteQuery, useQueryClient, type InfiniteData } from '@tanstack/react-query';
import { useDeferredValue, useMemo } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { messagesQuery } from '@/lib/api/mail';
import type { MessagePage } from '@/types/generated/MessagePage';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import { useKept } from './keptMessage';

/** The messages of the current view, loaded page by page. */
export function useMessages() {
  const { view, filter, query } = useNavigation();
  // Typing stays smooth while the results catch up.
  const search = useDeferredValue(query.trim());
  const result = useInfiniteQuery(messagesQuery(view, filter, search));
  const kept = useKept((state) => state.message);
  const openId = useNavigation((state) => state.messageId);

  const messages = useMemo(() => {
    const loaded = result.data?.pages.flatMap((page) => page.messages) ?? [];
    // Opening a message marks it read; it must not vanish from "Unread" while it is open.
    if (filter !== 'unread' || !kept || kept.id !== openId) return loaded;
    if (loaded.some((message) => message.id === kept.id)) return loaded;
    const index = loaded.findIndex((message) => message.receivedAt < kept.receivedAt);
    return loaded.toSpliced(index === -1 ? loaded.length : index, 0, kept);
  }, [result.data, filter, kept, openId]);

  return { ...result, messages };
}

/** Changes rows on screen at once. The next read of the list confirms or corrects them. */
export function usePatchRows() {
  const client = useQueryClient();
  return (ids: ReadonlySet<string>, change: Partial<MessageSummary> | null) => {
    client.setQueriesData<InfiniteData<MessagePage>>({ queryKey: ['messages'] }, (data) => {
      if (!data) return data;
      const pages = data.pages.map((page) => ({
        ...page,
        messages: change
          ? page.messages.map((row) => (ids.has(row.id) ? { ...row, ...change } : row))
          : page.messages.filter((row) => !ids.has(row.id)),
      }));
      return { ...data, pages };
    });
    client.setQueriesData<MessageSummary[]>({ queryKey: ['latest'] }, (rows) =>
      change
        ? rows?.map((row) => (ids.has(row.id) ? { ...row, ...change } : row))
        : rows?.filter((row) => !ids.has(row.id)),
    );
  };
}
