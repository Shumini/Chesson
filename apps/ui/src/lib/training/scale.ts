/** The lines behind the rating chart: at round ratings, with the whole curve between the lowest and the highest one. */

const STEPS = [20, 50, 100, 200, 500, 1000];
/** Between which there are so many steps at most. */
const MOST = 4;

export interface Scale {
	low: number;
	high: number;
	/** From the lowest to the highest. */
	lines: number[];
}

export function scaleOf(ratings: readonly number[]): Scale {
	const least = Math.min(...ratings);
	const most = Math.max(...ratings);
	const ends = (step: number) => {
		const low = Math.floor(least / step) * step;
		// A curve that never moves still lies between two lines.
		return { low, high: Math.max(Math.ceil(most / step) * step, low + step) };
	};
	const step =
		STEPS.find((step) => {
			const { low, high } = ends(step);
			return high - low <= MOST * step;
		}) ?? STEPS.at(-1)!;
	const { low, high } = ends(step);
	return { low, high, lines: Array.from({ length: (high - low) / step + 1 }, (_, i) => low + i * step) };
}
