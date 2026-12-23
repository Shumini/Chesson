/** The words for the outcome of an import. */

import type {
	BrokenGameDto_Serialize as BrokenGame,
	ReportDto_Serialize as Report,
	TotalsDto as Totals
} from '#lib/bindings.ts';

const numbers = new Intl.NumberFormat('en');

export const formatNumber = (n: number): string => numbers.format(n);

/** `1 game`, `1,240 games`. */
export function games(n: number): string {
	return `${formatNumber(n)} ${n === 1 ? 'game' : 'games'}`;
}

/** One line, such as `1,240 games imported, 3 skipped`. `filtered` counts those that the filters left out. */
export function counts(totals: Totals, filtered = 0): string {
	const skipped = totals.broken + totals.variants + filtered;
	return [
		`${games(totals.stored + totals.continued)} imported`,
		...(totals.alreadyPresent > 0 ? [`${formatNumber(totals.alreadyPresent)} already in your library`] : []),
		...(skipped > 0 ? [`${formatNumber(skipped)} skipped`] : [])
	].join(', ');
}

/** The counts of an import, and whether it came to its end. */
export function summary({ end, totals }: Report): string {
	switch (end.kind) {
		case 'finished':
			return counts(totals);
		case 'cancelled':
			return `Import cancelled. ${counts(totals)}`;
		case 'failed':
			return `Import stopped. ${counts(totals)}`;
	}
}

/** Whether the player should read more than the summary. */
export const hasProblems = ({ end, totals, unreadable }: Report): boolean =>
	end.kind !== 'finished' || totals.broken + totals.variants + unreadable.length > 0;

/** Where a broken game is, such as `club.pgn, game 12, line 340`. */
export function place({ file, number, line }: BrokenGame): string {
	return `${file ? `${file}, ` : ''}game ${number}, line ${line}`;
}

/** Everything that went wrong, as text to paste into an email or an issue. */
export function reportText(report: Report): string {
	const lines = [summary(report)];
	if (report.end.kind === 'failed') lines.push(`Reason: ${report.end.reason}`);
	if (report.totals.variants > 0) lines.push(`Chess variants skipped: ${report.totals.variants}`);
	for (const { path, reason } of report.unreadable) lines.push(`Could not read ${path}: ${reason}`);
	for (const game of report.broken) lines.push(`${place(game)}: ${game.reason}`);
	const unlisted = report.totals.broken - report.broken.length;
	if (unlisted > 0) lines.push(`And ${games(unlisted)} more that could not be read.`);
	return lines.join('\n');
}
