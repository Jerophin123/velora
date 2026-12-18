import home from './shots/home.webp';
import look from './shots/look.webp';
import news from './shots/news.webp';
import settings from './shots/settings.webp';
import setup from './shots/setup.webp';
import tour from './shots/tour.webp';

/** A picture of VELORA, taken from its own test run with made-up mail. */
export interface Shot {
  src: string;
  /** What it shows, for those who cannot see it. */
  alt: string;
}

export interface Change {
  /** A few words that name it, in bold before the rest. Optional for small things. */
  lead?: string;
  text: string;
  shot?: Shot;
}

export interface Release {
  /** Month and year, as people say it. */
  date: string;
  headline: string;
  intro: string;
  /** Beside the introduction. */
  shot?: Shot;
  added: Change[];
  changed: Change[];
  fixed: Change[];
  /** Beside the smaller changes. */
  shots?: Shot[];
}

/**
 * What a version brings, shown once after VELORA was updated to it. A version without an entry
 * opens directly. Keep this in step with docs/release/notes, and write it as you would tell a
 * friend: what changed, and why they might care.
 */
export const RELEASES: Record<string, Release> = {
  '1.0.0': {
    date: 'December 2026',
    headline: 'VELORA 1.0',
    intro:
      'The first version for everyone. Since the previews, VELORA got softer shapes, a calmer dark theme, a way to read any message light or dark, and it asks less of your computer.',
    shot: { src: home, alt: 'The Command Centre in the light theme, in the new blue' },
    added: [
      {
        lead: 'Light or dark, per message.',
        text: 'The sun and moon button above a message switches just that one. Handy for newsletters that were only ever designed for a white page.',
        shot: {
          src: look,
          alt: 'A newsletter shown dark, with the sun button above it that shows it light',
        },
      },
      {
        lead: 'A short tour.',
        text: 'After the setup, VELORA points out the buttons you will use most. Settings → About has it again if you skipped it.',
        shot: { src: tour, alt: 'The tour pointing at the Write button, with Back and Next' },
      },
      {
        lead: 'This page.',
        text: 'After an update you see once what changed, and then never again for that version.',
        shot: { src: news, alt: 'A page of this overview, with its Back and Next buttons' },
      },
    ],
    changed: [
      {
        text: 'Buttons, fields and tabs are capsules now, and cards and panels have rounder corners.',
      },
      {
        text: 'VELORA uses less memory, and gives most of it back while it waits in the tray or is minimised. Mail still arrives and is announced as before.',
      },
      {
        text: 'The dark theme uses blue-greys instead of near-black, and the panels have a visible edge, so they are easy to tell apart.',
      },
      {
        text: 'One mail blue runs through the whole app, and the icon is new: the V you know, with the legs of an M.',
      },
      { text: 'On Windows 11 the window takes on a tint of your desktop.' },
      {
        text: 'Settings are grouped by topic, and their buttons show what they do with small moving icons.',
      },
      { text: 'Check for mail turns its arrows while it is checking.' },
    ],
    fixed: [
      {
        text: 'New mail on Windows always rings now. Before, only the first of several did, and the rest went quietly into the notification centre.',
      },
      { text: 'Long addresses in the sidebar no longer run under the arrow next to them.' },
      {
        text: 'The server settings in the setup stay inside the window, with their buttons in reach.',
      },
    ],
    shots: [
      { src: settings, alt: 'Settings, grouped into Mail, App, Data and VELORA' },
      { src: setup, alt: 'The server settings of the setup, with Back and Connect in reach' },
    ],
  },
};

/** The news of this version, if it has any and they were not seen yet. */
export function unseenRelease(version: string | undefined, seen: string): Release | null {
  if (!version || version === seen) return null;
  return RELEASES[version] ?? null;
}
