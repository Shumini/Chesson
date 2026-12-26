/** The words for the outcome of an import. */

import type {
	BrokenGameDto_Serialize as BrokenGame,
	ReportDto_Serialize as Report,
	TotalsDto as Totals
} from '#lib/bindings.ts';
import { joined } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';

/** `1 game`, `1,240 games`. */
export const games = (count: number): string => m.common_games({ count });

/** How many games an import has added to the library or made longer. */
export const gamesAdded = ({ stored, continued }: Totals): number => stored + continued;

/** Whether so many new games are more than the app reviews by itself, so that it asks about the rest (UF-11). */
export const isLarge = (added: number): boolean => added > 20;

/** One line, such as `1,240 games imported, 3 skipped`. `filtered` counts those that the filters left out. */
export function counts(totals: Totals, filtered = 0): string {
	const skipped = totals.broken + totals.variants + filtered;
	return joined([
		m.import_imported({ count: gamesAdded(totals) }),
		...(totals.alreadyPresent > 0 ? [m.import_already_present({ count: totals.alreadyPresent })] : []),
		...(skipped > 0 ? [m.import_skipped({ count: skipped })] : [])
	]);
}

/** The counts of an import, and whether it came to its end. */
export function summary({ end, totals }: Report): string {
	switch (end.kind) {
		case 'finished':
			return counts(totals);
		case 'cancelled':
			return m.import_was_cancelled({ counts: counts(totals) });
		case 'failed':
			return m.import_was_stopped({ counts: counts(totals) });
	}
}

/** Whether the player should read more than the summary. */
export const hasProblems = ({ end, totals, unreadable }: Report): boolean =>
	end.kind !== 'finished' || totals.broken + totals.variants + unreadable.length > 0;

/** Where a broken game is, such as `club.pgn, game 12, line 340`. */
export function place({ file, number, line }: BrokenGame): string {
	return file ? m.import_place_in_file({ file, game: number, line }) : m.import_place({ game: number, line });
}

/** Everything that went wrong, as text to paste into an email or an issue. */
export function reportText(report: Report): string {
	const lines = [summary(report)];
	if (report.end.kind === 'failed') lines.push(m.import_report_reason({ reason: report.end.reason }));
	if (report.totals.variants > 0) {
		lines.push(m.import_report_variants({ count: report.totals.variants }));
	}
	for (const { path, reason } of report.unreadable) lines.push(m.import_report_unreadable({ path, reason }));
	for (const game of report.broken)
		lines.push(m.import_report_problem({ where: place(game), reason: game.reason }));
	const unlisted = report.totals.broken - report.broken.length;
	if (unlisted > 0) lines.push(m.import_report_unlisted({ count: unlisted }));
	return lines.join('\n');
}
