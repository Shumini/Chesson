/** The puzzle packs of the stories. */

import type { InstalledPack, PackOffer } from '#lib/puzzles/format.ts';

export const STARTER: InstalledPack = {
	pack: 'starter',
	version: '2026-12-01',
	puzzles: 300_000,
	bytes: 85_300_000
};
export const STARTER_OFFER: PackOffer = { ...STARTER, downloadBytes: 22_000_000 };
export const FULL_OFFER: PackOffer = {
	pack: 'full',
	version: '2026-12-01',
	puzzles: 5_900_000,
	downloadBytes: 410_000_000,
	bytes: 1_620_000_000
};
