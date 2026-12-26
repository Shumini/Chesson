/** The words for the puzzle packs, and what is known about each (FR-DAT-02). */

import type {
	InstalledPackDto as InstalledPack,
	JobDto_Serialize as Job,
	PackNameDto as PackName,
	PackOfferDto as PackOffer
} from '#lib/bindings.ts';
import { m } from '#lib/paraglide/messages.js';

export type { InstalledPack, PackName, PackOffer };

/** About how big the download of the starter pack is, for where GitHub hasn't been asked. */
export const STARTER_BYTES = 22_000_000;

export const PACKS: Record<PackName, string> = {
	starter: m.puzzles_starter(),
	full: m.puzzles_full()
};

export interface Pack {
	name: PackName;
	installed: InstalledPack | null;
	/** What can be downloaded, unless it is installed already. */
	offer: PackOffer | null;
	/** Its download, while that isn't over. One that failed can be tried again. */
	job: Job | null;
}

/** The packs that are installed, offered or on their way, the small one first. */
export function packsOf(
	installed: readonly InstalledPack[],
	offers: readonly PackOffer[],
	jobs: readonly Job[]
): Pack[] {
	return (Object.keys(PACKS) as PackName[])
		.map((name) => {
			const there = installed.find(({ pack }) => pack === name) ?? null;
			const offer = offers.find(({ pack }) => pack === name) ?? null;
			const job = jobs.find(({ work }) => work.kind === 'download' && work.pack === name) ?? null;
			return {
				name,
				installed: there,
				// Days such as `2026-12-01` sort by date.
				offer: offer && (!there || offer.version > there.version) ? offer : null,
				job: job && !['done', 'cancelled'].includes(job.state.kind) ? job : null
			};
		})
		.filter(({ installed, offer, job }) => installed ?? offer ?? job);
}

/** What to download where there are no puzzles yet: the pack that is on its way, or else the small one. */
export function firstPack(offers: readonly PackOffer[] | null, jobs: readonly Job[]): Pack | undefined {
	const packs = packsOf([], offers ?? [], jobs);
	return packs.find(({ job }) => job) ?? packs[0];
}
