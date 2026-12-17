import type { Layout } from './options';
import { useSettings, useUpdateSettings } from './useSettings';

/** Two stored settings, shown as one choice. */
export function useLayout(): [Layout, (layout: Layout) => void] {
  const { readingPaneVisible, readingPane } = useSettings();
  const update = useUpdateSettings();
  return [
    readingPaneVisible ? readingPane : 'off',
    (layout) =>
      update(
        layout === 'off'
          ? { readingPaneVisible: false }
          : { readingPaneVisible: true, readingPane: layout },
      ),
  ];
}
