/** The ways from Today to a task or a puzzle, and back (UF-04). */

import { goto } from '$app/navigation';
import { openFromList } from '#lib/review/open.ts';
import { review } from '#lib/review/review.svelte.ts';
import { mode } from '#lib/training/mode.svelte.ts';
import { modeOf, type Task } from './format.ts';
import { today } from './today.svelte.ts';

/** Begins with a task, or goes on with it, on the screen that it belongs to. */
export async function begin({ id, kind }: Task): Promise<void> {
	if (!(await today.start(id))) return;
	if (kind.kind === 'review') {
		if (kind.game) await openFromList(kind.game);
		return;
	}
	mode.now = modeOf(kind)!;
	await goto('/train');
}

/** Goes to the puzzle of the day. */
export async function solveDaily(): Promise<void> {
	if (!(await today.openDaily())) return;
	mode.now = 'rated';
	await goto('/train');
}

/** The task is done. Today shows its result. */
export async function finish(): Promise<void> {
	await today.finish();
	if (today.result) await goto('/');
}

/** The task of the player if it is what the screen at this path shows. */
export function taskAt(path: string): Task | null {
	const { task } = today;
	if (!task) return null;
	const { kind } = task;
	const isOpen =
		kind.kind === 'review'
			? path === '/review' && kind.game !== null && review.game?.id === kind.game.id
			: path === '/train' && mode.now === modeOf(kind);
	return isOpen ? task : null;
}
