/** The arithmetic of `BoardScreen.svelte`, for what CSS can't answer. Keep the two in step. */

export interface BoardSizes {
	/** The text size's unit, normally 16. Margins and gaps grow with it. */
	rem: number;
	/** The narrowest the panel may be. */
	panelMin: number;
	/** The width that the player gave the panel beside the board, if any. */
	chosen?: number | null;
	/** Whether an evaluation bar stands beside the board, or lies above it on a phone. */
	hasBar?: boolean;
}

const gapOf = (rem: number) => rem * 1.5;

/** The width of the board that is drawn in a box of this size. */
export function boardSize(
	width: number,
	height: number,
	{ rem, panelMin, chosen, hasBar }: BoardSizes
): number {
	const margin = rem * (width < 600 || height < 480 ? 1 : width >= 1600 ? 2 : 1.5);
	const gap = gapOf(rem);
	const frame = rem / 2;
	const isAbove = height >= width && width < 600;
	const innerWidth = width - 2 * margin - (hasBar && !isAbove ? 2 * rem : 0);
	const innerHeight = height - 2 * margin - (hasBar && isAbove ? rem : 0);
	const available =
		height >= width
			? // The screen scrolls, so the panel's part doesn't grow with the text.
				Math.min(innerWidth, innerHeight - gap - Math.min(panelMin, 320))
			: Math.min(innerHeight, innerWidth - gap - (chosen ?? panelMin));
	return Math.floor((available - frame) / 8) * 8 + frame;
}

export interface PanelLimits {
	min: number;
	max: number;
}

/**
 * The panel width that brings the divider closest to `x`, from the edge of the box that the board is at. The board, the gap and the
 * panel are centred together, and the board grows in steps, so the divider doesn't simply follow the width.
 */
export function panelWidthAt(
	x: number,
	{ width, height, hasBar = false }: { width: number; height: number; hasBar?: boolean },
	rem: number,
	{ min, max }: PanelLimits
): number {
	const gap = gapOf(rem);
	const distance = (panel: number) => {
		const board =
			boardSize(width, height, { rem, panelMin: min, chosen: panel, hasBar }) + (hasBar ? 2 * rem : 0);
		const divider = (width - board - gap - panel) / 2 + board + gap / 2;
		return Math.abs(divider - x);
	};
	let best = min;
	for (let panel = min; panel <= max; panel += 1) if (distance(panel) < distance(best)) best = panel;
	return best;
}
