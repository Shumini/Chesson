/**
 * Waits until enter/exit animations inside `element` have finished, so that assertions and the
 * axe scan that follows a play function see the final, fully opaque state.
 */
export async function animationsSettled(element: Element): Promise<void> {
	await Promise.all(
		element.getAnimations({ subtree: true }).map((animation) =>
			animation.finished.then(
				() => undefined,
				(error: unknown) => {
					// A cancelled animation (its element was removed) has settled too.
					if (!(error instanceof DOMException && error.name === 'AbortError')) throw error;
				}
			)
		)
	);
}
