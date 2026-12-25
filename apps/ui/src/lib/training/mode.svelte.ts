/** What the player trains with on the Train screen. */

import { m } from '#lib/paraglide/messages.js';

export type Mode = 'rated' | 'rush' | 'mistakes';

/** The names of the modes, in the order of the menu. */
export const MODES: Record<Mode, string> = {
	rated: m.training_mode_rated(),
	rush: m.training_mode_rush(),
	mistakes: m.training_mode_mistakes()
};

/** The one on the screen. The app begins with rated puzzles. */
export const mode = $state<{ now: Mode }>({ now: 'rated' });
