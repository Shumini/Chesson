import { expect } from 'storybook/test';

/** Fails if something still moves on a page for a player who asked for less motion (FR-UI-07, NFR-A11Y-05). */
export async function expectNoMotion() {
	const moving = document.getAnimations().flatMap((animation) => {
		const { duration, iterations } = animation.effect!.getTiming();
		if (Number(duration) * iterations! < 1) return [];
		const { target } = animation.effect as KeyframeEffect;
		return `${target?.tagName} ${target?.className}: ${duration} ms`;
	});
	await expect(moving, 'Animations with reduced motion').toEqual([]);
}
