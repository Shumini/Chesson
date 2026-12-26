import { isApple } from '#lib/actions/keys.ts';

/** The key that shortcuts use on this system. WebKit says that it runs on a Mac, so its stories try the keys of one. */
const MOD = isApple() ? 'Meta' : 'Control';

/** What `userEvent.keyboard` presses for a shortcut: these keys with Ctrl held down, or Cmd on a Mac. */
export const mod = (keys: string): string => `{${MOD}>}${keys}{/${MOD}}`;

/** The name of that key in the app. */
export const MOD_NAME = isApple() ? '⌘' : 'Ctrl';
