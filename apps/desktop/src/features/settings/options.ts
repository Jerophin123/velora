export const THEMES = [
  { value: 'system', label: 'System' },
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
] as const;

export const DENSITIES = [
  { value: 'comfortable', label: 'Comfortable' },
  { value: 'compact', label: 'Compact' },
] as const;

/** Where a message opens. `off` puts it in place of the list. */
export const LAYOUTS = [
  { value: 'right', label: 'Beside the list' },
  { value: 'bottom', label: 'Below it' },
  { value: 'off', label: 'In its place' },
] as const;

export type Layout = (typeof LAYOUTS)[number]['value'];

export const READING_SIZES = [
  { value: 'small', label: 'Small' },
  { value: 'normal', label: 'Normal' },
  { value: 'large', label: 'Large' },
] as const;

export const START_SCREENS = [
  { value: 'commandCentre', label: 'Command Centre' },
  { value: 'inbox', label: 'All inboxes' },
] as const;

export const MAIL_NOTICES = [
  { value: 'all', label: 'All' },
  { value: 'priority', label: 'Priority' },
  { value: 'none', label: 'None' },
] as const;

export const NOTICE_ACTIONS = [
  { value: 'star', label: 'Star' },
  { value: 'delete', label: 'Delete' },
  { value: 'archive', label: 'Archive' },
  { value: 'markRead', label: 'Mark as read' },
] as const;

export const UNDO_SEND = [
  { value: '0', label: 'Off' },
  { value: '5', label: '5 seconds' },
  { value: '8', label: '8 seconds' },
  { value: '15', label: '15 seconds' },
  { value: '30', label: '30 seconds' },
] as const;
