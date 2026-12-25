import { expect, it } from 'vitest';
import { scaleOf } from './scale.ts';

it.each([
	[
		[1500, 1500],
		[1500, 1520]
	],
	[
		[1507, 1548],
		[1500, 1520, 1540, 1560]
	],
	[
		[1500, 1676],
		[1500, 1550, 1600, 1650, 1700]
	],
	[
		[812, 1190],
		[800, 900, 1000, 1100, 1200]
	],
	[
		[400, 3000],
		[0, 1000, 2000, 3000]
	]
])('has the ratings %o between round ones', (ratings, lines) => {
	expect(scaleOf(ratings)).toEqual({ low: lines[0], high: lines.at(-1), lines });
});
